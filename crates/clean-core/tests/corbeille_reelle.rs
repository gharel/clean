//! La vraie corbeille de Windows, bridée au bac à sable. Chaque test remet tout en place
//! (restauration depuis la corbeille) et vérifie que rien n'a changé.
//!
//! Lancement : `cargo test -p clean-core --test corbeille_reelle -- --include-ignored`.
//! Le test de capacité modifie un réglage de la corbeille : il ne tourne qu'avec
//! `CLEAN_ESSAI_REGLER_CORBEILLE=1` (intégration continue, machine jetable).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod commun;

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::process::Command;
use std::sync::Arc;

use clean_core::apercu;
use clean_core::chemins;
use clean_core::corbeille::{self, Corbeille, CorbeilleWindows, Issue};
use commun::*;

const IGNORE: &str = "vraie corbeille de Windows : --include-ignored";

fn dans_la_corbeille(chemin: &std::path::Path) -> bool {
    chemins::normaliser(chemin).contains(r"\$recycle.bin\")
}

#[test]
fn etat_de_la_corbeille_lisible() {
    let volume = corbeille::volume_de(&std::env::temp_dir()).unwrap();
    let etat = CorbeilleWindows.etat(&volume).unwrap();
    assert!(etat.max > 0, "{etat:?}");
}

#[test]
#[ignore = "vraie corbeille de Windows : --include-ignored"]
fn cycle_complet_corbeille_puis_restauration() {
    let _ = IGNORE;
    let bac = BacASable::nouveau("vraie-corbeille");
    let precieux = bac.dossier("precieux");
    bac.fichier("precieux/photo.jpg", b"souvenir");
    let cible = bac.dossier("cache");
    bac.fichier("cache/a.bin", &[1u8; 20_000]);
    bac.fichier("cache/sous/b.bin", &[2u8; 30_000]);
    jonction(&cible.join("sous").join("jonction-cachee"), &precieux);
    jonction(&cible.join("jonction"), &precieux);
    lien_symbolique(&cible.join("lien-symbolique"), &precieux);
    let lecture_seule = bac.fichier("cache/lecture-seule.bin", b"ro");
    let mut permissions = fs::metadata(&lecture_seule).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&lecture_seule, permissions).unwrap();
    bac.fichier("cache/accents éè 漢字 😀/x.txt", "unicode".as_bytes());
    fs::write(cible.join("nom."), b"point").unwrap();

    let avant_cible = empreinte(&cible);
    let avant_precieux = empreinte(&precieux);
    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    assert_eq!(apercu.elements.len(), 4, "{:?}", apercu.elements);

    let vraie = CorbeilleSurveillee { bac: bac.racine.clone() };
    let rapport = corbeille::executer(&apercu, &interdits, &vraie).unwrap();
    assert!(rapport.definitifs.is_empty(), "SUPPRESSION DÉFINITIVE : {:?}", rapport.definitifs);
    assert_eq!(rapport.deplaces.len(), 4, "sautés : {:?}", rapport.sautes);
    for deplace in &rapport.deplaces {
        assert!(!deplace.chemin.exists(), "{} est encore là", deplace.chemin.display());
        assert!(dans_la_corbeille(&deplace.corbeille), "pas dans la corbeille : {}", deplace.corbeille.display());
        assert!(deplace.corbeille.exists(), "{} introuvable dans la corbeille", deplace.corbeille.display());
    }
    assert_eq!(empreinte(&precieux), avant_precieux, "le dossier précieux a changé");
    assert!(cible.join("jonction").exists() && cible.join("nom.").exists(), "liens et noms incompatibles restent");

    for deplace in &rapport.deplaces {
        restaurer(&deplace.corbeille, &deplace.chemin);
    }
    assert_eq!(empreinte(&cible), avant_cible, "la restauration doit tout remettre à l’identique");
}

#[test]
#[ignore = "vraie corbeille de Windows : --include-ignored"]
fn fichier_verrouille_avec_la_vraie_corbeille() {
    let bac = BacASable::nouveau("vraie-corbeille-verrou");
    let cible = bac.dossier("cache");
    let verrouille = bac.fichier("cache/sous/en-cours.bin", &[5u8; 40_000]);
    bac.fichier("cache/sous/libre.bin", b"libre");
    bac.fichier("cache/autre.bin", b"autre");
    let avant = empreinte(&cible);
    let verrou = OpenOptions::new().read(true).share_mode(0x1).open(&verrouille).unwrap();

    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    let vraie = CorbeilleSurveillee { bac: bac.racine.clone() };
    let rapport = corbeille::executer(&apercu, &interdits, &vraie).unwrap();
    assert!(rapport.definitifs.is_empty(), "SUPPRESSION DÉFINITIVE : {:?}", rapport.definitifs);
    assert!(verrouille.exists());
    assert!(rapport.sautes.iter().any(|s| s.chemin.ends_with("en-cours.bin")), "{:?}", rapport.sautes);
    assert!(!cible.join("autre.bin").exists());
    drop(verrou);

    for deplace in &rapport.deplaces {
        restaurer(&deplace.corbeille, &deplace.chemin);
    }
    assert_eq!(empreinte(&cible), avant);
}

