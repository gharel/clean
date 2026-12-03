//! Mesure de la taille sur le disque d'un dossier, en parallèle, sans jamais suivre un lien.

use std::collections::HashMap;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::sync::Mutex;
use std::time::SystemTime;

use serde::Serialize;

use crate::win::{self, IdFichier};

/// Résultat d'une mesure.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Mesure {
    /// Taille sur le disque ; un fichier à plusieurs liens physiques compte une fois.
    pub taille: u64,
    /// Ce que la suppression libérerait : sans les fichiers dont un autre lien physique
    /// se trouve hors de ce qui est mesuré.
    pub liberable: u64,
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
        self.liberable += autre.liberable;
        self.fichiers += autre.fichiers;
        self.dossiers += autre.dossiers;
        self.liens += autre.liens;
        self.en_ligne += autre.en_ligne;
        self.erreurs += autre.erreurs;
        self.modifie = self.modifie.max(autre.modifie);
    }
}

struct Lien {
    taille: u64,
    liens: u32,
    vus: u32,
}

struct Etat {
    total: Mutex<Mesure>,
    liens_physiques: Mutex<HashMap<IdFichier, Lien>>,
}

fn secondes(date: SystemTime) -> Option<u64> {
    date.duration_since(SystemTime::UNIX_EPOCH).ok().map(|d| d.as_secs())
}

const EN_LIGNE: u32 = win::ATTR_HORS_LIGNE | win::ATTR_RAPPEL_OUVERTURE | win::ATTR_RAPPEL_LECTURE;

/// Mesure un fichier ou un dossier. Le chemin devrait être canonique (`\\?\…`) pour que les
/// chemins de plus de 260 caractères soient lus.
pub fn mesurer(racine: &Path) -> Mesure {
    mesurer_sauf(racine, &[])
}

/// Comme [`mesurer`], sans les entrées de premier niveau nommées dans `exclure`
/// (« claude » dans Temp, qui a sa propre règle).
pub fn mesurer_sauf(racine: &Path, exclure: &[String]) -> Mesure {
    let etat = Etat { total: Mutex::new(Mesure::default()), liens_physiques: Mutex::new(HashMap::new()) };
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
            let mut locale = Mesure::default();
            compter_fichier(racine, &meta, &etat, &mut locale);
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
    for lien in etat.liens_physiques.into_inner().unwrap_or_default().into_values() {
        mesure.taille += lien.taille;
        if lien.vus >= lien.liens {
            mesure.liberable += lien.taille;
        }
    }
    mesure
}

fn parcourir<'a>(dossier: &Path, exclure: &[String], etat: &'a Etat, portee: &rayon::Scope<'a>) {
    let mut locale = Mesure::default();
    match fs::read_dir(dossier) {
        Ok(entrees) => {
            for entree in entrees {
                let Ok(entree) = entree else {
                    locale.erreurs += 1;
                    continue;
                };
                if !exclure.is_empty() {
                    let nom = entree.file_name();
                    if exclure.iter().any(|e| e.eq_ignore_ascii_case(&nom.to_string_lossy())) {
                        continue;
                    }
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
    if let Ok(mut total) = etat.total.lock() {
        total.ajouter(&locale);
    }
}

fn compter_fichier(chemin: &Path, meta: &fs::Metadata, etat: &Etat, locale: &mut Mesure) {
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
                locale.liberable += infos.taille_disque;
            }
        },
        Err(_) => locale.erreurs += 1,
    }
}
