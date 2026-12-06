//! Conseils sur l'utilité des programmes (spec 029), écrits en données
//! (`catalogue/programmes/conseils.toml`, ADR 0004). Des suggestions avec leur raison : jamais une
//! note, jamais un geste fait à votre place.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::categories::contient_mot;

const REGLES: &str = include_str!("../../../catalogue/programmes/conseils.toml");

/// Une famille de logiciels d'essai ou d'utilitaires ajoutés au PC neuf.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preinstalle {
    pub id: String,
    pub mots: Vec<String>,
    pub raison: String,
}

/// Un rôle : deux programmes du même rôle font souvent doublon.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Role {
    pub id: String,
    pub nom: String,
    pub mots: Vec<String>,
    pub raison: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Regles {
    #[serde(default)]
    pub preinstalle: Vec<Preinstalle>,
    #[serde(default)]
    pub role: Vec<Role>,
}

/// Lit et vérifie un fichier de conseils : identifiants uniques, mots en minuscules non vides,
/// raison terminée par un point.
pub fn lire(texte: &str) -> Result<Regles, String> {
    let r: Regles = toml::from_str(texte).map_err(|e| e.to_string())?;
    let mut ids = std::collections::HashSet::new();
    let toutes = r
        .preinstalle
        .iter()
        .map(|p| (&p.id, &p.mots, &p.raison))
        .chain(r.role.iter().map(|p| (&p.id, &p.mots, &p.raison)));
    for (id, mots, raison) in toutes {
        if !ids.insert(id.clone()) {
            return Err(format!("identifiant en double : {id}"));
        }
        if mots.is_empty() || mots.iter().any(|m| m.trim().is_empty() || *m != m.to_lowercase()) {
            return Err(format!("{id} : mots vides ou avec majuscules"));
        }
        if !raison.ends_with('.') {
            return Err(format!("{id} : la raison doit finir par un point"));
        }
    }
    Ok(r)
}

pub fn regles() -> &'static Regles {
    static LUES: OnceLock<Regles> = OnceLock::new();
    LUES.get_or_init(|| lire(REGLES).unwrap_or(Regles { preinstalle: Vec::new(), role: Vec::new() }))
}

fn botte(textes: &[&str]) -> String {
    textes.iter().map(|t| t.to_lowercase()).collect::<Vec<_>>().join(" | ")
}

/// La famille « préinstallé » d'un programme, d'après son nom, son éditeur et son identifiant.
pub fn preinstalle<'a>(regles: &'a Regles, textes: &[&str]) -> Option<&'a Preinstalle> {
    let b = botte(textes);
    regles.preinstalle.iter().find(|p| p.mots.iter().any(|m| contient_mot(&b, m)))
}

/// Le rôle d'un programme, s'il en a un.
pub fn role<'a>(regles: &'a Regles, textes: &[&str]) -> Option<&'a Role> {
    let b = botte(textes);
    regles.role.iter().find(|p| p.mots.iter().any(|m| contient_mot(&b, m)))
}

/// Genre d'un conseil, du plus fort au plus faible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Genre {
    /// Composant dont d'autres programmes dépendent.
    Garder,
    /// Logiciel d'essai ou utilitaire ajouté au PC neuf.
    Preinstalle,
    /// Un autre programme du même rôle est installé.
    Doublon,
    /// Pas lancé depuis plus de six mois.
    Inutilise,
}

/// Six mois, en secondes : au-delà, un programme lancé est « pas utilisé depuis longtemps ».
pub const INUTILISE_APRES: u64 = 183 * 24 * 3600;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_fichier_livre_est_valide() {
        let r = lire(REGLES).unwrap();
        assert!(r.preinstalle.len() >= 3 && r.role.len() >= 5);
        assert!(!r.role.iter().any(|x| x.id == "navigateur"), "les navigateurs ne sont jamais en doublon");
    }

    #[test]
    fn reconnait_en_mots_entiers() {
        let r = regles();
        assert_eq!(role(r, &["7-Zip 24.08 (x64)", "Igor Pavlov"]).map(|x| x.id.as_str()), Some("compression"));
        assert_eq!(role(r, &["VLC media player", "VideoLAN"]).map(|x| x.id.as_str()), Some("lecteur-video"));
        assert!(role(r, &["Navigateur Exemple", "Exemple"]).is_none());
        assert!(role(r, &["Clavier vlcx", ""]).is_none(), "mot entier seulement");
        assert_eq!(preinstalle(r, &["WildTangent Games App", ""]).map(|x| x.id.as_str()), Some("jeux-preinstalles"));
    }

    #[test]
    fn refuse_un_fichier_mal_ecrit() {
        assert!(lire("[[role]]\nid = \"a\"\nnom = \"a\"\nmots = [\"A\"]\nraison = \"x.\"").is_err());
        assert!(lire("[[role]]\nid = \"a\"\nnom = \"a\"\nmots = [\"a\"]\nraison = \"sans point\"").is_err());
        let double = "[[role]]\nid = \"a\"\nnom = \"a\"\nmots = [\"a\"]\nraison = \"x.\"\n[[preinstalle]]\nid = \"a\"\nmots = [\"b\"]\nraison = \"y.\"";
        assert!(lire(double).is_err());
    }
}
