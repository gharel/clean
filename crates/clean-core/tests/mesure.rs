//! Mesure : taille sur le disque juste, liens jamais suivis, liens physiques comptés une fois.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod commun;

use std::fs;
use std::process::Command;

use clean_core::mesure::mesurer;
use commun::*;

fn commande(programme: &str, args: &[&str], chemin: &std::path::Path) -> bool {
    Command::new(programme)
        .args(args)
        .arg(chemins_sans_prefixe(chemin))
        .output()
        .map(|s| s.status.success())
        .unwrap_or(false)
}

#[test]
fn taille_sur_le_disque_et_comptes() {
    let bac = BacASable::nouveau("mesure");
    bac.fichier("a/un.bin", &[1u8; 10_000]);
    bac.fichier("a/b/deux.bin", &[2u8; 100_000]);
    bac.fichier("a/b/c/vide.bin", b"");
    let mesure = mesurer(&bac.chemin("a"));
    assert_eq!(mesure.fichiers, 3);
    assert_eq!(mesure.dossiers, 3, "a, b et c");
    assert!(mesure.taille >= 110_000, "{}", mesure.taille);
    assert!(mesure.taille <= 110_000 + 3 * 65_536, "arrondi aux clusters trop grand : {}", mesure.taille);
    assert_eq!(mesure.liberable, Some(mesure.taille));
    assert_eq!(mesure.erreurs, 0);
    assert!(mesure.modifie.is_some());
}

#[test]
fn un_fichier_seul_se_mesure() {
    let bac = BacASable::nouveau("mesure-fichier");
    let fichier = bac.fichier("seul.bin", &[1u8; 70_000]);
    let mesure = mesurer(&fichier);
    assert_eq!(mesure.fichiers, 1);
    assert!(mesure.taille >= 70_000);
}

#[test]
fn liens_physiques_comptes_une_fois() {
    let bac = BacASable::nouveau("mesure-liens");
    let original = bac.fichier("dedans/original.bin", &[4u8; 200_000]);
    fs::hard_link(&original, bac.chemin("dedans/copie.bin")).unwrap();
    let mesure = mesurer(&bac.chemin("dedans"));
    assert_eq!(mesure.fichiers, 2);
    assert!(mesure.taille >= 200_000 && mesure.taille < 400_000, "compté deux fois : {}", mesure.taille);
    assert_eq!(mesure.liberable, Some(mesure.taille), "les deux liens sont dedans : libérable");

    fs::hard_link(&original, bac.chemin("dehors.bin")).unwrap();
    let mesure = mesurer(&bac.chemin("dedans"));
    assert_eq!(mesure.liberable, Some(0), "un lien reste dehors : rien de libérable");
}

#[test]
fn jonction_ni_suivie_ni_comptee() {
    let bac = BacASable::nouveau("mesure-jonction");
    let gros = bac.dossier("gros");
    bac.fichier("gros/lourd.bin", &[0u8; 1_000_000]);
    bac.fichier("mesure/petit.bin", &[0u8; 1000]);
    jonction(&bac.chemin("mesure/vers-gros"), &gros);
    lien_symbolique(&bac.chemin("mesure/lien-gros"), &gros);
    let mesure = mesurer(&bac.chemin("mesure"));
    assert_eq!(mesure.fichiers, 1);
    assert!(mesure.liens >= 1);
    assert!(mesure.taille < 100_000, "{}", mesure.taille);
    assert_eq!(mesurer(&bac.chemin("mesure/vers-gros")).taille, 0);
}

#[test]
fn fichier_compresse_compte_ce_qu_il_occupe() {
    let bac = BacASable::nouveau("mesure-compresse");
    let fichier = bac.fichier("zeros.bin", &vec![0u8; 4_000_000]);
    if !commande("compact", &["/C", "/Q"], &fichier) {
        eprintln!("compact indisponible : test sauté");
        return;
    }
    let mesure = mesurer(&fichier);
    assert!(mesure.taille < 1_000_000, "fichier compressé compté {} octets", mesure.taille);
}

#[test]
fn fichier_creux_compte_ce_qu_il_occupe() {
    let bac = BacASable::nouveau("mesure-creux");
    let fichier = bac.fichier("creux.bin", b"");
    if !commande("fsutil", &["sparse", "setflag"], &fichier) {
        eprintln!("fsutil indisponible : test sauté");
        return;
    }
    fs::OpenOptions::new().write(true).open(&fichier).unwrap().set_len(50_000_000).unwrap();
    let mesure = mesurer(&fichier);
    assert!(mesure.taille < 1_000_000, "fichier creux compté {} octets", mesure.taille);
}

