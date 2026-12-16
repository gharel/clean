//! Écran « Programmes » (spec 010, ADR 0007) côté service : la liste, les tailles mesurées, la
//! désinstallation par l'assistant de l'éditeur, puis les restes, qui passent par l'aperçu et la
//! corbeille comme tout le reste. La fenêtre ne donne que des identifiants.

use std::path::{Path, PathBuf};

use rayon::prelude::*;
use serde::Serialize;

use clean_core::anciennes::{self, Ancienne};
use clean_core::catalogue::{Emplacement, Methode};
use clean_core::categories::{self, Categorie};
use clean_core::chemins::{self, Interdits};
use clean_core::conseils::{self, Genre};
use clean_core::icones;
use clean_core::mesure::mesurer_rapide;
use clean_core::programmes::{self, Desinstallation, Lancement, Origine, Programme, Protection, Recherche};
use clean_core::usage;

use crate::service::{ApercuVue, Choix, EcarteVue, Service};
use crate::systeme::EtatEntretien;

/// Règle du journal et de l'aperçu pour les restes.
pub const REGLE_RESTES: &str = "restes";

#[derive(Debug, Clone, Serialize)]
pub struct ProgrammeVue {
    pub id: String,
    pub nom: String,
    pub editeur: Option<String>,
    pub version: Option<String>,
    pub date: Option<String>,
    pub date_approximative: bool,
    /// « pour-vous », « tous » ou « store ».
    pub portee: &'static str,
    /// Taille déclarée par l'éditeur, montrée comme telle tant que la mesure n'est pas arrivée.
    pub taille_declaree: Option<u64>,
    /// Vrai si un dossier peut être mesuré (`mesurer_programmes`).
    pub mesurable: bool,
    /// Ce qui sera lancé, en clair (« Programme de l'éditeur : C:\…\unins000.exe »).
    pub geste: Option<String>,
    /// Pourquoi il n'y a pas de bouton « Désinstaller ».
    pub refus: Option<String>,
    pub protection: Option<Protection>,
    pub lanceur: Option<String>,
    /// Sa catégorie (spec 019) : l'icône de sa vignette et le début de sa ligne de détails.
    pub categorie: Categorie,
    /// Ancienne version installée à côté d'une plus récente (spec 021).
    pub ancienne: Option<AncienneVue>,
    /// Son dossier, que « Ouvrir le dossier » montre dans l'Explorateur (spec 023).
    pub dossier: Option<String>,
    /// Son emplacement, montré sur sa ligne : le même dossier, ou celui du paquet pour une appli du
    /// Store, que l'Explorateur ne peut pas ouvrir sans droits.
    pub emplacement: Option<String>,
    /// Dernier lancement connu (secondes depuis 1970, spec 029), et leur nombre.
    pub derniere_utilisation: Option<u64>,
    pub lancements: Option<u32>,
    /// D'où vient la date : « menu » (UserAssist) ou « approximative » (dossier de l'appli du Store).
    pub source_utilisation: Option<&'static str>,
    /// Composant dont d'autres programmes dépendent (runtime, redistribuable) : jamais « pas utilisé ».
    pub composant: bool,
    /// Le rôle du catalogue des conseils (« lecteur PDF »), s'il en a un.
    pub role: Option<String>,
    pub conseil: Option<ConseilVue>,
}

/// Un conseil sur l'utilité d'un programme (spec 029) : une suggestion et sa raison.
#[derive(Debug, Clone, Serialize)]
pub struct ConseilVue {
    pub genre: Genre,
    pub titre: String,
    pub raison: String,
}

