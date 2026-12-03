//! Tout le disque (spec 005) : arbre juste, liens jamais suivis, annulation, volumes refusés.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod commun;

use std::fs;
use std::path::Path;
use std::process::Command;

use clean_core::disque::{self, Arbre, Genre, LIEN_PHYSIQUE, Progression};
use clean_core::mesure::{mesurer, mesurer_rapide};
use commun::*;

fn arbre(dossier: &Path) -> Arbre {
    disque::parcourir(dossier, &Progression::default()).unwrap()
}

/// Propriété : la taille de chaque dossier égale la somme de celles de ses enfants.
fn sommes_justes(a: &Arbre) {
    for i in 0..a.len() as u32 {
        let n = a.noeud(i).unwrap();
        if n.genre == Genre::Dossier {
            let somme: u64 = a.enfants(i).map(|e| a.noeud(e).unwrap().taille).sum();
            assert_eq!(n.taille, somme, "{}", a.chemin(i).display());
        }
        for e in a.enfants(i) {
            assert_eq!(a.noeud(e).unwrap().parent, i);
        }
    }
}

#[test]
fn arbre_juste_et_egal_a_la_mesure() {
    let bac = BacASable::nouveau("disque");
    bac.fichier("a/un.bin", &[1u8; 10_000]);
    bac.fichier("a/b/deux.bin", &[2u8; 200_000]);
    bac.fichier("a/b/c/trois.bin", &[3u8; 5]);
    bac.fichier("vide.txt", b"");
    bac.dossier("dossier-vide");
    bac.fichier("été/日本語 ünïcode.txt", &[4u8; 4096]);
    let a = arbre(&bac.racine);
    sommes_justes(&a);
    assert_eq!(a.taille(), mesurer(&bac.racine).taille);
    assert_eq!(a.fichiers, 5);
    assert!(a.complet);
    let b = a.trouver(&bac.racine.join("a").join("b")).unwrap();
    assert_eq!(a.nom(b), "b");
    assert_eq!(a.chemin(b), bac.racine.join("a").join("b"));
    let tries = a.enfants_tries(a.trouver(&bac.racine.join("a")).unwrap());
    assert_eq!(a.nom(tries[0]), "b", "le plus gros d'abord");
    assert!(a.trouver(&bac.racine.join("été").join("日本語 ünïcode.txt")).is_some());
    assert!(a.noeud(a.trouver(&bac.racine.join("dossier-vide")).unwrap()).unwrap().nombre == 0);
}

#[test]
fn jonctions_montrees_jamais_suivies() {
    let bac = BacASable::nouveau("disque-jonction");
    bac.fichier("projet/gros.bin", &[1u8; 300_000]);
    bac.dossier("autre");
    // Boucle : une jonction vers le parent, et une vers un frère.
    jonction(&bac.chemin("projet/boucle"), &bac.racine);
    jonction(&bac.chemin("autre/vers-projet"), &bac.chemin("projet"));
    let a = arbre(&bac.racine);
    sommes_justes(&a);
    assert_eq!(a.taille(), mesurer_rapide(&bac.racine).taille, "rien compté deux fois");
    assert_eq!(a.liens, 2);
    let boucle = a.trouver(&bac.chemin("projet/boucle")).unwrap();
    assert_eq!(a.noeud(boucle).unwrap().genre, Genre::Lien);
    assert_eq!(a.noeud(boucle).unwrap().taille, 0);
    assert_eq!(a.noeud(boucle).unwrap().nombre, 0);
}

#[test]
fn liens_physiques_comptes_une_fois() {
    let bac = BacASable::nouveau("disque-liens");
    let original = bac.fichier("a/original.bin", &[7u8; 100_000]);
    bac.dossier("b");
    fs::hard_link(&original, bac.chemin("b/copie.bin")).unwrap();
    let a = arbre(&bac.racine);
    sommes_justes(&a);
    assert_eq!(a.taille(), mesurer(&bac.racine).taille);
    let un = a.noeud(a.trouver(&bac.chemin("a/original.bin")).unwrap()).unwrap();
    let deux = a.noeud(a.trouver(&bac.chemin("b/copie.bin")).unwrap()).unwrap();
    assert_eq!(un.taille + deux.taille, mesurer(&original).taille);
    assert_eq!((un.drapeaux | deux.drapeaux) & LIEN_PHYSIQUE, LIEN_PHYSIQUE);
}

#[test]
fn fichier_en_ligne_seulement_compte_zero() {
    let bac = BacASable::nouveau("disque-en-ligne");
    let fichier = bac.fichier("nuage.bin", &[1u8; 300_000]);
    let ok = Command::new("attrib").arg("+O").arg(chemins_sans_prefixe(&fichier)).status().is_ok_and(|s| s.success());
    if !ok {
        eprintln!("attrib +O indisponible : test sauté");
        return;
    }
    let a = arbre(&bac.racine);
    assert_eq!(a.en_ligne, 1);
    assert_eq!(a.taille(), 0);
    let _ = Command::new("attrib").arg("-O").arg(chemins_sans_prefixe(&fichier)).status();
}