#[test]
fn fichier_hors_ligne_compte_zero() {
    let bac = BacASable::nouveau("mesure-en-ligne");
    let fichier = bac.fichier("nuage.bin", &[1u8; 300_000]);
    if !commande("attrib", &["+O"], &fichier) {
        eprintln!("attrib +O indisponible : test sauté");
        return;
    }
    let mesure = mesurer(&bac.racine);
    assert_eq!(mesure.en_ligne, 1);
    assert_eq!(mesure.taille, 0);
    let _ = commande("attrib", &["-O"], &fichier);
}

#[test]
fn chemins_longs_et_unicode() {
    let bac = BacASable::nouveau("mesure-long");
    let profond = (0..14).map(|i| format!("niveau-{i:02}-{}", "y".repeat(20))).collect::<Vec<_>>().join("\\");
    bac.fichier(&format!("racine\\{profond}\\bout.bin"), &[1u8; 5000]);
    bac.fichier("racine\\漢字 😀\\é.bin", &[1u8; 5000]);
    let mesure = mesurer(&bac.chemin("racine"));
    assert_eq!(mesure.fichiers, 2);
    assert_eq!(mesure.erreurs, 0);
}

#[test]
fn chemin_absent() {
    let bac = BacASable::nouveau("mesure-absent");
    let mesure = mesurer(&bac.chemin("rien"));
    assert_eq!(mesure.erreurs, 1);
    assert_eq!(mesure.taille, 0);
}

/// La mesure rapide (liste des dossiers, aucun fichier ouvert) doit donner les mêmes tailles
/// que la mesure exacte, dans tous les cas particuliers.
#[test]
fn mesure_rapide_egale_mesure_exacte() {
    use clean_core::mesure::{mesurer_rapide, mesurer_rapide_sauf, mesurer_sauf};
    let bac = BacASable::nouveau("rapide");
    bac.fichier("r/a.bin", &[1u8; 10_000]);
    bac.fichier("r/b/c.bin", &[2u8; 1_000_000]);
    bac.fichier("r/b/vide.bin", b"");
    bac.fichier("r/petit.txt", b"quelques octets");
    let original = bac.fichier("r/lie/original.bin", &[4u8; 200_000]);
    fs::hard_link(&original, bac.chemin("r/lie/copie.bin")).unwrap();
    fs::hard_link(&original, bac.chemin("r/autre-lien.bin")).unwrap();
    let compresse = bac.fichier("r/zeros.bin", &vec![0u8; 4_000_000]);
    let _ = commande("compact", &["/C", "/Q"], &compresse);
    let creux = bac.fichier("r/creux.bin", b"");
    if commande("fsutil", &["sparse", "setflag"], &creux) {
        fs::OpenOptions::new().write(true).open(&creux).unwrap().set_len(50_000_000).unwrap();
    }
    let en_ligne = bac.fichier("r/nuage.bin", &[1u8; 300_000]);
    let _ = commande("attrib", &["+O"], &en_ligne);
    let gros = bac.dossier("gros");
    bac.fichier("gros/lourd.bin", &[0u8; 2_000_000]);
    jonction(&bac.chemin("r/vers-gros"), &gros);
    let profond = (0..14).map(|i| format!("n-{i:02}-{}", "z".repeat(20))).collect::<Vec<_>>().join("/");
    bac.fichier(&format!("r/{profond}/bout.bin"), &[1u8; 5000]);
    bac.fichier("r/漢字 😀/é.bin", &[1u8; 7000]);
    bac.fichier("r/claude/ignore.bin", &[9u8; 900_000]);

    let racine = bac.chemin("r");
    let exacte = mesurer(&racine);
    let rapide = mesurer_rapide(&racine);
    assert_eq!(rapide.taille, exacte.taille, "taille");
    assert_eq!(rapide.fichiers, exacte.fichiers, "fichiers");
    assert_eq!(rapide.dossiers, exacte.dossiers, "dossiers");
    assert_eq!(rapide.liens, exacte.liens, "liens");
    assert_eq!(rapide.en_ligne, exacte.en_ligne, "en ligne");
    assert_eq!(rapide.erreurs, 0);
    assert_eq!(rapide.liberable, None, "la mesure rapide ne prétend pas savoir ce qui serait libéré");
    assert!(exacte.liberable.is_some());

    let exclure = vec!["claude".to_string()];
    assert_eq!(mesurer_rapide_sauf(&racine, &exclure).taille, mesurer_sauf(&racine, &exclure).taille);
    assert!(mesurer_rapide_sauf(&racine, &exclure).taille + 900_000 <= rapide.taille);
    let _ = commande("attrib", &["-O"], &en_ligne);
}
