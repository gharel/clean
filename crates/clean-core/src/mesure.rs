//! Mesure de la taille sur le disque d'un dossier, en parallèle, sans jamais suivre un lien.
//!
//! Deux précisions :
//! - **rapide** ([`mesurer_rapide_sauf`]) : tout vient de la liste de chaque dossier, aucun fichier
//!   n'est ouvert. Un fichier lié plusieurs fois *dans* le dossier compte une fois ; ce que la
//!   suppression libérerait n'est pas connu (`liberable` vaut `None`).
//! - **exacte** ([`mesurer`]) : chaque fichier est interrogé pour son nombre de liens physiques ;
//!   `liberable` exclut les fichiers dont un autre lien reste hors du dossier. Sert à l'aperçu.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::sync::Mutex;
use std::time::SystemTime;

use serde::Serialize;

use crate::win::{self, EntreeDossier, IdFichier};

/// Résultat d'une mesure.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Mesure {
    /// Taille sur le disque ; un fichier à plusieurs liens physiques compte une fois.
    pub taille: u64,
    /// Ce que la suppression libérerait : sans les fichiers dont un autre lien physique se
    /// trouve hors de ce qui est mesuré. `None` en mesure rapide (pas connu).
    pub liberable: Option<u64>,
    /// Taille logique, chaque lien physique compté : c'est elle que la corbeille de Windows compte
    /// (spec 042). Mesure exacte seulement ; zéro en mesure rapide.
    #[serde(skip)]
    pub logique: u64,
    pub fichiers: u64,
    pub dossiers: u64,
    /// Jonctions et liens symboliques rencontrés (ni suivis, ni comptés).
    pub liens: u64,
    /// Fichiers « disponibles en ligne seulement » (comptés zéro).
    pub en_ligne: u64,
    /// Entrées illisibles (droits, fichier disparu pendant la mesure).
    pub erreurs: u64,
    /// Date de modification la plus récente, en secondes depuis 1970.
    pub modifie: Option<u64>,
}

impl Mesure {
    fn ajouter(&mut self, autre: &Mesure) {
        self.taille += autre.taille;
        self.liberable = match (self.liberable, autre.liberable) {
            (Some(a), Some(b)) => Some(a + b),
            _ => None,
        };
        self.logique += autre.logique;
        self.fichiers += autre.fichiers;
        self.dossiers += autre.dossiers;
        self.liens += autre.liens;
        self.en_ligne += autre.en_ligne;
        self.erreurs += autre.erreurs;
        self.modifie = self.modifie.max(autre.modifie);
    }

    fn vide(exacte: bool) -> Mesure {
        Mesure { liberable: exacte.then_some(0), ..Mesure::default() }
    }
}

const EN_LIGNE: u32 = win::ATTR_HORS_LIGNE | win::ATTR_RAPPEL_OUVERTURE | win::ATTR_RAPPEL_LECTURE;
const DOSSIER: u32 = 0x10;

fn secondes(date: SystemTime) -> Option<u64> {
    date.duration_since(SystemTime::UNIX_EPOCH).ok().map(|d| d.as_secs())
}

fn exclu(nom: &str, exclure: &[String]) -> bool {
    exclure.iter().any(|e| e.eq_ignore_ascii_case(nom))
}

// ---------------------------------------------------------------------------------------------
// Mesure exacte
// ---------------------------------------------------------------------------------------------

struct Lien {
    taille: u64,
    liens: u32,
    vus: u32,
}

struct Etat<'c> {
    total: Mutex<Mesure>,
    liens_physiques: Mutex<HashMap<IdFichier, Lien>>,
    /// Fichiers comptés en cours de route (progression de l'aperçu, spec 023).
    compteur: Option<&'c std::sync::atomic::AtomicU64>,
}

/// Mesure exacte d'un fichier ou d'un dossier. Le chemin devrait être canonique (`\\?\…`) pour
/// que les chemins de plus de 260 caractères soient lus.
pub fn mesurer(racine: &Path) -> Mesure {
    mesurer_sauf(racine, &[])
}

/// Comme [`mesurer`], sans les entrées de premier niveau nommées dans `exclure`
/// (« claude » dans Temp, qui a sa propre règle).
pub fn mesurer_sauf(racine: &Path, exclure: &[String]) -> Mesure {
    mesurer_compte_sauf(racine, exclure, None)
}

/// Comme [`mesurer`], en ajoutant à `compteur` les fichiers au fil de la mesure.
pub fn mesurer_compte(racine: &Path, compteur: Option<&std::sync::atomic::AtomicU64>) -> Mesure {
    mesurer_compte_sauf(racine, &[], compteur)
}

