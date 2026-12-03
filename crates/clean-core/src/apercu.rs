//! Aperçu : la liste exacte de ce qui partirait, avant toute action.

use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::catalogue::{Emplacement, Methode};
use crate::chemins::{self, Interdits, Refus};
use crate::mesure::{Mesure, mesurer};
use crate::win::{self, IdFichier};

/// Un élément qui partirait à la corbeille.
#[derive(Debug, Clone, Serialize)]
pub struct Element {
    pub chemin: PathBuf,
    pub dossier: bool,
    pub mesure: Mesure,
    /// Identité relevée à l'aperçu : l'élément est refusé s'il a été remplacé depuis.
    #[serde(skip)]
    pub(crate) id: IdFichier,
}

/// Ce qui reste en place, avec la raison.
#[derive(Debug, Clone, Serialize)]
pub struct Laisse {
    pub chemin: PathBuf,
    pub raison: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Apercu {
    pub emplacement: PathBuf,
    pub methode: Methode,
    pub elements: Vec<Element>,
    pub laisses: Vec<Laisse>,
    /// Taille sur le disque de ce qui partirait (ce qu'il faut de place dans la corbeille).
    pub taille: u64,
    /// Ce que le vidage de la corbeille libérerait ensuite.
    pub liberable: u64,
    pub fichiers: u64,
}

/// Prépare l'aperçu d'un emplacement. Ne modifie rien sur le disque.
pub fn preparer(emplacement: &Emplacement, exclure: &[String], interdits: &Interdits) -> Result<Apercu, Refus> {
    let mut elements = Vec::new();
    let mut laisses = Vec::new();
    let racine = match emplacement.methode {
        Methode::Contenu => {
            let racine = verifier_dossier(&emplacement.chemin, interdits)?;
            let entrees = fs::read_dir(&racine).map_err(|e| Refus::Illisible(e.to_string()))?;
            for entree in entrees {
                let Ok(entree) = entree else { continue };
                let nom = entree.file_name().to_string_lossy().into_owned();
                if exclure.iter().any(|e| e.eq_ignore_ascii_case(&nom)) {
                    continue;
                }
                let chemin = entree.path();
                match verifier_element(&chemin, &racine, Methode::Contenu, interdits) {
                    Ok(element) => elements.push(element),
                    Err(refus) => laisses.push(Laisse { chemin, raison: refus.to_string() }),
                }
            }
            racine
        }
        Methode::Dossier => {
            let element = verifier_element(&emplacement.chemin, &emplacement.chemin, Methode::Dossier, interdits)?;
            let racine = element.chemin.clone();
            elements.push(element);
            racine
        }
    };
    elements.sort_by_key(|e| std::cmp::Reverse(e.mesure.taille));
    let taille = elements.iter().map(|e| e.mesure.taille).sum();
    let liberable = elements.iter().map(|e| e.mesure.liberable.unwrap_or(0)).sum();
    let fichiers = elements.iter().map(|e| e.mesure.fichiers).sum();
    Ok(Apercu { emplacement: racine, methode: emplacement.methode, elements, laisses, taille, liberable, fichiers })
}

/// Un emplacement « contenu » : un vrai dossier (pas un lien), sur un disque fixe, qui ne
/// contient rien de protégé. Il n'est jamais déplacé lui-même.
fn verifier_dossier(chemin: &Path, interdits: &Interdits) -> Result<PathBuf, Refus> {
    if !chemin.is_absolute() {
        return Err(Refus::Relatif);
    }
    let meta = fs::symlink_metadata(chemin).map_err(|_| Refus::Absent)?;
    if meta.file_attributes() & win::ATTR_REPARSE != 0 {
        return Err(Refus::Lien);
    }
    if !meta.is_dir() {
        return Err(Refus::Illisible("n’est pas un dossier".into()));
    }
    let canonique = fs::canonicalize(chemin).map_err(|e| Refus::Illisible(e.to_string()))?;
    interdits.verifier_emplacement(&canonique)?;
    let racine = win::racine_volume(&canonique).map_err(|e| Refus::Volume(e.to_string()))?;
    win::volume_local_avec_corbeille(&racine).map_err(Refus::Volume)?;
    Ok(canonique)
}

/// Vérifie qu'un chemin peut partir pour cet emplacement et rend sa forme canonique :
/// garde-fous de [`chemins::verifier_cible`], plus l'appartenance à l'emplacement.
pub fn autoriser(chemin: &Path, emplacement: &Path, methode: Methode, interdits: &Interdits) -> Result<PathBuf, Refus> {
    let canonique = chemins::verifier_cible(chemin, interdits)?;
    let dedans = match methode {
        Methode::Contenu => chemins::est_strictement_dans(&canonique, emplacement),
        Methode::Dossier => chemins::est_dans(&canonique, emplacement),
    };
    if dedans { Ok(canonique) } else { Err(Refus::HorsEmplacement) }
}

fn verifier_element(
    chemin: &Path,
    emplacement: &Path,
    methode: Methode,
    interdits: &Interdits,
) -> Result<Element, Refus> {
    let canonique = autoriser(chemin, emplacement, methode, interdits)?;
    let id = win::id_fichier(&canonique).map_err(|e| Refus::Illisible(e.to_string()))?;
    let dossier = fs::symlink_metadata(&canonique).map(|m| m.is_dir()).unwrap_or(false);
    let mesure = mesurer(&canonique);
    Ok(Element { chemin: canonique, dossier, mesure, id })
}

/// Les programmes de la règle qui tournent en ce moment (à fermer avant de vider).
pub fn programmes_ouverts(programmes: &[String]) -> Vec<String> {
    if programmes.is_empty() {
        return Vec::new();
    }
    let en_cours = win::processus().unwrap_or_default();
    programmes.iter().filter(|p| en_cours.iter().any(|e| e.eq_ignore_ascii_case(p))).cloned().collect()
}
