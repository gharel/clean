//! Programmes installés en double (spec 021) : une version plus ancienne du même programme, du même
//! éditeur, installée à côté d'une plus récente.
//!
//! « Même programme » : même nom une fois ses numéros de version retirés, le reste du nom compris
//! (« (64-bit) » et « (32-bit) » sont deux programmes). La version comparée est la `DisplayVersion`,
//! sinon celle du nom ; à version égale, rien n'est proposé. Les programmes protégés ou partagés
//! (runtimes, redistribuables, .NET, Java, pilotes), les jeux d'un lanceur et les applis du Store
//! ne le sont jamais. Chaque famille connue a son niveau et son conseil, écrits en données
//! (`catalogue/programmes/anciennes-versions.toml`, ADR 0004). Lecture seule : la désinstallation
//! reste celle de la spec 010.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::programmes::{Origine, Programme, editeur_court};

/// Les familles livrées avec Clean.
const FAMILLES: &str = include_str!("../../../catalogue/programmes/anciennes-versions.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Niveau {
    /// La version récente fait le même travail.
    Remplacee,
    /// Un projet, un environnement ou des données peuvent encore demander l'ancienne.
    AVerifier,
}

/// Une famille de programmes : son niveau et son conseil.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Famille {
    /// Début du nom sans ses numéros de version, en minuscules.
    #[serde(default)]
    pub nom: Option<String>,
    /// Mot cherché dans l'éditeur, en minuscules.
    #[serde(default)]
    pub editeur: Option<String>,
    pub niveau: Niveau,
    pub conseil: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Familles {
    /// Conseil d'une famille inconnue (« à vérifier »).
    pub defaut: String,
    #[serde(rename = "famille")]
    pub familles: Vec<Famille>,
}

/// Lit un fichier de familles.
pub fn lire(texte: &str) -> Result<Familles, toml::de::Error> {
    toml::from_str(texte)
}

fn familles() -> &'static Familles {
    static LUES: OnceLock<Familles> = OnceLock::new();
    // Le fichier est vérifié par les tests : sans lui, chaque ancienne version serait « à vérifier ».
    LUES.get_or_init(|| lire(FAMILLES).unwrap_or_else(|_| Familles { defaut: String::new(), familles: Vec::new() }))
}

/// Une ancienne version, et celle qui la remplace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ancienne {
    /// Identifiant de l'ancienne version.
    pub id: String,
    /// Identifiant de la version la plus récente du même programme.
    pub recente: String,
    pub niveau: Niveau,
    pub conseil: String,
}

/// Un mot du nom qui n'est qu'un numéro de version : « 2026 », « 3.12.7 », « v2 », « 2022.3.10f1 ».
fn est_version(mot: &str) -> bool {
    let m = mot.trim_matches(|c: char| "()[]{},;:".contains(c));
    let m = m.strip_prefix(['v', 'V']).unwrap_or(m);
    m.starts_with(|c: char| c.is_ascii_digit())
        && m.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
        && m.chars().filter(char::is_ascii_alphabetic).count() <= 2
}

/// Le nom sans ses numéros de version, en minuscules : « Python 3.12.7 (64-bit) » → « python (64-bit) ».
pub fn produit(nom: &str) -> Option<String> {
    let mots: Vec<String> = nom.split_whitespace().filter(|m| !est_version(m)).map(str::to_lowercase).collect();
    let texte = mots.join(" ").replace("()", "");
    let texte = texte.trim_matches(|c: char| c.is_whitespace() || "-–,:".contains(c)).to_string();
    (!texte.is_empty()).then_some(texte)
}

/// Les numéros d'une version : « 28.0.0.20 » → [28, 0, 0, 20], « 2022.3.10f1 » → [2022, 3, 10].
pub fn numeros(texte: &str) -> Option<Vec<u64>> {
    let texte = texte.trim().trim_start_matches(['v', 'V']);
    let v: Vec<u64> = texte
        .split('.')
        .map(|p| p.chars().take_while(char::is_ascii_digit).collect::<String>())
        .take_while(|p| !p.is_empty())
        .filter_map(|p| p.parse().ok())
        .collect();
    (!v.is_empty()).then_some(v)
}

/// Les numéros de version écrits dans le nom, mis bout à bout.
fn numeros_du_nom(nom: &str) -> Option<Vec<u64>> {
    let v: Vec<u64> = nom
        .split_whitespace()
        .filter(|m| est_version(m))
        .filter_map(|m| numeros(m.trim_matches(|c: char| "()[]{},;:".contains(c))))
        .flatten()
        .collect();
    (!v.is_empty()).then_some(v)
}

/// Compare deux versions, les numéros manquants valant 0 (« 8.1 » = « 8.1.0 »).
pub fn comparer(a: &[u64], b: &[u64]) -> Ordering {
    (0..a.len().max(b.len()))
        .map(|i| a.get(i).copied().unwrap_or(0).cmp(&b.get(i).copied().unwrap_or(0)))
        .find(|o| o.is_ne())
        .unwrap_or(Ordering::Equal)
}