/// Un fichier verrouillé en tête du lot ne retient pas les suivants (spec 040).
#[test]
#[ignore = "vraie corbeille de Windows : --include-ignored"]
fn verrou_en_tete_du_lot_avec_la_vraie_corbeille() {
    let bac = BacASable::nouveau("vraie-corbeille-tete");
    let cible = bac.dossier("cache");
    let verrouille = bac.fichier("cache/a-en-cours.bin", &[5u8; 4_000]);
    for nom in ["b.bin", "c.bin", "d.bin"] {
        bac.fichier(&format!("cache/{nom}"), b"libre");
    }
    let avant = empreinte(&cible);
    let verrou = OpenOptions::new().read(true).share_mode(0x1).open(&verrouille).unwrap();

    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    let vraie = CorbeilleSurveillee { bac: bac.racine.clone() };
    let rapport = corbeille::executer(&apercu, &interdits, &vraie).unwrap();
    assert!(rapport.definitifs.is_empty(), "SUPPRESSION DÉFINITIVE : {:?}", rapport.definitifs);
    assert!(verrouille.exists());
    for nom in ["b.bin", "c.bin", "d.bin"] {
        assert!(!cible.join(nom).exists(), "{nom} doit partir : {:?}", rapport.sautes);
    }
    assert!(rapport.sautes.iter().all(|s| !s.raison.contains("interrompue")), "{:?}", rapport.sautes);
    drop(verrou);

    for deplace in &rapport.deplaces {
        restaurer(&deplace.corbeille, &deplace.chemin);
    }
    assert_eq!(empreinte(&cible), avant);
}

/// La garde rappelée par Windows (PreDeleteItem) refuse : rien ne part.
#[test]
#[ignore = "vraie corbeille de Windows : --include-ignored"]
fn garde_refusee_dans_la_vraie_corbeille() {
    let bac = BacASable::nouveau("vraie-corbeille-garde");
    let fichier = bac.fichier("cache/a.bin", b"a");
    let vraie = CorbeilleSurveillee { bac: bac.racine.clone() };
    let resultats = vraie.recycler(std::slice::from_ref(&fichier), Arc::new(|_| false)).unwrap();
    assert_eq!(resultats[0].issue, Issue::Refuse, "{resultats:?}");
    assert!(fichier.exists());
}

struct ReglageCorbeille {
    cle: String,
    ancien: Option<u32>,
}

impl Drop for ReglageCorbeille {
    fn drop(&mut self) {
        let mut commande = Command::new("reg");
        match self.ancien {
            Some(valeur) => commande.args([
                "add",
                &self.cle,
                "/v",
                "MaxCapacity",
                "/t",
                "REG_DWORD",
                "/d",
                &valeur.to_string(),
                "/f",
            ]),
            None => commande.args(["delete", &self.cle, "/v", "MaxCapacity", "/f"]),
        };
        let _ = commande.status();
    }
}

/// Un élément plus gros que la corbeille : Windows voudrait le supprimer définitivement.
/// Clean lit la vraie taille de la corbeille et refuse **avant** d'appeler Windows.
///
/// (Confié directement à Windows, cet élément déclenche la fenêtre « Supprimer définitivement ? »
/// demandée par `FOF_WANTNUKEWARNING` : Windows demande au lieu de détruire, mais sur une machine
/// sans écran le test attendrait un clic pour toujours. Constaté le 3 décembre 2026.)
#[test]
#[ignore = "modifie la taille de la corbeille : CLEAN_ESSAI_REGLER_CORBEILLE=1 et --include-ignored"]
fn trop_gros_pour_la_corbeille_refuse_avant_windows() {
    if std::env::var("CLEAN_ESSAI_REGLER_CORBEILLE").as_deref() != Ok("1") {
        eprintln!("CLEAN_ESSAI_REGLER_CORBEILLE absent : test sauté");
        return;
    }
    let bac = BacASable::nouveau("vraie-corbeille-capacite");
    let fichier = bac.fichier("cache/gros.bin", &vec![3u8; 8 * 1024 * 1024]);
    let volume = corbeille::volume_de(&bac.racine).unwrap();
    let sortie = Command::new("mountvol").arg(&volume).arg("/L").output().unwrap();
    let texte = String::from_utf8_lossy(&sortie.stdout);
    let guid = &texte[texte.find('{').unwrap()..=texte.find('}').unwrap()];
    let cle = format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{guid}");
    let ancien = Command::new("reg").args(["query", &cle, "/v", "MaxCapacity"]).output().ok().and_then(|s| {
        let texte = String::from_utf8_lossy(&s.stdout).to_string();
        texte.split_whitespace().last().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok())
    });
    let _remettre = ReglageCorbeille { cle: cle.clone(), ancien };
    assert!(
        Command::new("reg")
            .args(["add", &cle, "/v", "MaxCapacity", "/t", "REG_DWORD", "/d", "1", "/f"])
            .status()
            .unwrap()
            .success()
    );

    let vraie = CorbeilleSurveillee { bac: bac.racine.clone() };
    let etat = vraie.etat(&volume).unwrap();
    assert_eq!(etat.max, 1024 * 1024, "la taille réglée de la corbeille doit être lue : {etat:?}");

    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&bac.chemin("cache")), &[], &interdits).unwrap();
    let erreur = corbeille::executer(&apercu, &interdits, &vraie).unwrap_err();
    assert!(matches!(erreur, corbeille::ErreurNettoyage::CorbeilleTropPetite { .. }), "{erreur}");
    assert_eq!(fs::read(&fichier).unwrap().len(), 8 * 1024 * 1024, "le fichier doit être intact");
}