/// Une inscription du Centre de sécurité de Windows (spec 029).
#[derive(Debug, Clone, Serialize)]
pub struct InscriptionVue {
    /// « antivirus », « pare-feu » ou « anti-espions ».
    pub genre: &'static str,
    pub nom: String,
    pub etat: &'static str,
    pub chemin: Option<String>,
    /// Vrai si ses fichiers ont disparu et qu'aucun programme installé ne porte ce nom.
    pub orpheline: bool,
    /// La commande à lancer soi-même en administrateur pour retirer l'inscription orpheline.
    pub commande: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AncienneVue {
    /// Identifiant de la version récente.
    pub recente_id: String,
    /// La version récente, en clair (« Atelier 2027 28.0 »).
    pub recente: String,
    pub niveau: anciennes::Niveau,
    pub conseil: String,
}

fn ancienne_vue(a: &Ancienne, liste: &[Programme]) -> Option<AncienneVue> {
    let r = liste.iter().find(|p| p.id == a.recente)?;
    let version = r.version.as_deref().filter(|v| !r.nom.contains(v)).map(|v| format!(" {v}")).unwrap_or_default();
    Some(AncienneVue {
        recente_id: r.id.clone(),
        recente: format!("{}{version}", r.nom),
        niveau: a.niveau,
        conseil: a.conseil.clone(),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct ProgrammesVue {
    pub programmes: Vec<ProgrammeVue>,
    pub erreur_store: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TailleProgramme {
    pub id: String,
    pub taille: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DesinstallationVue {
    pub lancement: Lancement,
    /// Code de sortie de l'assistant, quand il s'est terminé.
    pub code: Option<u32>,
    /// Sens du code, quand il est connu.
    pub message: Option<String>,
    pub encore_installe: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResteVue {
    /// Clé opaque, à renvoyer pour l'aperçu (jamais un chemin).
    pub cle: String,
    pub chemin: String,
    /// L'ancien dossier d'installation : coché d'office.
    pub coche: bool,
    /// Faux pour `Program Files` ou `ProgramData` : montré, jamais déplacé.
    pub deplacable: bool,
    /// Contient des données (bases, coffres, sauvegardes) : « Contient vos données ».
    pub donnees: bool,
    pub taille: u64,
}

fn affichable(chemin: &Path) -> String {
    let texte = chemin.display().to_string();
    texte.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(texte)
}

fn geste(p: &Programme) -> Option<String> {
    match programmes::commande_de(p) {
        Ok(Some((exe, arguments))) => {
            let arguments = if arguments.is_empty() { String::new() } else { format!(" {arguments}") };
            Some(format!("{}{arguments}", affichable(&exe)))
        }
        Ok(None) => match &p.desinstallation {
            Desinstallation::Lanceur { lanceur, .. } => Some(format!("Désinstallation par {lanceur}")),
            Desinstallation::Store { .. } => Some("Retrait de l'appli par Windows, pour vous seulement".into()),
            _ => None,
        },
        Err(_) => None,
    }
}

/// Ce que la vue calcule à part (spec 029) : usage et conseil.
#[derive(Default)]
struct Usage {
    derniere: Option<u64>,
    lancements: Option<u32>,
    source: Option<&'static str>,
    role: Option<String>,
    conseil: Option<ConseilVue>,
}

fn vue(p: &Programme, interdits: &Interdits, ancienne: Option<AncienneVue>, u: Usage) -> ProgrammeVue {
    let refus = programmes::commande_de(p).err().map(|e| e.to_string());
    let categorie = categories::du_programme(p);
    let dossier = dossier_a_ouvrir(p, interdits).map(|d| crate::service::affichable(&d));
    let emplacement = dossier.clone().or_else(|| p.dossier_paquet.as_deref().map(crate::service::affichable));
    ProgrammeVue {
        id: p.id.clone(),
        nom: p.nom.clone(),
        editeur: p.editeur.clone(),
        version: p.version.clone(),
        date: p.date.clone(),
        date_approximative: p.date_approximative,
        portee: match p.origine {
            Origine::Store => "store",
            o if o.pour_tous() => "tous",
            _ => "pour-vous",
        },
        taille_declaree: p.taille_declaree,
        mesurable: a_mesurer(p, interdits).is_some(),
        geste: geste(p),
        refus,
        protection: p.protection,
        lanceur: p.lanceur.clone(),
        categorie,
        ancienne,
        dossier,
        emplacement,
        derniere_utilisation: u.derniere,
        lancements: u.lancements,
        source_utilisation: u.source,
        composant: categorie == Categorie::ComposantWindows,
        role: u.role,
        conseil: u.conseil,
    }
}

/// Le dernier lancement d'un programme : UserAssist par son dossier (ou par sa famille pour une
/// appli du Store), sinon, pour une appli du Store, la date de son dossier `LocalState`.
fn usage_de(p: &Programme, interdits: &Interdits, lancements: &[usage::Lancement]) -> Usage {
    let famille = p.dossier_donnees.as_deref().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
    let connu = match (&p.origine, famille.as_deref()) {
        (Origine::Store, Some(f)) => usage::de_famille(f, lancements),
        _ => dossier_a_ouvrir(p, interdits).and_then(|d| usage::dans_dossier(&d, lancements)),
    };
    if let Some((derniere, n)) = connu {
        return Usage { derniere: Some(derniere), lancements: Some(n), source: Some("menu"), ..Usage::default() };
    }
    let approx = (p.origine == Origine::Store)
        .then(|| p.dossier_donnees.as_ref()?.join("LocalState").metadata().ok()?.modified().ok())
        .flatten()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());
    Usage { derniere: approx, source: approx.map(|_| "approximative"), ..Usage::default() }
}

/// Le conseil d'un programme (spec 029), du plus fort au plus faible : composant à garder,
/// préinstallé, doublon d'un rôle, pas utilisé depuis six mois. Une ancienne version (spec 021)
/// garde son propre conseil.
fn conseil_de(
    p: &Programme,
    categorie: Categorie,
    u: &Usage,
    autres_du_role: &[&str],
    raison_role: Option<&str>,
    maintenant: u64,
) -> Option<ConseilVue> {
    let textes = [p.nom.as_str(), p.editeur.as_deref().unwrap_or(""), p.id.as_str()];
    if categorie == Categorie::ComposantWindows {
        return Some(ConseilVue {
            genre: Genre::Garder,
            titre: "Utile à d’autres programmes".into(),
            raison: "D’autres programmes en ont besoin pour fonctionner : il sert sans être lancé.".into(),
        });
    }
    if let Some(pre) = conseils::preinstalle(conseils::regles(), &textes) {
        return Some(ConseilVue {
            genre: Genre::Preinstalle,
            titre: "Préinstallé, souvent inutile".into(),
            raison: pre.raison.clone(),
        });
    }
    if let (Some(raison), false) = (raison_role, autres_du_role.is_empty()) {
        return Some(ConseilVue {
            genre: Genre::Doublon,
            titre: "Fait doublon".into(),
            raison: format!("{raison} Aussi installé : {}.", autres_du_role.join(", ")),
        });
    }
    let jeu_ou_pilote = p.lanceur.is_some() || matches!(categorie, Categorie::Pilote | Categorie::Jeux);
    if let (Some(d), Some("menu"), false) = (u.derniere, u.source, jeu_ou_pilote)
        && maintenant.saturating_sub(d) > conseils::INUTILISE_APRES
    {
        let mois = maintenant.saturating_sub(d) / (30 * 24 * 3600);
        return Some(ConseilVue {
            genre: Genre::Inutilise,
            titre: "Pas utilisé depuis longtemps".into(),
            raison: format!("Pas lancé depuis {mois} mois : à désinstaller si vous n’en avez plus besoin."),
        });
    }
    None
}

/// Le dossier à ouvrir dans l'Explorateur (spec 023) : l'`InstallLocation` déclaré, sinon celui
/// du fichier de son icône. Jamais une appli du Store, une racine, un dossier trop large
/// (`Program Files`), ni un dossier de Windows.
fn dossier_a_ouvrir(p: &Programme, interdits: &Interdits) -> Option<PathBuf> {
    if p.origine == Origine::Store {
        return None;
    }
    let permis =
        |d: &Path| d.is_absolute() && d.parent().is_some() && !interdits.trop_large(d) && !de_windows(d) && d.is_dir();
    if let Some(d) = p.emplacement.as_deref().filter(|d| permis(d)) {
        return Some(d.to_path_buf());
    }
    let icone = icones::depuis_display_icon(p.display_icon.as_deref()?, &|s: &str| s.to_string())?;
    let icones::Source::Fichier { chemin, .. } = icone else { return None };
    chemin.parent().filter(|d| permis(d)).map(Path::to_path_buf)
}

/// Un dossier de Windows ou des applications du Store.
fn de_windows(d: &Path) -> bool {
    let systeme = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let programmes = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    chemins::est_dans(d, Path::new(&systeme)) || chemins::est_dans(d, &Path::new(&programmes).join("WindowsApps"))
}

/// Le dossier mesuré : le dossier de données d'une appli du Store, sinon l'`InstallLocation`.
/// Jamais un dossier trop large pour un seul programme (`C:\`, `Program Files`…), que certains
/// installateurs déclarent : sa taille serait fausse et sa mesure très longue.
fn a_mesurer(p: &Programme, interdits: &Interdits) -> Option<PathBuf> {
    p.dossier_donnees.clone().or_else(|| p.emplacement.clone()).filter(|d| d.is_dir() && !interdits.trop_large(d))
}

impl Service {
    fn programme(&self, id: &str) -> Result<Programme, String> {
        let liste = self.entretien.programmes.lock().map_err(|_| "Liste indisponible.".to_string())?;
        liste.iter().find(|p| p.id == id).cloned().ok_or_else(|| "Programme inconnu : relisez la liste.".into())
    }

    /// Lit les programmes installés (lecture seule) et garde la liste pour les commandes suivantes.
    pub fn programmes(&self) -> ProgrammesVue {
        let (liste, erreur_store) = self.systeme.programmes();
        let vieilles = anciennes::reperer(&liste);
        let lancements = self.systeme.lancements();
        let maintenant =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let regles = conseils::regles();
        let roles: Vec<Option<&conseils::Role>> = liste
            .iter()
            .map(|p| conseils::role(regles, &[p.nom.as_str(), p.editeur.as_deref().unwrap_or(""), p.id.as_str()]))
            .collect();
        let programmes = liste
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let ancienne = vieilles.iter().find(|a| a.id == p.id).and_then(|a| ancienne_vue(a, &liste));
                let mut u = usage_de(p, &self.interdits, &lancements);
                let role = roles[i];
                let autres: Vec<&str> = role
                    .map(|r| {
                        liste
                            .iter()
                            .zip(&roles)
                            .filter(|(q, rq)| q.id != p.id && rq.is_some_and(|x| x.id == r.id))
                            .map(|(q, _)| q.nom.as_str())
                            .collect()
                    })
                    .unwrap_or_default();
                if ancienne.is_none() {
                    let categorie = categories::du_programme(p);
                    u.conseil = conseil_de(p, categorie, &u, &autres, role.map(|r| r.raison.as_str()), maintenant);
                }
                u.role = role.map(|r| r.nom.clone());
                vue(p, &self.interdits, ancienne, u)
            })
            .collect();
        if let Ok(mut garde) = self.entretien.programmes.lock() {
            *garde = liste;
        }
        ProgrammesVue { programmes, erreur_store }
    }

    /// Les inscriptions du Centre de sécurité de Windows (spec 029), et les orphelines : ses
    /// fichiers ont disparu et aucun programme installé ne porte ce nom. Lecture seule.
    pub fn inscriptions_securite(&self) -> Vec<InscriptionVue> {
        let liste = self.systeme.inscriptions_securite();
        let installes: Vec<String> = self
            .entretien
            .programmes
            .lock()
            .map(|l| l.iter().map(|p| p.nom.to_lowercase()).collect())
            .unwrap_or_default();
        let installe = |nom: &str| {
            let nom = nom.to_lowercase();
            installes.iter().any(|p| p.contains(&nom))
        };
        let present = |c: &str| self.systeme.executable_present(c);
        let orphelines = clean_core::securite::orphelines(&liste, &present, &installe);
        liste
            .iter()
            .map(|i| {
                let orpheline = orphelines.contains(i);
                InscriptionVue {
                    genre: i.genre_lisible(),
                    nom: i.nom.clone(),
                    etat: i.etat_lisible(),
                    chemin: i.chemin.clone(),
                    orpheline,
                    commande: orpheline.then(|| i.commande_retrait()),
                }
            })
            .collect()
    }

    /// Mesure le dossier de chaque programme (mesure rapide, en parallèle) ; chaque taille arrive
    /// par `rappel`.
    pub fn mesurer_programmes(&self, rappel: &(dyn Fn(&TailleProgramme) + Sync)) -> Result<(), String> {
        let liste = self.entretien.programmes.lock().map(|l| l.clone()).unwrap_or_default();
        liste.par_iter().for_each(|p| {
            if let Some(dossier) = a_mesurer(p, &self.interdits) {
                rappel(&TailleProgramme { id: p.id.clone(), taille: mesurer_rapide(&dossier).taille });
            }
        });
        Ok(())
    }

    /// Lance la désinstallation officielle de `id` et attend la fin de l'assistant lancé (qui
    /// peut se relancer ailleurs et rendre la main tout de suite : la fenêtre vérifie ensuite).
    /// Le dossier d'un programme de la liste, revérifié (spec 023) : la fenêtre ne donne que
    /// l'identifiant.
    pub fn dossier_programme(&self, id: &str) -> Result<PathBuf, String> {
        let p = self.programme(id)?;
        dossier_a_ouvrir(&p, &self.interdits).ok_or_else(|| format!("Le dossier de {} n’est pas connu.", p.nom))
    }

    pub fn desinstaller_programme(&self, id: &str) -> Result<DesinstallationVue, String> {
        let p = self.programme(id)?;
        programmes::commande_de(&p).map_err(|e| format!("Clean ne lance pas cette désinstallation : {e}."))?;
        let _occupe =
            EtatEntretien::occuper(&self.entretien.desinstallation, "Une désinstallation est déjà en cours.")?;
        let (lancement, code) = self.systeme.desinstaller(&p)?;
        let encore_installe = match lancement {
            Lancement::Adresse { .. } => true,
            _ => self.systeme.encore_installe(&p),
        };
        if !encore_installe {
            self.noter_desinstallation(&p, code);
        }
        Ok(DesinstallationVue {
            lancement,
            code,
            message: code.and_then(programmes::sens_du_code).map(str::to_string),
            encore_installe,
        })
    }

    fn noter_desinstallation(&self, p: &Programme, code: Option<u32>) {
        let Ok(mut notes) = self.entretien.notes.lock() else { return };
        if notes.contains(&p.id) {
            return;
        }
        notes.push(p.id.clone());
        let issue = code.map_or_else(|| "retiré".to_string(), |c| format!("retiré (code {c})"));
        let _ = self.journal.ecrire_desinstallation(&p.id, &p.nom, &issue);
    }

    /// Vrai si le programme est encore installé ; sinon la désinstallation est notée au journal.
    pub fn verifier_programme(&self, id: &str) -> Result<bool, String> {
        let p = self.programme(id)?;
        let installe = self.systeme.encore_installe(&p);
        if !installe {
            self.noter_desinstallation(&p, None);
        }
        Ok(installe)
    }

    /// Les restes d'un programme désinstallé, mesurés. Refusé tant qu'il est encore installé.
    pub fn restes_programme(&self, id: &str) -> Result<Vec<ResteVue>, String> {
        let p = self.programme(id)?;
        if self.systeme.encore_installe(&p) {
            return Err("Le programme est encore installé : Clean ne cherche les fichiers laissés qu'après.".into());
        }
        let tous = self.entretien.programmes.lock().map(|l| l.clone()).unwrap_or_default();
        let autres: Vec<PathBuf> = tous.iter().filter(|a| a.id != p.id).filter_map(|a| a.emplacement.clone()).collect();
        let autres_noms = programmes::autres_noms(&tous, &p.id);
        let processus = self.systeme.executables_en_cours();
        let env = |n: &str| (self.env)(n).map(PathBuf::from);
        let mut bases = Vec::new();
        if let Some(r) = env("APPDATA") {
            bases.push(r);
        }
        if let Some(l) = env("LOCALAPPDATA") {
            bases.push(l.join("Programs"));
            bases.push(l);
        }
        let bases_information: Vec<PathBuf> =
            ["ProgramFiles", "ProgramFiles(x86)", "ProgramData"].iter().filter_map(|n| env(n)).collect();
        let existe = |c: &Path| c.is_dir();
        let recherche = Recherche {
            bases,
            bases_information,
            autres_emplacements: &autres,
            processus: &processus,
            autres_noms: &autres_noms,
            interdits: &self.interdits,
            existe: &existe,
            donnees: &programmes::contient_des_donnees,
        };
        let trouves = programmes::restes(&p, &recherche);
        let mut vues = Vec::new();
        let mut gardes = Vec::new();
        for r in trouves {
            let cle = format!("{:x}", self.prochain_id());
            vues.push(ResteVue {
                cle: cle.clone(),
                chemin: affichable(&r.chemin),
                coche: r.installation && r.deplacable && !r.donnees,
                deplacable: r.deplacable,
                donnees: r.donnees,
                taille: mesurer_rapide(&r.chemin).taille,
            });
            // Seuls les restes déplaçables gardent une clé : les autres sont montrés, jamais choisis.
            if r.deplacable {
                gardes.push((cle, p.id.clone(), r.chemin));
            }
        }
        if let Ok(mut restes) = self.entretien.restes.lock() {
            restes.retain(|(_, programme, _)| programme != &p.id);
            restes.extend(gardes);
        }
        Ok(vues)
    }

    /// L'aperçu des restes cochés : chaque dossier part entier à la corbeille, revérifié par les
    /// interdits ; un reste non déplaçable ou inconnu est refusé.
    pub fn preparer_restes(&self, id: &str, cles: &[String]) -> Result<ApercuVue, String> {
        let p = self.programme(id)?;
        if cles.is_empty() {
            return Err("Aucun reste coché.".into());
        }
        let restes = self.entretien.restes.lock().map(|r| r.clone()).unwrap_or_default();
        let mut choix = Vec::new();
        let mut ecartes = Vec::new();
        let nom = format!("Fichiers laissés par {}", p.nom);
        for cle in cles {
            // Un reste inconnu ou interdit est écarté ; les autres restent dans l'aperçu (spec 040).
            let Some((_, _, chemin)) = restes.iter().find(|(c, programme, _)| c == cle && programme == &p.id) else {
                ecartes.push(EcarteVue {
                    regle: REGLE_RESTES.into(),
                    nom: nom.clone(),
                    cle: Some(cle.clone()),
                    raison: "Reste inconnu : relancez la recherche.".into(),
                });
                continue;
            };
            if self.interdits.verifier(chemin).is_err() || self.interdits.trop_large(chemin) {
                ecartes.push(EcarteVue {
                    regle: REGLE_RESTES.into(),
                    nom: nom.clone(),
                    cle: Some(cle.clone()),
                    raison: format!("Clean ne déplace pas {}.", affichable(chemin)),
                });
                continue;
            }
            choix.push(Choix {
                regle: REGLE_RESTES.into(),
                nom: nom.clone(),
                exclure: Vec::new(),
                programmes: Vec::new(),
                emplacements: vec![Emplacement {
                    libelle: chemin.file_name().map(|n| n.to_string_lossy().into_owned()),
                    ..Emplacement::simple(chemin.clone(), Methode::Dossier)
                }],
            });
        }
        if choix.is_empty() {
            let raisons: Vec<String> = ecartes.into_iter().map(|e| e.raison).collect();
            return Err(raisons.join(" "));
        }
        self.preparer_choix(choix, Vec::new(), ecartes, false, &|_| {})
    }
}
