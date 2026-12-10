//! Écran « Mises à jour » (specs 012 et 013) côté service : winget au clic, file une à une, et
//! pilotes de Windows Update en lecture seule. Rien n'est cherché à l'ouverture.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use serde::Serialize;

use clean_core::categories::{self, Categorie};
use clean_core::chemins;
use clean_core::logiciels::{self, ErreurLogiciels, Issue, MiseAJour};
use clean_core::pilotes::Recherche;

use crate::service::Service;
use crate::systeme::EtatEntretien;

#[derive(Debug, Clone, Serialize)]
pub struct LogicielVue {
    #[serde(flatten)]
    pub mise_a_jour: MiseAJour,
    /// Coché d'office : ne tourne pas, et ce n'est ni un pilote, ni un VPN, ni un runtime.
    pub coche: bool,
    /// Le programme tourne : « ouvert : fermez-le avant, Clean ne le ferme pas ».
    pub ouvert: bool,
    pub a_cocher_soi_meme: bool,
    /// Sa catégorie (spec 019), pour l'icône de sa vignette.
    pub categorie: Categorie,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct LogicielsVue {
    pub logiciels: Vec<LogicielVue>,
    /// Rangés par « Ne plus proposer » : montrés à part, jamais cochés.
    pub ecartes: Vec<LogicielVue>,
    pub illisibles: usize,
    /// Le tableau de winget n'a pas pu être lu : « Résultat illisible », pas « à jour ».
    pub illisible: bool,
    pub versions_inconnues: Option<u32>,
    /// Secondes depuis 1970.
    pub date: u64,
    /// Les sources de winget demandent d'accepter leurs conditions (case à cocher, puis relancer).
    pub conditions: bool,
    /// winget manque ou est trop ancien : la phrase à afficher.
    pub winget_absent: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EtapeMiseAJour {
    pub id: String,
    /// « en-cours », « faite », « redemarrage », « echec » ou « non-lancee ».
    pub etat: &'static str,
    pub message: Option<String>,
    pub fait: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ResumeMisesAJour {
    pub faites: usize,
    pub redemarrage: usize,
    /// Identifiants des programmes qui étaient ouverts : « Réessayer ceux qui étaient ouverts ».
    pub ouverts: Vec<String>,
    pub echecs: usize,
    pub non_lancees: usize,
    /// La file s'est arrêtée parce qu'un installateur redémarre le PC.
    pub redemarre: bool,
}

fn maintenant() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Codes de winget qui veulent dire « le programme est ouvert ».
const OUVERT: [u32; 3] = [0x8A15_0101, 0x8A15_0111, 0x8A15_0103];
/// L'installateur redémarre le PC : la file s'arrête.
const REDEMARRE: u32 = 0x8A15_010B;

impl Service {
    /// Vrai si un programme installé du même nom a un exécutable en cours dans son dossier.
    fn est_ouvert(&self, m: &MiseAJour, en_cours: &[PathBuf]) -> bool {
        let nom = m.nom.to_lowercase();
        let liste = self.entretien.programmes.lock().map(|l| l.clone()).unwrap_or_default();
        liste
            .iter()
            .filter(|p| {
                let n = p.nom.to_lowercase();
                n == nom || (m.nom_tronque && n.starts_with(&nom))
            })
            .filter_map(|p| p.emplacement.as_ref())
            .any(|dossier| en_cours.iter().any(|e| chemins::est_strictement_dans(e, dossier)))
    }

    fn vues_logiciels(&self, analyse: &logiciels::Analyse, date: u64) -> LogicielsVue {
        let ecartes = self.reglages.lock().map(|r| r.ne_plus_proposer.clone()).unwrap_or_default();
        let en_cours = self.systeme.executables_en_cours();
        let mut vue = LogicielsVue {
            illisibles: analyse.illisibles,
            illisible: analyse.illisible,
            versions_inconnues: analyse.versions_inconnues,
            date,
            ..LogicielsVue::default()
        };
        for m in &analyse.mises_a_jour {
            let ouvert = self.est_ouvert(m, &en_cours);
            let a_cocher_soi_meme = logiciels::a_cocher_soi_meme(m);
            let ecarte = ecartes.iter().any(|e| e.eq_ignore_ascii_case(&m.id));
            let ligne = LogicielVue {
                coche: !ouvert && !a_cocher_soi_meme && !ecarte && !m.explicite,
                ouvert,
                a_cocher_soi_meme,
                categorie: categories::de_la_mise_a_jour(m),
                mise_a_jour: m.clone(),
            };
            if ecarte { vue.ecartes.push(ligne) } else { vue.logiciels.push(ligne) }
        }
        vue
    }

    /// Lance `winget list --upgrade-available` (au clic seulement : ADR 0006).
    pub fn chercher_logiciels(&self, accepter_sources: bool) -> Result<LogicielsVue, String> {
        let _occupe = EtatEntretien::occuper(&self.entretien.recherche_logiciels, "Une recherche est déjà en cours.")?;
        EtatEntretien::remettre(&self.entretien.annule_logiciels);
        if self.entretien.programmes.lock().map(|l| l.is_empty()).unwrap_or(true) {
            let _ = self.programmes();
        }
        match self.systeme.chercher_logiciels(accepter_sources, &self.entretien.annule_logiciels) {
            Ok(analyse) => {
                let date = maintenant();
                let vue = self.vues_logiciels(&analyse, date);
                if let Ok(mut garde) = self.entretien.logiciels.lock() {
                    *garde = Some((analyse, date));
                }
                Ok(vue)
            }
            Err(ErreurLogiciels::ConditionsSources) => Ok(LogicielsVue { conditions: true, ..LogicielsVue::default() }),
            Err(e @ (ErreurLogiciels::WingetAbsent | ErreurLogiciels::WingetTropAncien(_))) => {
                let mut texte = e.to_string();
                if let Some(premiere) = texte.get_mut(0..1) {
                    premiere.make_ascii_uppercase();
                }
                Ok(LogicielsVue { winget_absent: Some(texte), ..LogicielsVue::default() })
            }
            Err(e) => Err(format!("La recherche n’a pas abouti : {e}.")),
        }
    }

    pub fn annuler_logiciels(&self) {
        self.entretien.annule_logiciels.store(true, Ordering::SeqCst);
    }

    /// Range un identifiant dans « Ne plus proposer » (`oui`) ou l'en retire.
    pub fn ne_plus_proposer(&self, id: &str, oui: bool) -> Result<(), String> {
        logiciels::verifier_id(id).map_err(|e| e.to_string())?;
        self.changer_reglages(|r| {
            r.ne_plus_proposer.retain(|i| !i.eq_ignore_ascii_case(id));
            if oui {
                r.ne_plus_proposer.push(id.to_string());
                r.ne_plus_proposer.sort();
            }
            Ok(())
        })
    }

    /// Met à jour, une à une, les lignes choisies de la dernière recherche. `accepter_licences`
    /// est la case de l'aperçu, obligatoire. App Installer et Clean passent en dernier ; un
    /// installateur qui redémarre le PC arrête la file ; « Arrêter après celle-ci » aussi.
    pub fn mettre_a_jour_logiciels(
        &self,
        ids: &[String],
        accepter_licences: bool,
        rappel: &dyn Fn(&EtapeMiseAJour),
    ) -> Result<ResumeMisesAJour, String> {
        if !accepter_licences {
            return Err("Cochez « J’accepte les conditions de licence de ces programmes ».".into());
        }
        if ids.is_empty() {
            return Err("Aucune mise à jour cochée.".into());
        }
        let analyse = self
            .entretien
            .logiciels
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|(a, _)| a.clone()))
            .ok_or("Cherchez d’abord les mises à jour.")?;
        // Une mise à jour inconnue (recherche relancée entre-temps) n'empêche pas les autres (spec 040).
        let file: Vec<_> =
            ids.iter().filter_map(|id| analyse.mises_a_jour.iter().find(|m| &m.id == id).cloned()).collect();
        if file.is_empty() {
            return Err("Mise à jour inconnue : relancez la recherche.".into());
        }
        if self.entretien.file_en_cours.swap(true, Ordering::SeqCst) {
            return Err("Des mises à jour sont déjà en cours.".into());
        }
        EtatEntretien::remettre(&self.entretien.arret_file);
        let file = logiciels::ordonner(file);
        let total = file.len();
        let mut resume = ResumeMisesAJour::default();
        for (i, m) in file.iter().enumerate() {
            if resume.redemarre || self.entretien.arret_file.load(Ordering::SeqCst) {
                resume.non_lancees += 1;
                rappel(&EtapeMiseAJour { id: m.id.clone(), etat: "non-lancee", message: None, fait: i, total });
                continue;
            }
            rappel(&EtapeMiseAJour { id: m.id.clone(), etat: "en-cours", message: None, fait: i, total });
            let issue = self.systeme.mettre_a_jour(m, true);
            let (etat, message) = match &issue {
                Issue::Faite => {
                    resume.faites += 1;
                    ("faite", None)
                }
                Issue::RedemarrageNecessaire => {
                    resume.redemarrage += 1;
                    ("redemarrage", Some("redémarrez le PC pour terminer".to_string()))
                }
                Issue::Echec { code, message } => {
                    match code {
                        Some(c) if OUVERT.contains(c) => resume.ouverts.push(m.id.clone()),
                        Some(REDEMARRE) => resume.redemarre = true,
                        _ => resume.echecs += 1,
                    }
                    ("echec", Some(message.clone()))
                }
            };
            let _ = self.journal.ecrire_mise_a_jour(&m.id, &m.nom, &m.version, &m.disponible, etat, message.as_deref());
            rappel(&EtapeMiseAJour { id: m.id.clone(), etat, message, fait: i + 1, total });
        }
        EtatEntretien::remettre(&self.entretien.file_en_cours);
        Ok(resume)
    }

    /// « Arrêter après celle-ci » : l'installateur en cours finit, aucun autre n'est lancé.
    pub fn arreter_mises_a_jour(&self) {
        self.entretien.arret_file.store(true, Ordering::SeqCst);
    }

    /// Les pilotes que Windows Update propose (au clic seulement, lecture seule).
    pub fn chercher_pilotes(&self) -> Result<Recherche, String> {
        let _occupe = EtatEntretien::occuper(&self.entretien.recherche_pilotes, "Une recherche est déjà en cours.")?;
        EtatEntretien::remettre(&self.entretien.annule_pilotes);
        self.systeme.chercher_pilotes(&self.entretien.annule_pilotes).map_err(|e| format!("{e}."))
    }

    pub fn annuler_pilotes(&self) {
        self.entretien.annule_pilotes.store(true, Ordering::SeqCst);
    }
}