/// Vider la corbeille la vide vraiment, sans fenêtre de Windows. Vide **toute** la corbeille du
/// volume : seulement sur la machine jetable de l'intégration continue.
#[test]
#[ignore = "vide toute la corbeille : CLEAN_ESSAI_VIDER_CORBEILLE=1 et --include-ignored"]
fn vider_la_corbeille_la_vide() {
    if std::env::var("CLEAN_ESSAI_VIDER_CORBEILLE").as_deref() != Ok("1") {
        eprintln!("CLEAN_ESSAI_VIDER_CORBEILLE absent : test sauté");
        return;
    }
    let bac = BacASable::nouveau("vraie-corbeille-vidage");
    let fichier = bac.fichier("cache/a-vider.bin", &[5u8; 200_000]);
    let fichier = chemins::canonique_ou_absolu(&fichier);
    let volume = corbeille::volume_de(&bac.racine).unwrap();
    let resultats = CorbeilleWindows.recycler(std::slice::from_ref(&fichier), Arc::new(|_| true)).unwrap();
    let Issue::Corbeille(dans) = &resultats[0].issue else { panic!("{:?}", resultats[0].issue) };
    assert!(dans.exists());
    assert!(CorbeilleWindows.etat(&volume).unwrap().occupee > 0);
    CorbeilleWindows.vider(&volume).unwrap();
    assert!(!dans.exists(), "toujours dans la corbeille");
    assert_eq!(CorbeilleWindows.etat(&volume).unwrap().occupee, 0);
    CorbeilleWindows.vider(&volume).unwrap();
}

/// Agrandir la corbeille (spec 007) : la valeur est écrite dans `HKCU` par le cœur, relue, puis
/// remise comme avant. Modifie le registre : seulement sur la machine jetable.
#[test]
#[ignore = "modifie la taille de la corbeille : CLEAN_ESSAI_REGLER_CORBEILLE=1 et --include-ignored"]
fn regler_la_taille_de_la_corbeille() {
    if std::env::var("CLEAN_ESSAI_REGLER_CORBEILLE").as_deref() != Ok("1") {
        eprintln!("CLEAN_ESSAI_REGLER_CORBEILLE absent : test sauté");
        return;
    }
    let volume = "C:\\";
    let sortie = Command::new("mountvol").arg(volume).arg("/L").output().unwrap();
    let texte = String::from_utf8_lossy(&sortie.stdout);
    let guid = &texte[texte.find('{').unwrap()..=texte.find('}').unwrap()];
    let cle = format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{guid}");
    let ancien = Command::new("reg").args(["query", &cle, "/v", "MaxCapacity"]).output().ok().and_then(|s| {
        let texte = String::from_utf8_lossy(&s.stdout).to_string();
        texte.split_whitespace().last().and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok())
    });
    let _remettre = ReglageCorbeille { cle, ancien };
    let vraie = corbeille::CorbeilleWindows;
    let (_, total) = corbeille::espace_volume(volume).unwrap();
    let occupee = vraie.etat(volume).unwrap().occupee;
    // Le disque des machines d'essai est parfois trop petit pour 48 Go (30 % du disque) : le
    // refus est alors vérifié, et l'écriture se fait avec 1 Go, au-delà de ce que contient la corbeille.
    let octets = match corbeille::TAILLES_PROPOSEES
        .into_iter()
        .find_map(|g| corbeille::verifier_taille_max(g, total, occupee).ok())
    {
        Some(octets) => octets,
        None => {
            let refus = corbeille::verifier_taille_max(48, total, occupee).unwrap_err();
            assert!(refus.contains("30 %") || refus.contains("contient déjà"), "{refus}");
            occupee.div_ceil(1 << 20).max(1024) << 20
        }
    };
    vraie.regler_max(volume, octets).unwrap();
    let etat = vraie.etat(volume).unwrap();
    assert_eq!(etat.max, octets);
    assert!(!etat.max_par_defaut);
}