fn candidat(p: &Programme) -> bool {
    p.protection.is_none() && p.lanceur.is_none() && p.origine != Origine::Store
}

/// La famille du programme, ou `None` (famille inconnue).
fn famille<'a>(familles: &'a Familles, produit: &str, editeur: &str) -> Option<&'a Famille> {
    familles.familles.iter().find(|f| {
        let nom = f
            .nom
            .as_deref()
            .is_none_or(|n| produit.strip_prefix(n).is_some_and(|reste| !reste.starts_with(char::is_alphanumeric)));
        let ed = f.editeur.as_deref().is_none_or(|e| editeur.contains(e));
        (f.nom.is_some() || f.editeur.is_some()) && nom && ed
    })
}

/// Les anciennes versions parmi `programmes`, selon les familles livrées avec Clean.
pub fn reperer(programmes: &[Programme]) -> Vec<Ancienne> {
    reperer_avec(programmes, familles())
}

/// Les anciennes versions parmi `programmes`, selon `familles`.
pub fn reperer_avec(programmes: &[Programme], familles: &Familles) -> Vec<Ancienne> {
    let mut groupes: HashMap<(String, String), Vec<&Programme>> = HashMap::new();
    for p in programmes.iter().filter(|p| candidat(p)) {
        if let Some(produit) = produit(&p.nom) {
            let editeur = p.editeur.as_deref().map(editeur_court).unwrap_or_default();
            groupes.entry((produit, editeur)).or_default().push(p);
        }
    }
    let mut anciennes = Vec::new();
    for ((produit, editeur), membres) in groupes {
        if membres.len() < 2 {
            continue;
        }
        let affichee: Vec<Option<Vec<u64>>> = membres.iter().map(|p| p.version.as_deref().and_then(numeros)).collect();
        let du_nom: Vec<Option<Vec<u64>>> = membres.iter().map(|p| numeros_du_nom(&p.nom)).collect();
        // Une même échelle pour tout le groupe : la version affichée si tous l'ont, sinon celle du
        // nom si tous l'ont, sinon seulement ceux qui ont une version affichée.
        let versions =
            if affichee.iter().all(Option::is_some) || !du_nom.iter().all(Option::is_some) { affichee } else { du_nom };
        let comparables: Vec<(&Programme, Vec<u64>)> =
            membres.iter().zip(versions).filter_map(|(p, v)| v.map(|v| (*p, v))).collect();
        let Some((recente, plus_haute)) = comparables.iter().max_by(|a, b| comparer(&a.1, &b.1)) else { continue };
        let (niveau, conseil) = match famille(familles, &produit, &editeur) {
            Some(f) => (f.niveau, f.conseil.clone()),
            None => (Niveau::AVerifier, familles.defaut.clone()),
        };
        for (p, v) in &comparables {
            if comparer(v, plus_haute).is_lt() {
                anciennes.push(Ancienne {
                    id: p.id.clone(),
                    recente: recente.id.clone(),
                    niveau,
                    conseil: conseil.clone(),
                });
            }
        }
    }
    anciennes.sort_by(|a, b| a.id.cmp(&b.id));
    anciennes
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::programmes::{Desinstallation, Protection};

    fn p(id: &str, nom: &str, editeur: &str, version: Option<&str>) -> Programme {
        Programme {
            id: id.into(),
            origine: Origine::Machine,
            cle: id.into(),
            nom: nom.into(),
            editeur: Some(editeur.into()),
            version: version.map(String::from),
            date: None,
            date_approximative: false,
            emplacement: None::<PathBuf>,
            taille_declaree: None,
            dossier_donnees: None,
            dossier_paquet: None,
            desinstallation: Desinstallation::Parametres { raison: String::new() },
            protection: None,
            lanceur: None,
            display_icon: None,
        }
    }

    fn essai() -> Familles {
        lire(
            r#"
defaut = "Par défaut."
[[famille]]
editeur = "exemple"
niveau = "remplacee"
conseil = "Remplacée."
[[famille]]
nom = "python"
niveau = "a-verifier"
conseil = "Environnements."
"#,
        )
        .unwrap()
    }

    #[test]
    fn noms_et_versions() {
        assert_eq!(produit("Python 3.12.7 (64-bit)").as_deref(), Some("python (64-bit)"));
        assert_eq!(produit("Atelier 2027").as_deref(), Some("atelier"));
        assert_eq!(produit("Unity 2022.3.10f1").as_deref(), Some("unity"));
        assert_eq!(produit("Outil v2 (x64)").as_deref(), Some("outil (x64)"));
        assert_eq!(produit("Éditeur Pro - 1.2").as_deref(), Some("éditeur pro"));
        assert_eq!(produit("7-Zip 24.08 (x64)").as_deref(), Some("7-zip (x64)"));
        assert_eq!(produit("2048"), None);
        assert_eq!(numeros("28.0.0.20"), Some(vec![28, 0, 0, 20]));
        assert_eq!(numeros("2022.3.10f1"), Some(vec![2022, 3, 10]));
        assert_eq!(numeros("v1.2"), Some(vec![1, 2]));
        assert_eq!(numeros("bêta"), None);
        assert_eq!(numeros_du_nom("Atelier 2026 (64-bit)"), Some(vec![2026]));
        assert_eq!(comparer(&[8, 1], &[8, 1, 0]), Ordering::Equal);
        assert_eq!(comparer(&[27, 11, 1], &[28]), Ordering::Less);
        assert_eq!(comparer(&[2, 10, 38], &[2, 9]), Ordering::Greater);
    }

    #[test]
    fn une_ancienne_version_a_cote_d_une_recente() {
        let liste = [
            p("a26", "Atelier 2026", "Exemple Inc.", Some("27.11.1")),
            p("a27", "Atelier 2027", "Exemple Inc.", Some("28.0.0")),
            p("a25", "Atelier 2025", "Exemple Inc.", Some("26.4")),
            p("py11", "Python 3.11.9 (64-bit)", "Python Software Foundation", Some("3.11.9150.0")),
            p("py12", "Python 3.12.7 (64-bit)", "Python Software Foundation", Some("3.12.7150.0")),
            p("o1", "Outil 1.0", "Autre éditeur", None),
            p("o2", "Outil 2.0", "Autre éditeur", None),
        ];
        let a = reperer_avec(&liste, &essai());
        let ids: Vec<(&str, &str, Niveau)> = a.iter().map(|x| (x.id.as_str(), x.recente.as_str(), x.niveau)).collect();
        assert_eq!(
            ids,
            [
                ("a25", "a27", Niveau::Remplacee),
                ("a26", "a27", Niveau::Remplacee),
                ("o1", "o2", Niveau::AVerifier),
                ("py11", "py12", Niveau::AVerifier),
            ]
        );
        assert_eq!(a[0].conseil, "Remplacée.");
        assert_eq!(a[2].conseil, "Par défaut.", "famille inconnue : le conseil par défaut");
        assert_eq!(a[3].conseil, "Environnements.");
    }

    #[test]
    fn jamais_deux_programmes_differents() {
        let liste = [
            // Deux éditeurs.
            p("x1", "Outil 1.0", "Éditeur A", Some("1.0")),
            p("x2", "Outil 2.0", "Éditeur B", Some("2.0")),
            // Deux architectures.
            p("y32", "Lecteur 3.1 (32-bit)", "Éditeur", Some("3.1")),
            p("y64", "Lecteur 3.2 (64-bit)", "Éditeur", Some("3.2")),
            // Deux éditions.
            p("z1", "Atelier 2026", "Éditeur", Some("1")),
            p("z2", "Atelier Pro 2027", "Éditeur", Some("2")),
            // Même version : on ne sait pas laquelle est l'ancienne.
            p("e1", "Égal", "Éditeur", Some("4.0")),
            p("e2", "Égal", "Éditeur", Some("4.0.0")),
        ];
        assert!(reperer_avec(&liste, &essai()).is_empty());
    }

    #[test]
    fn jamais_un_programme_protege_partage_un_jeu_ou_une_appli_du_store() {
        let mut partage = p("r1", "Runtime Exemple 8.0.1 (x64)", "Exemple", Some("8.0.1"));
        partage.protection = Some(Protection::Partage);
        let mut jeu = p("j1", "Jeu 1.0", "Exemple", Some("1.0"));
        jeu.lanceur = Some("Steam".into());
        let mut store = p("s1", "Appli 1.0", "Exemple", Some("1.0"));
        store.origine = Origine::Store;
        let liste = [
            partage,
            p("r2", "Runtime Exemple 8.0.11 (x64)", "Exemple", Some("8.0.11")),
            jeu,
            p("j2", "Jeu 2.0", "Exemple", Some("2.0")),
            store,
            p("s2", "Appli 2.0", "Exemple", Some("2.0")),
        ];
        assert!(reperer_avec(&liste, &essai()).is_empty());
    }

    #[test]
    fn la_version_du_nom_quand_la_version_affichee_manque() {
        let liste = [p("n1", "Atelier 2026", "Exemple", None), p("n2", "Atelier 2027", "Exemple", Some("28.0"))];
        let a = reperer_avec(&liste, &essai());
        assert_eq!(a.len(), 1);
        assert_eq!((a[0].id.as_str(), a[0].recente.as_str()), ("n1", "n2"));
    }

    #[test]
    fn le_fichier_des_familles_est_valide() {
        let f = lire(FAMILLES).expect("anciennes-versions.toml se lit");
        assert!(!f.defaut.trim().is_empty());
        assert!(f.familles.len() >= 10);
        for famille in &f.familles {
            assert!(famille.nom.is_some() || famille.editeur.is_some(), "{famille:?}");
            for texte in famille.nom.iter().chain(&famille.editeur) {
                assert_eq!(texte, &texte.to_lowercase(), "en minuscules : {texte}");
                assert!(!texte.trim().is_empty());
            }
            assert!(!famille.conseil.trim().is_empty());
            assert!(!famille.conseil.starts_with("Ce qui") && !famille.conseil.starts_with("Ce que"));
        }
        assert!(f.familles.iter().any(|x| x.nom.as_deref() == Some("python") && x.niveau == Niveau::AVerifier));
    }
}
