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
            let racine = verifier_dossier(&emplacement.chemin, interdits, false)?;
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
        Methode::Fichiers => {
            // Des fichiers précis (un modèle d'Ollama) : chacun doit être dans le dossier de
            // l'emplacement, et passe les mêmes garde-fous qu'un élément de contenu.
            let racine = verifier_dossier(&emplacement.chemin, interdits, true)?;
            for chemin in &emplacement.fichiers {
                match verifier_element(chemin, &racine, Methode::Contenu, interdits) {
                    Ok(element) if !element.dossier => elements.push(element),
                    Ok(element) => laisses.push(Laisse { chemin: element.chemin, raison: "est un dossier".into() }),
                    Err(refus) => laisses.push(Laisse { chemin: chemin.clone(), raison: refus.to_string() }),
                }
            }
            racine
        }
        // Un disque virtuel se compacte : il ne part jamais à la corbeille.
        Methode::Compacter => return Err(Refus::Compacter),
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
fn verifier_dossier(chemin: &Path, interdits: &Interdits, fichiers_seuls: bool) -> Result<PathBuf, Refus> {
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
    if fichiers_seuls {
        interdits.verifier_hors_arbres(&canonique)?;
    } else {
        interdits.verifier_emplacement(&canonique)?;
    }
    let racine = win::racine_volume(&canonique).map_err(|e| Refus::Volume(e.to_string()))?;
    win::volume_local_avec_corbeille(&racine).map_err(Refus::Volume)?;
    Ok(canonique)
}

/// Vérifie qu'un chemin peut partir pour cet emplacement et rend sa forme canonique :
/// garde-fous de [`chemins::verifier_cible`], plus l'appartenance à l'emplacement.
pub fn autoriser(chemin: &Path, emplacement: &Path, methode: Methode, interdits: &Interdits) -> Result<PathBuf, Refus> {
    let canonique = chemins::verifier_cible(chemin, interdits)?;
    let dedans = match methode {
        Methode::Contenu | Methode::Fichiers => chemins::est_strictement_dans(&canonique, emplacement),
        Methode::Dossier => chemins::est_dans(&canonique, emplacement),
        Methode::Compacter => false,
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

/// Vrai si `texte` (chemin d'exécutable ou ligne de commande, en minuscules) désigne `chemin`
/// ou quelque chose dedans. `chemin` : en minuscules, sans préfixe `\\?\` ni barre finale.
fn designe(texte: &str, chemin: &str) -> bool {
    let obliques = chemin.replace('\\', "/");
    [chemin, obliques.as_str()].iter().any(|c| {
        texte.match_indices(c).any(|(i, _)| {
            matches!(texte[i + c.len()..].chars().next(), None | Some('\\' | '/' | '"' | '\'' | ' ' | ';'))
        })
    })
}

/// Les programmes en cours lancés depuis ce qui partirait : leur exécutable, ou un chemin de
/// leur ligne de commande (un script lancé par `node`, `python`…), est dans un élément de l'aperçu.
/// Rend chaque nom une fois, avec le nombre d'exemplaires.
pub fn programmes_dans(apercus: &[Apercu]) -> Vec<String> {
    let chemins: Vec<String> = apercus
        .iter()
        .flat_map(|a| &a.elements)
        .map(|e| {
            let texte = e.chemin.display().to_string();
            texte.strip_prefix(r"\\?\").unwrap_or(&texte).trim_end_matches('\\').to_lowercase()
        })
        .collect();
    if chemins.is_empty() {
        return Vec::new();
    }
    let mut trouves: Vec<(String, usize)> = Vec::new();
    for p in win::processus_detailles().unwrap_or_default() {
        let textes = [p.image.as_deref(), p.ligne.as_deref()].into_iter().flatten().map(str::to_lowercase);
        let concerne = textes.into_iter().any(|t| chemins.iter().any(|c| designe(&t, c)));
        if concerne {
            match trouves.iter_mut().find(|(nom, _)| nom.eq_ignore_ascii_case(&p.nom)) {
                Some((_, n)) => *n += 1,
                None => trouves.push((p.nom, 1)),
            }
        }
    }
    trouves.into_iter().map(|(nom, n)| if n > 1 { format!("{nom} ({n} fois)") } else { nom }).collect()
}

/// Les programmes de la règle qui tournent en ce moment (à fermer avant de vider).
pub fn programmes_ouverts(programmes: &[String]) -> Vec<String> {
    if programmes.is_empty() {
        return Vec::new();
    }
    let en_cours = win::processus().unwrap_or_default();
    programmes.iter().filter(|p| en_cours.iter().any(|e| e.eq_ignore_ascii_case(p))).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::designe;

    #[test]
    fn designe_un_chemin_et_ce_qu_il_contient_seulement() {
        let c = r"c:\u\npm-cache\_npx";
        assert!(designe(r"c:\u\npm-cache\_npx\abc\node_modules\x\index.js", c));
        assert!(designe(r#"node "c:\u\npm-cache\_npx\abc\x.js" --stdio"#, c));
        assert!(designe("node c:/u/npm-cache/_npx/abc/x.js", c));
        assert!(designe(r"cd c:\u\npm-cache\_npx", c));
        assert!(!designe(r"c:\u\npm-cache\_npx-autre\x.js", c), "un voisin au nom qui commence pareil");
        assert!(!designe(r"c:\u\npm-cache\_cacache\x", c));
    }
}
