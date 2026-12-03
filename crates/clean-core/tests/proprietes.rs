//! Tests par propriétés : des milliers de chemins générés au hasard.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod commun;

use std::path::Path;
use std::sync::LazyLock;

use clean_core::apercu::autoriser;
use clean_core::catalogue::Methode;
use clean_core::chemins::{Interdits, verifier_cible};
use commun::*;
use proptest::prelude::*;

static INTERDITS: LazyLock<Interdits> = LazyLock::new(Interdits::du_systeme);

fn bases_protegees() -> Vec<String> {
    let profil = std::env::var("USERPROFILE").unwrap();
    let systeme = std::env::var("SystemRoot").unwrap();
    vec![
        r"C:\".into(),
        systeme.clone(),
        format!(r"{systeme}\System32"),
        format!(r"{systeme}\System32\drivers"),
        r"C:\Program Files".into(),
        r"C:\ProgramData".into(),
        r"C:\Users".into(),
        profil.clone(),
        format!(r"{profil}\Documents"),
        format!(r"{profil}\Pictures"),
        format!(r"{profil}\AppData"),
        format!(r"{profil}\AppData\Local"),
        format!(r"{profil}\AppData\Roaming"),
    ]
}

/// Réécrit un chemin sans changer ce qu'il désigne : casse, séparateurs, `.`, `x\..`, barre finale.
fn deguiser(base: &str, casse: &[bool], slash: &[bool], points: &[u8], finale: bool) -> String {
    let morceaux: Vec<&str> = base.split('\\').filter(|m| !m.is_empty()).collect();
    let mut sortie = String::new();
    for (i, morceau) in morceaux.iter().enumerate() {
        let mot: String = morceau
            .chars()
            .enumerate()
            .map(
                |(j, c)| if casse[(i * 7 + j) % casse.len()] { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() },
            )
            .collect();
        if i > 0 {
            sortie.push(if slash[i % slash.len()] { '/' } else { '\\' });
        }
        sortie.push_str(&mot);
        if i > 0 {
            match points[i % points.len()] % 4 {
                1 => sortie.push_str(r"\."),
                2 => sortie.push_str(r"\inexistant\.."),
                3 => sortie.push_str(r"\.\."),
                _ => {}
            }
        }
    }
    if morceaux.len() == 1 {
        sortie.push('\\');
    }
    if finale {
        sortie.push('\\');
    }
    sortie
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn aucun_deguisement_d_un_dossier_protege_ne_passe(
        index in 0usize..13,
        casse in prop::collection::vec(any::<bool>(), 16),
        slash in prop::collection::vec(any::<bool>(), 8),
        points in prop::collection::vec(any::<u8>(), 8),
        finale in any::<bool>(),
        verbatim in any::<bool>(),
    ) {
        let bases = bases_protegees();
        let base = &bases[index % bases.len()];
        let mut chemin = deguiser(base, &casse, &slash, &points, finale);
        if verbatim {
            // `\\?\` désactive toute normalisation : seuls les antislashs et les noms exacts passent.
            chemin = format!(r"\\?\{}", base);
        }
        let resultat = verifier_cible(Path::new(&chemin), &INTERDITS);
        prop_assert!(resultat.is_err(), "« {} » (depuis {}) accepté : {:?}", chemin, base, resultat);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// Les noms ordinaires (accents, idéogrammes, espaces, points intérieurs) sont acceptés
    /// dans un emplacement : les garde-fous ne refusent pas tout.
    #[test]
    fn un_nom_ordinaire_dans_l_emplacement_est_accepte(nom in "[a-zA-Z0-9éèàçœ漢字 _.()-]{1,40}") {
        let nom = nom.trim_end_matches(['.', ' ']).to_string();
        prop_assume!(!nom.is_empty() && nom.trim_start() == nom);
        let reserve = ["con", "prn", "aux", "nul", "com1", "lpt1"];
        prop_assume!(!reserve.contains(&nom.split('.').next().unwrap_or("").to_lowercase().as_str()));
        let bac = BacASable::nouveau("prop");
        let cible = bac.dossier("cache");
        let fichier = bac.fichier(&format!("cache\\{nom}"), b"x");
        let resultat = autoriser(&fichier, &cible, Methode::Contenu, &INTERDITS);
        prop_assert!(resultat.is_ok(), "« {} » refusé : {:?}", nom, resultat);
        prop_assert!(clean_core::chemins::est_strictement_dans(&resultat.unwrap(), &cible));
    }
}
