//! Catalogue : une règle TOML par cible, dans `catalogue/`.

use std::collections::HashSet;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::chemins::{self, Interdits};
use crate::win;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Famille {
    Ia,
    Dev,
    Jeux,
    Systeme,
    Nav,
    Sync,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Niveau {
    /// Se recrée seul : rien à perdre.
    SeRecree,
    /// À vérifier : se récupère, mais avec un coût (téléchargement, réglage).
    AVerifier,
    /// Information : Clean montre, n'agit pas.
    Information,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Methode {
    /// Le contenu part, le dossier reste.
    Contenu,
    /// Le dossier entier part (dossier de build d'un projet).
    Dossier,
}

/// Recherche de dossiers de build dans les projets (`target` à côté d'un `Cargo.toml`…).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Recherche {
    pub racines: Vec<String>,
    pub nom: String,
    pub voisin: String,
    pub profondeur: u32,
    #[serde(default)]
    pub ignorer: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Regle {
    pub id: String,
    pub famille: Famille,
    pub nom: String,
    pub niveau: Niveau,
    pub consequence: String,
    pub methode: Methode,
    #[serde(default)]
    pub emplacements: Vec<String>,
    #[serde(default)]
    pub exclure: Vec<String>,
    #[serde(default)]
    pub programmes: Vec<String>,
    #[serde(default)]
    pub recherche: Option<Recherche>,
}

/// Les règles livrées avec Clean, intégrées à l'exécutable.
pub const INTEGRE: &[(&str, &str)] = &[
    ("cargo.toml", include_str!("../../../catalogue/cargo.toml")),
    ("claude-code-temp.toml", include_str!("../../../catalogue/claude-code-temp.toml")),
    ("huggingface.toml", include_str!("../../../catalogue/huggingface.toml")),
    ("node-modules.toml", include_str!("../../../catalogue/node-modules.toml")),
    ("npm.toml", include_str!("../../../catalogue/npm.toml")),
    ("npx.toml", include_str!("../../../catalogue/npx.toml")),
    ("pip.toml", include_str!("../../../catalogue/pip.toml")),
    ("playwright.toml", include_str!("../../../catalogue/playwright.toml")),
    ("pnpm.toml", include_str!("../../../catalogue/pnpm.toml")),
    ("rust-target.toml", include_str!("../../../catalogue/rust-target.toml")),
    ("temp.toml", include_str!("../../../catalogue/temp.toml")),
    ("uv.toml", include_str!("../../../catalogue/uv.toml")),
];

#[derive(Debug, thiserror::Error)]
#[error("{fichier} : {message}")]
pub struct ErreurCatalogue {
    pub fichier: String,
    pub message: String,
}

/// Variables d'environnement, injectables pour les tests.
pub type Environnement<'a> = &'a (dyn Fn(&str) -> Option<String> + Sync);

/// L'environnement réel du processus.
pub fn environnement_reel(nom: &str) -> Option<String> {
    std::env::var(nom).ok().filter(|v| !v.is_empty())
}

/// Remplace les `%VARIABLE%` ; `None` si une variable n'est pas définie.
pub fn developper(modele: &str, env: Environnement<'_>) -> Option<PathBuf> {
    let mut resultat = String::new();
    let mut reste = modele;
    while let Some(debut) = reste.find('%') {
        resultat.push_str(&reste[..debut]);
        let apres = &reste[debut + 1..];
        let fin = apres.find('%')?;
        resultat.push_str(&env(&apres[..fin])?);
        reste = &apres[fin + 1..];
    }
    resultat.push_str(reste);
    Some(PathBuf::from(resultat))
}

#[derive(Debug, Clone)]
pub struct Catalogue {
    pub regles: Vec<Regle>,
}

impl Catalogue {
    /// Lit et valide toutes les règles. La moindre règle invalide fait échouer le chargement.
    pub fn charger(
        fichiers: &[(&str, &str)],
        interdits: &Interdits,
        env: Environnement<'_>,
    ) -> Result<Catalogue, ErreurCatalogue> {
        let mut regles = Vec::new();
        let mut ids = HashSet::new();
        for (fichier, texte) in fichiers {
            let erreur = |message: String| ErreurCatalogue { fichier: (*fichier).to_string(), message };
            let regle: Regle = toml::from_str(texte).map_err(|e| erreur(e.to_string()))?;
            valider(&regle, fichier, interdits, env).map_err(erreur)?;
            if !ids.insert(regle.id.clone()) {
                return Err(erreur(format!("identifiant « {} » en double", regle.id)));
            }
            regles.push(regle);
        }
        Ok(Catalogue { regles })
    }

    pub fn integre(interdits: &Interdits) -> Result<Catalogue, ErreurCatalogue> {
        Catalogue::charger(INTEGRE, interdits, &environnement_reel)
    }

    pub fn regle(&self, id: &str) -> Option<&Regle> {
        self.regles.iter().find(|r| r.id == id)
    }
}

fn valider(regle: &Regle, fichier: &str, interdits: &Interdits, env: Environnement<'_>) -> Result<(), String> {
    let attendu = fichier.trim_end_matches(".toml");
    if regle.id != attendu {
        return Err(format!("l’identifiant « {} » doit être le nom du fichier (« {attendu} »)", regle.id));
    }
    if regle.nom.trim().is_empty() || regle.consequence.trim().is_empty() {
        return Err("nom et conséquence obligatoires".into());
    }
    if regle.famille == Famille::Sync && regle.niveau != Niveau::Information {
        return Err("une règle de synchronisation est en information seulement".into());
    }
    match (&regle.recherche, regle.emplacements.is_empty()) {
        (None, true) => return Err("ni emplacement ni recherche".into()),
        (Some(_), false) => return Err("emplacements et recherche sont exclusifs".into()),
        (Some(_), true) if regle.methode != Methode::Dossier => {
            return Err("une recherche vide des dossiers entiers : methode = \"dossier\"".into());
        }
        (None, false) if regle.methode != Methode::Contenu => {
            return Err("un emplacement fixe se vide de son contenu : methode = \"contenu\"".into());
        }
        _ => {}
    }
    for nom in regle.exclure.iter().chain(regle.recherche.iter().flat_map(|r| r.ignorer.iter())) {
        if nom.is_empty() || nom.contains(['\\', '/', '%']) || nom == "." || nom == ".." {
            return Err(format!("« {nom} » doit être un simple nom de dossier"));
        }
    }
    if let Some(recherche) = &regle.recherche {
        if recherche.nom.contains(['\\', '/']) || recherche.voisin.contains(['\\', '/']) {
            return Err("nom et voisin d’une recherche sont de simples noms".into());
        }
        if recherche.profondeur == 0 || recherche.profondeur > 12 {
            return Err("profondeur de recherche entre 1 et 12".into());
        }
    }
    // Un emplacement ne peut ni être protégé ni contenir quelque chose de protégé ; les
    // dossiers connus (profil, Temp…) sont acceptés comme emplacement « contenu », jamais déplacés.
    for modele in regle.emplacements.iter() {
        if let Some(chemin) = developper(modele, env) {
            if !chemin.is_absolute() {
                if !modele.starts_with('%') {
                    return Err(format!("emplacement {modele} : chemin relatif"));
                }
                // Variable de l'utilisateur mal réglée : l'emplacement sera ignoré, pas la règle.
                continue;
            }
            let chemin = chemins::canonique_ou_absolu(&chemin);
            verifier_emplacement_textuel(&chemin, interdits).map_err(|e| format!("emplacement {modele} : {e}"))?;
        }
    }
    Ok(())
}

fn verifier_emplacement_textuel(chemin: &Path, interdits: &Interdits) -> Result<(), chemins::Refus> {
    interdits.verifier_emplacement(chemin)
}

/// Emplacement résolu d'une règle, prêt à être mesuré ou vidé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emplacement {
    pub chemin: PathBuf,
    pub methode: Methode,
}

/// Les emplacements existants d'une règle (variables développées, doublons retirés).
pub fn resoudre(regle: &Regle, env: Environnement<'_>) -> Vec<Emplacement> {
    let mut vus = HashSet::new();
    let mut resultat = Vec::new();
    if let Some(recherche) = &regle.recherche {
        for racine in recherche.racines.iter().filter_map(|m| developper(m, env)).filter(|c| c.is_absolute()) {
            if let Ok(racine) = fs::canonicalize(&racine) {
                chercher(&racine, recherche, 0, &mut |chemin| {
                    if vus.insert(chemins::normaliser(&chemin)) {
                        resultat.push(Emplacement { chemin, methode: Methode::Dossier });
                    }
                });
            }
        }
    } else {
        for chemin in regle.emplacements.iter().filter_map(|m| developper(m, env)).filter(|c| c.is_absolute()) {
            let Ok(meta) = fs::symlink_metadata(&chemin) else { continue };
            if meta.file_attributes() & win::ATTR_REPARSE != 0 || !meta.is_dir() {
                continue;
            }
            if let Ok(chemin) = fs::canonicalize(&chemin)
                && vus.insert(chemins::normaliser(&chemin))
            {
                resultat.push(Emplacement { chemin, methode: regle.methode });
            }
        }
    }
    resultat
}

fn chercher(dossier: &Path, recherche: &Recherche, profondeur: u32, trouve: &mut dyn FnMut(PathBuf)) {
    if profondeur > recherche.profondeur {
        return;
    }
    let Ok(entrees) = fs::read_dir(dossier) else { return };
    let entrees: Vec<_> = entrees.flatten().collect();
    let a_voisin = entrees.iter().any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(&recherche.voisin));
    for entree in entrees {
        let Ok(meta) = entree.metadata() else { continue };
        if !meta.is_dir() || meta.file_attributes() & win::ATTR_REPARSE != 0 {
            continue;
        }
        let nom = entree.file_name().to_string_lossy().into_owned();
        if a_voisin && nom.eq_ignore_ascii_case(&recherche.nom) {
            trouve(entree.path());
            continue;
        }
        let ignore = nom.starts_with('.')
            || nom.starts_with('$')
            || recherche.ignorer.iter().any(|i| i.eq_ignore_ascii_case(&nom))
            || nom.eq_ignore_ascii_case(&recherche.nom);
        if !ignore {
            chercher(&entree.path(), recherche, profondeur + 1, trouve);
        }
    }
}