fn mesurer_compte_sauf(racine: &Path, exclure: &[String], compteur: Option<&std::sync::atomic::AtomicU64>) -> Mesure {
    let etat = Etat { total: Mutex::new(Mesure::vide(true)), liens_physiques: Mutex::new(HashMap::new()), compteur };
    match fs::symlink_metadata(racine) {
        Ok(meta) if meta.file_attributes() & win::ATTR_REPARSE != 0 => {
            if let Ok(mut total) = etat.total.lock() {
                total.liens += 1;
            }
        }
        Ok(meta) if meta.is_dir() => {
            rayon::scope(|portee| parcourir(racine, exclure, &etat, portee));
            if let Ok(mut total) = etat.total.lock() {
                total.dossiers += 1;
            }
        }
        Ok(meta) => {
            let mut locale = Mesure::vide(true);
            compter_fichier(racine, &meta, &etat, &mut locale);
            if let Some(c) = etat.compteur {
                c.fetch_add(locale.fichiers, std::sync::atomic::Ordering::Relaxed);
            }
            if let Ok(mut total) = etat.total.lock() {
                total.ajouter(&locale);
            }
        }
        Err(_) => {
            if let Ok(mut total) = etat.total.lock() {
                total.erreurs += 1;
            }
        }
    }
    let mut mesure = etat.total.into_inner().unwrap_or_default();
    // Un fichier à plusieurs liens physiques compte une fois dans la taille ; il n'est
    // libérable que si tous ses liens sont dans ce qui est mesuré.
    let mut liberable = mesure.liberable.unwrap_or(0);
    for lien in etat.liens_physiques.into_inner().unwrap_or_default().into_values() {
        mesure.taille += lien.taille;
        if lien.vus >= lien.liens {
            liberable += lien.taille;
        }
    }
    mesure.liberable = Some(liberable);
    mesure
}

fn parcourir<'a>(dossier: &Path, exclure: &[String], etat: &'a Etat<'a>, portee: &rayon::Scope<'a>) {
    let mut locale = Mesure::vide(true);
    match fs::read_dir(dossier) {
        Ok(entrees) => {
            for entree in entrees {
                let Ok(entree) = entree else {
                    locale.erreurs += 1;
                    continue;
                };
                if !exclure.is_empty() && exclu(&entree.file_name().to_string_lossy(), exclure) {
                    continue;
                }
                // Sur Windows, ces métadonnées viennent de l'énumération : pas d'appel de plus.
                let Ok(meta) = entree.metadata() else {
                    locale.erreurs += 1;
                    continue;
                };
                let chemin = entree.path();
                if meta.file_attributes() & win::ATTR_REPARSE != 0 && (meta.is_dir() || meta.is_symlink()) {
                    locale.liens += 1;
                } else if meta.is_dir() {
                    locale.dossiers += 1;
                    portee.spawn(move |portee| parcourir(&chemin, &[], etat, portee));
                } else {
                    compter_fichier(&chemin, &meta, etat, &mut locale);
                }
            }
        }
        Err(_) => locale.erreurs += 1,
    }
    if let Some(c) = etat.compteur {
        c.fetch_add(locale.fichiers, std::sync::atomic::Ordering::Relaxed);
    }
    if let Ok(mut total) = etat.total.lock() {
        total.ajouter(&locale);
    }
}

fn compter_fichier(chemin: &Path, meta: &fs::Metadata, etat: &Etat<'_>, locale: &mut Mesure) {
    let attributs = meta.file_attributes();
    if attributs & win::ATTR_REPARSE != 0 && meta.is_symlink() {
        locale.liens += 1;
        return;
    }
    locale.fichiers += 1;
    locale.modifie = locale.modifie.max(meta.modified().ok().and_then(secondes));
    if attributs & EN_LIGNE != 0 {
        locale.en_ligne += 1;
        return;
    }
    locale.logique += meta.len();
    match win::infos_fichier(chemin, attributs) {
        Ok(infos) => match infos.id {
            Some(id) if infos.liens > 1 => {
                if let Ok(mut liens) = etat.liens_physiques.lock() {
                    let lien =
                        liens.entry(id).or_insert(Lien { taille: infos.taille_disque, liens: infos.liens, vus: 0 });
                    lien.vus += 1;
                }
            }
            _ => {
                locale.taille += infos.taille_disque;
                locale.liberable = locale.liberable.map(|l| l + infos.taille_disque);
            }
        },
        Err(_) => locale.erreurs += 1,
    }
}