#[test]
fn annule_avant_de_commencer_rend_un_arbre_partiel() {
    let bac = BacASable::nouveau("disque-annule");
    bac.fichier("a/b/c.bin", &[1u8; 1000]);
    let progression = Progression::default();
    progression.annuler();
    let a = disque::parcourir(&bac.racine, &progression).unwrap();
    assert!(!a.complet);
    assert_eq!(a.len(), 1);
    assert_eq!(a.noeud(0).unwrap().drapeaux & disque::INACHEVE, disque::INACHEVE);
}

#[test]
fn progression_compte_ce_qui_est_vu() {
    let bac = BacASable::nouveau("disque-progression");
    for i in 0..50 {
        bac.fichier(&format!("d{}/f{i}.bin", i % 5), &[1u8; 5000]);
    }
    let progression = Progression::default();
    let a = disque::parcourir(&bac.racine, &progression).unwrap();
    let vu = progression.instantane();
    assert_eq!(vu.fichiers, 50);
    assert_eq!(vu.dossiers, 6);
    assert_eq!(vu.taille, a.taille());
}

#[test]
fn volumes_refuses() {
    assert!(disque::verifier_volume("pas un volume").is_err());
    assert!(disque::verifier_volume("C:\\Windows").is_err());
    assert!(disque::verifier_volume("1:").is_err());
    // Le disque système est un disque fixe NTFS.
    let systeme = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    assert_eq!(disque::verifier_volume(&systeme).unwrap(), format!("{}\\", systeme.to_uppercase()));
    assert!(disque::verifier_volume(&format!("{}\\", systeme.to_lowercase())).is_ok());
}

/// Un lecteur `subst` (dossier présenté comme un disque) est refusé. Crée puis retire un lecteur
/// virtuel : lancé par l'intégration continue (`--include-ignored`).
#[test]
#[ignore = "crée un lecteur subst : intégration continue seulement"]
fn lecteur_subst_refuse() {
    let bac = BacASable::nouveau("disque-subst");
    let lettre = ('M'..='Y').rev().find(|l| !Path::new(&format!("{l}:\\")).exists()).expect("une lettre libre");
    let lecteur = format!("{lettre}:");
    let cree = Command::new("subst").arg(&lecteur).arg(chemins_sans_prefixe(&bac.racine)).status().unwrap();
    assert!(cree.success());
    let refus = disque::verifier_volume(&lecteur);
    let _ = Command::new("subst").arg(&lecteur).arg("/D").status();
    let message = refus.expect_err("subst doit être refusé").to_string();
    assert!(message.contains("subst"), "{message}");
}

mod proprietes {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(40))]

        /// Arborescences tirées au hasard : chaque dossier vaut la somme de ses enfants,
        /// et le total égale la mesure exacte de la 001.
        #[test]
        fn arbre_au_hasard_somme_juste(
            fichiers in prop::collection::vec((0usize..4, 0usize..3, 0usize..20_000), 1..40)
        ) {
            let bac = BacASable::nouveau("disque-prop");
            for (i, (a, b, taille)) in fichiers.iter().enumerate() {
                let chemin = match (a, b) {
                    (0, _) => format!("f{i}.bin"),
                    (a, 0) => format!("d{a}/f{i}.bin"),
                    (a, b) => format!("d{a}/s{b}/f{i}.bin"),
                };
                bac.fichier(&chemin, &vec![7u8; *taille]);
            }
            let a = arbre(&bac.racine);
            sommes_justes(&a);
            prop_assert_eq!(a.taille(), mesurer(&bac.racine).taille);
            prop_assert_eq!(a.fichiers as usize, fichiers.len());
        }
    }
}

#[test]
fn dossier_exclu_montre_jamais_lu() {
    let bac = BacASable::nouveau("disque-exclu");
    bac.fichier("garde/a.bin", &[1u8; 10_000]);
    bac.fichier("exclu/secret.bin", &[2u8; 50_000]);
    bac.fichier("exclu/sous/b.bin", &[3u8; 5_000]);
    let exclus = vec![bac.racine.join("exclu")];
    let a = disque::parcourir_sans(&bac.racine, &Progression::default(), &exclus).unwrap();
    sommes_justes(&a);
    let exclu = a.trouver(&bac.racine.join("exclu")).unwrap();
    assert!(a.noeud(exclu).unwrap().drapeaux & disque::EXCLU != 0);
    assert_eq!(a.enfants(exclu).count(), 0);
    assert_eq!(a.fichiers, 1);
    // Le même retrait après coup (scan rapide) donne le même arbre.
    let mut b = arbre(&bac.racine);
    b.exclure(&exclus);
    let exclu_b = b.trouver(&bac.racine.join("exclu")).unwrap();
    assert_eq!(b.enfants(exclu_b).count(), 0);
    assert!(b.noeud(exclu_b).unwrap().drapeaux & disque::EXCLU != 0);
    assert_eq!((b.taille(), b.fichiers), (a.taille(), a.fichiers));
    sommes_justes(&b);
}
