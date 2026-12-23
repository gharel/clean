//! Écran « Sécurité » (spec 034, ADR 0015) côté service, en lecture seule : secrets laissés en
//! clair, Microsoft Defender et ses exclusions, ports en écoute. Clean montre, explique et donne
//! la commande ; il ne change rien. La fenêtre ne renvoie que des clés opaques (ouvrir un dossier).

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use serde::Serialize;

use clean_core::defender::{EtatDefender, Exclusion};
use clean_core::git::Git;
use clean_core::ports::{self, Avis};
use clean_core::secrets::{self, Gravite, Regles, Sorte};

use crate::service::{Service, affichable};
use crate::systeme::EtatEntretien;

fn maintenant() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Debug, Clone, Serialize)]
pub struct TrouvailleVue {
    pub cle: String,
    pub id: String,
    pub nom: String,
    pub fichier: String,
    pub ligne: usize,
    pub occurrences: usize,
    pub gravite: Gravite,
    pub sorte: Sorte,
    pub raisons: Vec<String>,
    pub depot: Option<String>,
    pub regle: Option<String>,
    pub commandes: Vec<String>,
    pub conseil: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SecretsVue {
    pub trouvailles: Vec<TrouvailleVue>,
    pub a_proteger: usize,
    pub fichiers_lus: usize,
    pub trop_gros: usize,
    pub binaires: usize,
    pub en_ligne: usize,
    pub illisibles: usize,
    pub interrompue: bool,
    /// Les dossiers de projets cherchés (Réglages) ; vide : emplacements connus seulement.
    pub projets: Vec<String>,
    pub date: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DefenderVue {
    pub etat: Option<EtatDefender>,
    pub erreur: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExclusionsVue {
    pub exclusions: Vec<Exclusion>,
    pub larges: usize,
    pub date: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EcouteVue {
    pub cle: String,
    pub protocole: String,
    pub port: u16,
    pub adresses: Vec<String>,
    pub reseau: bool,
    pub programme: Option<String>,
    pub chemin: Option<String>,
    pub systeme: bool,
    /// Les services de Windows hébergés par ce processus (spec 037).
    pub services: Vec<String>,
    /// L'avis : normal, attendu ou à vérifier, et ce qu'il faut faire (spec 037).
    pub avis: Avis,
    /// L'éditeur de l'exécutable (hors système).
    pub editeur: Option<String>,
    /// Le nom du programme installé qui contient l'exécutable : « Voir dans Programmes ».
    pub programme_installe: Option<String>,
    /// L'entrée de démarrage qui lance l'exécutable : « Voir dans Démarrage ».
    pub demarrage: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PortsVue {
    pub ecoutes: Vec<EcouteVue>,
    /// Programmes (hors système) ouverts au réseau, chacun compté une fois.
    pub programmes_reseau: usize,
    pub date: u64,
}

/// Les comptes du Bilan, d'après les lectures faites dans la session.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
pub struct SecuriteBilan {
    pub secrets: Option<usize>,
    pub exclusions_larges: Option<usize>,
    pub programmes_reseau: Option<usize>,
}

impl Service {
    fn projets_reglages(&self) -> Vec<PathBuf> {
        self.reglages
            .lock()
            .map(|r| r.projets.iter().map(PathBuf::from).filter(|p| p.is_absolute()).collect())
            .unwrap_or_default()
    }

    fn noter_bilan(&self, f: impl FnOnce(&mut SecuriteBilan)) {
        if let Ok(mut b) = self.entretien.resume_securite.lock() {
            f(&mut b);
        }
    }

    /// Cherche les secrets en clair (lecture seule ; une recherche à la fois, annulable).
    pub fn chercher_secrets(&self) -> Result<SecretsVue, String> {
        let _occupe =
            EtatEntretien::occuper(&self.entretien.recherche_secrets, "Une recherche des secrets est déjà en cours.")?;
        self.entretien.annule_secrets.store(false, Ordering::SeqCst);
        let regles = Regles::charger()?;
        let projets = self.projets_reglages();
        let git = Git::trouver();
        let env: &(dyn Fn(&str) -> Option<String> + Sync) = &*self.env;
        let r = secrets::chercher(&regles, &projets, env, git.as_ref(), &self.entretien.annule_secrets, &mut |_, _| {});
        let mut fichiers = Vec::new();
        let trouvailles: Vec<TrouvailleVue> = r
            .trouvailles
            .into_iter()
            .enumerate()
            .map(|(i, t)| {
                fichiers.push(t.fichier.clone());
                TrouvailleVue {
                    cle: format!("s{i}"),
                    id: t.id,
                    nom: t.nom,
                    fichier: affichable(&t.fichier),
                    ligne: t.ligne,
                    occurrences: t.occurrences,
                    gravite: t.gravite,
                    sorte: t.sorte,
                    raisons: t.raisons,
                    depot: t.depot.as_deref().map(affichable),
                    regle: t.regle,
                    commandes: t.commandes,
                    conseil: t.conseil,
                }
            })
            .collect();
        if let Ok(mut f) = self.entretien.fichiers_secrets.lock() {
            *f = fichiers;
        }
        let a_proteger = trouvailles.iter().filter(|t| t.gravite == Gravite::AProteger).count();
        if !r.interrompue {
            self.noter_bilan(|b| b.secrets = Some(a_proteger));
        }
        Ok(SecretsVue {
            trouvailles,
            a_proteger,
            fichiers_lus: r.fichiers_lus,
            trop_gros: r.trop_gros,
            binaires: r.binaires,
            en_ligne: r.en_ligne,
            illisibles: r.illisibles,
            interrompue: r.interrompue,
            projets: projets.iter().map(|p| affichable(p)).collect(),
            date: maintenant(),
        })
    }

    pub fn annuler_secrets(&self) {
        self.entretien.annule_secrets.store(true, Ordering::SeqCst);
    }

    /// L'état de Defender, sans droits.
    pub fn etat_defender(&self) -> DefenderVue {
        match self.systeme.etat_defender() {
            Ok(etat) => DefenderVue { etat: Some(etat), erreur: None },
            Err(e) => DefenderVue { etat: None, erreur: Some(e) },
        }
    }

    /// Les exclusions de Defender, par l'aide élevée (invite UAC) ; `None` : invite refusée.
    pub fn lire_exclusions(&self) -> Result<Option<ExclusionsVue>, String> {
        let _occupe =
            EtatEntretien::occuper(&self.entretien.lecture_duree, "Une lecture en administrateur est déjà en cours.")?;
        let env: &(dyn Fn(&str) -> Option<String> + Sync) = &*self.env;
        let Some(exclusions) = self.systeme.exclusions_defender(env)? else { return Ok(None) };
        let larges = exclusions.iter().filter(|e| e.classe == clean_core::defender::Classe::Large).count();
        self.noter_bilan(|b| b.exclusions_larges = Some(larges));
        Ok(Some(ExclusionsVue { exclusions, larges, date: maintenant() }))
    }

    /// Les ports en écoute, sans droits.
    pub fn ports(&self) -> Result<PortsVue, String> {
        let mut liste = self.systeme.ports()?;
        let catalogue = ports::Catalogue::charger()?;
        // « À vérifier » d'abord, puis « Attendu », puis « Normal » ; l'ordre du cœur ensuite.
        liste.sort_by_key(|e| ports::avis(e, &catalogue).verdict);
        let installes = self.programmes_connus();
        let demarrage = self.entretien.demarrage.lock().map(|d| d.clone()).unwrap_or_default();
        let mut chemins = Vec::new();
        let ecoutes: Vec<EcouteVue> = liste
            .into_iter()
            .enumerate()
            .map(|(i, e)| {
                chemins.push(e.chemin.as_ref().map(PathBuf::from));
                let avis = ports::avis(&e, &catalogue);
                let exe = (!e.systeme).then_some(e.chemin.as_deref()).flatten().map(std::path::Path::new);
                let programme_installe = exe.and_then(|x| {
                    installes
                        .iter()
                        .find(|p| p.emplacement.as_deref().is_some_and(|d| clean_core::chemins::est_dans(x, d)))
                        .map(|p| p.nom.clone())
                });
                let lance = exe.and_then(|x| {
                    demarrage
                        .iter()
                        .find(|d| d.cible.as_deref().is_some_and(|c| c.as_os_str().eq_ignore_ascii_case(x.as_os_str())))
                        .map(|d| d.id.clone())
                });
                EcouteVue {
                    cle: format!("p{i}"),
                    protocole: e.protocole,
                    port: e.port,
                    adresses: e.adresses,
                    reseau: e.reseau,
                    programme: e.programme,
                    editeur: exe.and_then(ports::editeur),
                    chemin: e.chemin,
                    systeme: e.systeme,
                    services: e.services,
                    avis,
                    programme_installe,
                    demarrage: lance,
                }
            })
            .collect();
        let mut programmes: Vec<String> = ecoutes
            .iter()
            .filter(|e| e.reseau && !e.systeme)
            .map(|e| e.chemin.clone().or_else(|| e.programme.clone()).unwrap_or_default().to_lowercase())
            .collect();
        programmes.sort();
        programmes.dedup();
        if let Ok(mut c) = self.entretien.chemins_ecoutes.lock() {
            *c = chemins;
        }
        self.noter_bilan(|b| b.programmes_reseau = Some(programmes.len()));
        Ok(PortsVue { ecoutes, programmes_reseau: programmes.len(), date: maintenant() })
    }

    /// Les programmes installés : la dernière liste de l'écran Programmes, sinon une lecture.
    fn programmes_connus(&self) -> Vec<clean_core::programmes::Programme> {
        let connus = self.entretien.programmes.lock().map(|p| p.clone()).unwrap_or_default();
        if connus.is_empty() { self.systeme.programmes().0 } else { connus }
    }

    /// Le fichier d'une trouvaille (`s…`) ou l'exécutable d'une écoute (`p…`), pour l'Explorateur.
    pub fn fichier_securite(&self, cle: &str) -> Result<PathBuf, String> {
        let introuvable = || "Élément inconnu : relancez la lecture.".to_string();
        let indice = |prefixe: &str| cle.strip_prefix(prefixe).and_then(|n| n.parse::<usize>().ok());
        let chemin = if let Some(i) = indice("s") {
            self.entretien.fichiers_secrets.lock().ok().and_then(|f| f.get(i).cloned())
        } else if let Some(i) = indice("p") {
            self.entretien.chemins_ecoutes.lock().ok().and_then(|c| c.get(i).cloned().flatten())
        } else {
            None
        };
        let chemin = chemin.ok_or_else(introuvable)?;
        if !chemin.exists() {
            return Err("Ce fichier n’existe plus.".into());
        }
        Ok(chemin)
    }

    pub fn resume_securite(&self) -> Option<SecuriteBilan> {
        let b = self.entretien.resume_securite.lock().ok().map(|b| *b)?;
        (b != SecuriteBilan::default()).then_some(b)
    }
}