// ---------------------------------------------------------------------------------------------
// Mesure rapide
// ---------------------------------------------------------------------------------------------

struct EtatRapide {
    total: Mutex<Mesure>,
    vus: Mutex<HashSet<[u8; 16]>>,
}

/// Mesure rapide : aucun fichier n'est ouvert. `liberable` vaut `None`.
pub fn mesurer_rapide(racine: &Path) -> Mesure {
    mesurer_rapide_sauf(racine, &[])
}

/// Comme [`mesurer_rapide`], sans les entrées de premier niveau nommées dans `exclure`.
pub fn mesurer_rapide_sauf(racine: &Path, exclure: &[String]) -> Mesure {
    match fs::symlink_metadata(racine) {
        Ok(meta) if meta.file_attributes() & win::ATTR_REPARSE != 0 => Mesure { liens: 1, ..Mesure::default() },
        Ok(meta) if meta.is_dir() => {
            let etat = EtatRapide { total: Mutex::new(Mesure::vide(false)), vus: Mutex::new(HashSet::new()) };
            rayon::scope(|portee| parcourir_rapide(racine, exclure, &etat, portee));
            let mut mesure = etat.total.into_inner().unwrap_or_default();
            mesure.dossiers += 1;
            mesure
        }
        // Un fichier seul : la mesure exacte ne coûte qu'une ouverture.
        Ok(_) => Mesure { liberable: None, ..mesurer(racine) },
        Err(_) => Mesure { erreurs: 1, ..Mesure::default() },
    }
}

fn parcourir_rapide<'a>(dossier: &Path, exclure: &[String], etat: &'a EtatRapide, portee: &rayon::Scope<'a>) {
    let mut locale = Mesure::vide(false);
    let mut fichiers: Vec<([u8; 16], u64)> = Vec::new();
    let mut sous_dossiers = Vec::new();
    let resultat = win::lire_dossier(dossier, &mut |entree: EntreeDossier| {
        if !exclure.is_empty() && exclu(&entree.nom.to_string_lossy(), exclure) {
            return;
        }
        if entree.attributs & win::ATTR_REPARSE != 0 && entree.attributs & DOSSIER != 0 {
            locale.liens += 1;
        } else if entree.attributs & DOSSIER != 0 {
            locale.dossiers += 1;
            sous_dossiers.push(dossier.join(&entree.nom));
        } else {
            locale.fichiers += 1;
            locale.modifie = locale.modifie.max(entree.modifie);
            if entree.attributs & EN_LIGNE != 0 {
                locale.en_ligne += 1;
            } else if entree.attributs & (win::ATTR_COMPRESSE | win::ATTR_CREUX) != 0 {
                // Rares : la liste du dossier ne dit pas ce qu'ils occupent vraiment.
                match win::taille_occupee(&dossier.join(&entree.nom)) {
                    Ok(taille) => fichiers.push((entree.id, taille)),
                    Err(_) => locale.erreurs += 1,
                }
            } else {
                fichiers.push((entree.id, entree.taille_disque));
            }
        }
    });
    if resultat.is_err() {
        locale.erreurs += 1;
    }
    for sous in sous_dossiers {
        portee.spawn(move |portee| parcourir_rapide(&sous, &[], etat, portee));
    }
    // Un fichier lié plusieurs fois dans le dossier mesuré compte une fois.
    if let Ok(mut vus) = etat.vus.lock() {
        for (id, taille) in fichiers {
            if vus.insert(id) {
                locale.taille += taille;
            }
        }
    }
    if let Ok(mut total) = etat.total.lock() {
        total.ajouter(&locale);
    }
}

// ---------------------------------------------------------------------------------------------
// Emplacements du catalogue
// ---------------------------------------------------------------------------------------------

/// Mesure rapide d'un emplacement du catalogue : son dossier (sans les entrées exclues, pour la
/// méthode « contenu »), ou la somme de ses fichiers (méthode « fichiers »).
pub fn mesurer_emplacement_rapide(emplacement: &crate::catalogue::Emplacement, exclure: &[String]) -> Mesure {
    use crate::catalogue::Methode;
    match emplacement.methode {
        Methode::Fichiers | Methode::Compacter => {
            let mut total = Mesure::vide(false);
            for fichier in &emplacement.fichiers {
                total.ajouter(&mesurer_rapide(fichier));
            }
            total.liberable = None;
            total
        }
        Methode::Contenu => mesurer_rapide_sauf(&emplacement.chemin, exclure),
        Methode::Dossier => mesurer_rapide(&emplacement.chemin),
    }
}
