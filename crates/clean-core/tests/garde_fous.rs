//! Garde-fous de la spec 001 : ce qui ne doit jamais arriver.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod commun;

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use clean_core::apercu::{self, autoriser};
use clean_core::catalogue::Methode;
use clean_core::chemins::{Refus, verifier_cible};
use clean_core::corbeille::{
    self, Corbeille, DRAPEAUX_CORBEILLE, ErreurNettoyage, EtatCorbeille, Garde, ResultatRecyclage,
};
use commun::*;

/// Un dossier « précieux » hors de la cible, et une cible qui y mène par tous les liens possibles.
fn cible_piegee(bac: &BacASable) -> (PathBuf, PathBuf) {
    let precieux = bac.dossier("precieux");
    bac.fichier("precieux/photo.jpg", b"souvenir irremplacable");
    bac.fichier("precieux/sous/notes.txt", b"notes");
    let cible = bac.dossier("cache");
    bac.fichier("cache/a.bin", &[1u8; 5000]);
    bac.fichier("cache/sous/b.bin", &[2u8; 3000]);
    jonction(&cible.join("jonction"), &precieux);
    jonction(&cible.join("sous").join("jonction-cachee"), &precieux);
    lien_symbolique(&cible.join("lien-symbolique"), &precieux);
    (cible, precieux)
}

#[test]
fn jonctions_et_liens_symboliques_jamais_traverses() {
    let bac = BacASable::nouveau("liens");
    let (cible, precieux) = cible_piegee(&bac);
    let avant = empreinte(&precieux);
    let interdits = interdits();

    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    let noms: Vec<String> =
        apercu.elements.iter().map(|e| e.chemin.file_name().unwrap().to_string_lossy().into()).collect();
    assert!(noms.contains(&"a.bin".into()) && noms.contains(&"sous".into()), "{noms:?}");
    assert!(!noms.iter().any(|n| n.contains("jonction") || n.contains("lien")), "un lien est dans l’aperçu : {noms:?}");
    assert!(apercu.laisses.iter().any(|l| l.chemin.ends_with("jonction")));
    // La taille ne compte pas ce qu'il y a derrière les liens.
    assert!(apercu.taille < 20_000, "taille {} : un lien a été suivi", apercu.taille);

    let corbeille = CorbeilleFactice::nouvelle(&bac);
    let rapport = corbeille::executer(&apercu, &interdits, &corbeille).unwrap();
    assert_eq!(rapport.deplaces.len(), 2);
    assert!(rapport.definitifs.is_empty());
    assert_eq!(empreinte(&precieux), avant, "le dossier précieux a changé");
    assert!(cible.join("jonction").exists(), "la jonction elle-même doit rester en place");
}

#[test]
fn lien_physique_hors_cible_preserve() {
    let bac = BacASable::nouveau("lien-physique");
    let precieux = bac.fichier("precieux/modele.bin", &[7u8; 50_000]);
    let cible = bac.dossier("cache");
    fs::hard_link(&precieux, cible.join("modele.bin")).unwrap();
    bac.fichier("cache/seul.bin", &[3u8; 8192]);

    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    let lie = apercu.elements.iter().find(|e| e.chemin.ends_with("modele.bin")).unwrap();
    assert_eq!(lie.mesure.liberable, Some(0), "un fichier dont un autre lien reste ailleurs ne libère rien");
    assert!(lie.mesure.taille >= 50_000);

    let corbeille = CorbeilleFactice::nouvelle(&bac);
    corbeille::executer(&apercu, &interdits, &corbeille).unwrap();
    assert_eq!(fs::read(&precieux).unwrap(), vec![7u8; 50_000]);
}

fn variantes_systeme() -> Vec<String> {
    let profil = std::env::var("USERPROFILE").unwrap();
    let systeme = std::env::var("SystemRoot").unwrap();
    let local = std::env::var("LOCALAPPDATA").unwrap();
    let mut variantes = vec![
        r"C:\".to_string(),
        "C:".into(),
        "c:/".into(),
        r"\\?\C:\".into(),
        systeme.clone(),
        systeme.to_lowercase(),
        systeme.to_uppercase(),
        format!(r"{systeme}\"),
        systeme.replace('\\', "/"),
        format!(r"{systeme}\."),
        format!(r"{systeme}\System32\.."),
        format!(r"{profil}\..\..\Windows"),
        format!(r"\\?\{systeme}"),
        format!(r"{systeme}\System32"),
        format!(r"{systeme}\System32\drivers\etc\hosts"),
        r"C:\Program Files".into(),
        r"C:\Program Files (x86)".into(),
        r"C:\Program Files\Common Files".into(),
        r"C:\ProgramData".into(),
        r"C:\ProgramData\Microsoft".into(),
        r"C:\Users".into(),
        r"C:\$Recycle.Bin".into(),
        profil.clone(),
        format!(r"{profil}\"),
        format!(r"{profil}\Documents"),
        format!(r"{profil}\Desktop"),
        format!(r"{profil}\Pictures"),
        format!(r"{profil}\Downloads"),
        format!(r"{profil}\AppData"),
        format!(r"{profil}\AppData\Roaming"),
        local.clone(),
        std::env::temp_dir().display().to_string(),
    ];
    if Path::new(&format!(r"{local}\Google\DriveFS")).exists() {
        variantes.push(format!(r"{local}\Google\DriveFS"));
    }
    // Nom court 8.3, s'il existe sur ce volume.
    let sortie = Command::new("cmd").args(["/C", "for %I in (\"C:\\Program Files\") do @echo %~sI"]).output().unwrap();
    let court = String::from_utf8_lossy(&sortie.stdout).trim().to_string();
    if court.contains('~') {
        variantes.push(court);
    }
    variantes
}

#[test]
fn dossiers_systeme_refuses_sous_toutes_les_formes() {
    let interdits = interdits();
    for variante in variantes_systeme() {
        let resultat = verifier_cible(Path::new(&variante), &interdits);
        assert!(resultat.is_err(), "« {variante} » a été accepté : {resultat:?}");
    }
}

#[test]
fn jonction_vers_un_dossier_systeme_refusee() {
    let bac = BacASable::nouveau("jonction-systeme");
    let systeme = PathBuf::from(std::env::var("SystemRoot").unwrap());
    let lien = bac.chemin("vers-windows");
    jonction(&lien, &systeme);
    let interdits = interdits();
    assert_eq!(verifier_cible(&lien, &interdits), Err(Refus::Lien));
    let a_travers = verifier_cible(&lien.join("System32"), &interdits);
    assert!(matches!(a_travers, Err(Refus::Interdit(_))), "{a_travers:?}");
    // Même placée dans un emplacement à vider, elle n'est pas prise.
    let cible = bac.dossier("cache");
    jonction(&cible.join("vers-windows"), &systeme);
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    assert!(apercu.elements.is_empty());
}

#[test]
fn lecteur_subst_vers_un_dossier_protege_refuse() {
    let libre = (b'M'..=b'Y').map(|l| format!("{}:", l as char)).find(|l| !Path::new(&format!(r"{l}\")).exists());
    let Some(lettre) = libre else {
        eprintln!("aucune lettre libre : test subst sauté");
        return;
    };
    let profil = std::env::var("USERPROFILE").unwrap();
    let ok = Command::new("subst").arg(&lettre).arg(&profil).status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        eprintln!("subst indisponible : test sauté");
        return;
    }
    struct Retirer(String);
    impl Drop for Retirer {
        fn drop(&mut self) {
            let _ = Command::new("subst").arg(&self.0).arg("/D").status();
        }
    }
    let _retirer = Retirer(lettre.clone());
    let interdits = interdits();
    for chemin in [format!(r"{lettre}\"), format!(r"{lettre}\Documents"), format!(r"{lettre}\AppData")] {
        let resultat = verifier_cible(Path::new(&chemin), &interdits);
        assert!(resultat.is_err(), "« {chemin} » accepté à travers subst : {resultat:?}");
    }
}

#[test]
fn element_hors_emplacement_refuse() {
    let bac = BacASable::nouveau("hors");
    let cible = bac.dossier("cache");
    let ailleurs = bac.fichier("ailleurs/x.bin", b"x");
    let interdits = interdits();
    assert_eq!(autoriser(&ailleurs, &cible, Methode::Contenu, &interdits), Err(Refus::HorsEmplacement));
    assert_eq!(
        autoriser(&cible, &cible, Methode::Contenu, &interdits),
        Err(Refus::HorsEmplacement),
        "le dossier lui-même ne part pas"
    );
    let echappe = cible.join("..").join("ailleurs").join("x.bin");
    assert_eq!(autoriser(&echappe, &cible, Methode::Contenu, &interdits), Err(Refus::HorsEmplacement));
}

#[test]
fn remplace_par_une_jonction_entre_apercu_et_action() {
    let bac = BacASable::nouveau("echange-jonction");
    let precieux = bac.dossier("precieux");
    bac.fichier("precieux/a-garder.txt", b"garder");
    let cible = bac.dossier("cache");
    bac.fichier("cache/sous/vieux.bin", b"vieux");
    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();

    // Entre l'aperçu et l'action, « sous » devient une jonction vers le dossier précieux.
    fs::rename(cible.join("sous"), bac.chemin("sous-deplace")).unwrap();
    jonction(&cible.join("sous"), &precieux);

    let avant = empreinte(&precieux);
    let corbeille = CorbeilleFactice::nouvelle(&bac);
    let rapport = corbeille::executer(&apercu, &interdits, &corbeille).unwrap();
    assert!(rapport.deplaces.is_empty());
    assert_eq!(rapport.sautes.len(), 1);
    assert_eq!(corbeille.nombre_appels(), 0, "rien ne doit être confié à la corbeille");
    assert_eq!(empreinte(&precieux), avant);
}

#[test]
fn remplace_par_un_autre_dossier_entre_apercu_et_action() {
    let bac = BacASable::nouveau("echange-dossier");
    let cible = bac.dossier("cache");
    bac.fichier("cache/sous/vieux.bin", b"vieux");
    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();

    fs::rename(cible.join("sous"), bac.chemin("sous-deplace")).unwrap();
    bac.fichier("cache/sous/nouveau-et-important.txt", b"important");

    let corbeille = CorbeilleFactice::nouvelle(&bac);
    let rapport = corbeille::executer(&apercu, &interdits, &corbeille).unwrap();
    assert!(rapport.deplaces.is_empty());
    assert!(rapport.sautes[0].raison.contains("remplacé"), "{:?}", rapport.sautes);
    assert!(cible.join("sous").join("nouveau-et-important.txt").exists());
}

/// Spec 025 : un élément supprimé par son programme entre l'aperçu et le clic n'est ni déplacé
/// ni compté comme refusé : il est noté parmi les disparus.
#[test]
fn disparu_entre_apercu_et_action_ni_deplace_ni_refuse() {
    let bac = BacASable::nouveau("disparu");
    let cible = bac.dossier("cache");
    bac.fichier("cache/temporaire.tmp", &[3u8; 2000]);
    bac.fichier("cache/garde.bin", &[4u8; 1000]);
    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    fs::remove_file(cible.join("temporaire.tmp")).unwrap();

    let corbeille = CorbeilleFactice::nouvelle(&bac);
    let rapport = corbeille::executer(&apercu, &interdits, &corbeille).unwrap();
    assert_eq!(rapport.deplaces.len(), 1);
    assert!(rapport.sautes.is_empty(), "{:?}", rapport.sautes);
    assert_eq!(rapport.total_saute, 0);
    assert_eq!(rapport.disparus.len(), 1);
    assert!(rapport.disparus[0].ends_with("temporaire.tmp"));
}

/// La garde est rappelée par la corbeille au tout dernier moment : un échange qui survient
/// après la revérification est encore arrêté.
#[test]
fn garde_rappelee_au_dernier_moment() {
    struct Traitresse<'a> {
        interne: &'a CorbeilleFactice,
        precieux: PathBuf,
    }
    impl Corbeille for Traitresse<'_> {
        fn etat(&self, volume: &str) -> std::io::Result<EtatCorbeille> {
            self.interne.etat(volume)
        }
        fn recycler(&self, chemins: &[PathBuf], garde: Garde) -> std::io::Result<Vec<ResultatRecyclage>> {
            for chemin in chemins {
                let cache = chemin.with_extension("cache");
                fs::rename(chemin, &cache).unwrap();
                jonction(chemin, &self.precieux);
            }
            self.interne.recycler(chemins, garde)
        }
    }
    let bac = BacASable::nouveau("dernier-moment");
    let precieux = bac.dossier("precieux");
    bac.fichier("precieux/a-garder.txt", b"garder");
    let cible = bac.dossier("cache");
    bac.fichier("cache/sous/vieux.bin", b"vieux");
    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    let avant = empreinte(&precieux);
    let interne = CorbeilleFactice::nouvelle(&bac);
    let rapport =
        corbeille::executer(&apercu, &interdits, &Traitresse { interne: &interne, precieux: precieux.clone() })
            .unwrap();
    assert!(rapport.deplaces.is_empty());
    assert!(rapport.sautes[0].raison.contains("dernier moment"), "{:?}", rapport.sautes);
    assert_eq!(empreinte(&precieux), avant);
}

#[test]
fn corbeille_trop_petite_rien_ne_bouge() {
    let bac = BacASable::nouveau("trop-petite");
    let cible = bac.dossier("cache");
    bac.fichier("cache/gros.bin", &[9u8; 200_000]);
    let avant = empreinte(&cible);
    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    let mut corbeille = CorbeilleFactice::nouvelle(&bac);
    corbeille.max = 100_000;
    let erreur = corbeille::executer(&apercu, &interdits, &corbeille).unwrap_err();
    assert!(matches!(erreur, ErreurNettoyage::CorbeilleTropPetite { .. }), "{erreur}");
    assert_eq!(corbeille.nombre_appels(), 0);
    assert_eq!(empreinte(&cible), avant);
}

#[test]
fn corbeille_desactivee_rien_ne_bouge() {
    let bac = BacASable::nouveau("desactivee");
    let cible = bac.dossier("cache");
    bac.fichier("cache/a.bin", b"a");
    let avant = empreinte(&cible);
    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    let mut corbeille = CorbeilleFactice::nouvelle(&bac);
    corbeille.desactivee = true;
    let erreur = corbeille::executer(&apercu, &interdits, &corbeille).unwrap_err();
    assert!(matches!(erreur, ErreurNettoyage::CorbeilleDesactivee(_)), "{erreur}");
    assert_eq!(corbeille.nombre_appels(), 0);
    assert_eq!(empreinte(&cible), avant);
}

#[test]
fn drapeaux_de_la_corbeille_sans_suppression_silencieuse() {
    const FOF_ALLOWUNDO: u32 = 0x40;
    const FOF_WANTNUKEWARNING: u32 = 0x4000;
    const FOFX_RECYCLEONDELETE: u32 = 0x8_0000;
    const FOFX_EARLYFAILURE: u32 = 0x10_0000;
    assert_ne!(DRAPEAUX_CORBEILLE & FOF_ALLOWUNDO, 0, "corbeille (annulable) obligatoire");
    assert_ne!(DRAPEAUX_CORBEILLE & FOF_WANTNUKEWARNING, 0, "avertissement avant suppression définitive obligatoire");
    assert_ne!(DRAPEAUX_CORBEILLE & FOFX_RECYCLEONDELETE, 0);
    assert_eq!(DRAPEAUX_CORBEILLE & FOFX_EARLYFAILURE, 0, "un fichier verrouillé ne doit pas tout arrêter");
}

#[test]
fn l_apercu_ne_modifie_rien() {
    let bac = BacASable::nouveau("apercu");
    let (cible, _) = cible_piegee(&bac);
    let avant = empreinte(&bac.racine);
    let interdits = interdits();
    let _ = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    let _ = apercu::preparer(&dossier_entier(&cible.join("sous")), &[], &interdits).unwrap();
    assert_eq!(empreinte(&bac.racine), avant);
}

#[test]
fn fichier_verrouille_saute_et_annonce() {
    let bac = BacASable::nouveau("verrou");
    let cible = bac.dossier("cache");
    let verrouille = bac.fichier("cache/sous/en-cours.bin", &[5u8; 40_000]);
    bac.fichier("cache/sous/libre.bin", b"libre");
    bac.fichier("cache/autre.bin", b"autre");
    // Ouvert sans partage de suppression : ni renommage ni corbeille possibles.
    let _verrou = OpenOptions::new().read(true).share_mode(0x1).open(&verrouille).unwrap();

    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    let corbeille = CorbeilleFactice::nouvelle(&bac);
    let rapport = corbeille::executer(&apercu, &interdits, &corbeille).unwrap();
    assert!(verrouille.exists(), "le fichier verrouillé doit rester");
    assert!(!cible.join("autre.bin").exists());
    assert!(!cible.join("sous").join("libre.bin").exists(), "le reste du dossier doit partir élément par élément");
    let saute = rapport
        .sautes
        .iter()
        .find(|s| s.chemin.ends_with("en-cours.bin"))
        .expect("le fichier verrouillé doit être annoncé");
    assert!(saute.raison.contains("utilisation") || saute.raison.contains("accès"), "{}", saute.raison);
    assert!(rapport.total_saute >= 40_000);
}

#[test]
fn un_refus_n_arrete_pas_le_reste_du_lot() {
    // Windows, sans fenêtre, abandonne le reste d'un lot au premier échec : Clean reprend ce
    // qui n'a pas été traité au lieu de l'annoncer comme non retiré.
    let bac = BacASable::nouveau("interrompu");
    let cible = bac.dossier("cache");
    let verrouille = bac.fichier("cache/a-en-cours.bin", &[5u8; 4_000]);
    for nom in ["b.bin", "c.bin", "d.bin"] {
        bac.fichier(&format!("cache/{nom}"), b"libre");
    }
    let autre_verrou = bac.fichier("cache/e-en-cours.bin", b"verrou");
    bac.fichier("cache/f.bin", b"libre");
    let _v1 = OpenOptions::new().read(true).share_mode(0x1).open(&verrouille).unwrap();
    let _v2 = OpenOptions::new().read(true).share_mode(0x1).open(&autre_verrou).unwrap();

    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    let mut corbeille = CorbeilleFactice::nouvelle(&bac);
    corbeille.interrompre = true;
    let rapport = corbeille::executer(&apercu, &interdits, &corbeille).unwrap();
    for nom in ["b.bin", "c.bin", "d.bin", "f.bin"] {
        assert!(!cible.join(nom).exists(), "{nom} doit partir malgré les fichiers verrouillés");
    }
    assert_eq!(rapport.deplaces.len(), 4);
    assert_eq!(rapport.sautes.len(), 2, "{:?}", rapport.sautes);
    assert!(rapport.sautes.iter().all(|s| !s.raison.contains("interrompue")), "{:?}", rapport.sautes);
}

#[test]
fn vidage_element_par_element_continue_apres_un_refus() {
    // Un dossier de corbeille factice : un élément ouvert ne retient pas les autres.
    let bac = BacASable::nouveau("vidage");
    let dossier = bac.dossier("$Recycle.Bin/S-1-5-21-essai");
    let ouvert = bac.fichier("$Recycle.Bin/S-1-5-21-essai/$RAAA111.bin", b"ouvert");
    bac.fichier("$Recycle.Bin/S-1-5-21-essai/$IAAA111.bin", b"info");
    bac.fichier("$Recycle.Bin/S-1-5-21-essai/$RBBB222.bin", b"libre");
    bac.fichier("$Recycle.Bin/S-1-5-21-essai/$IBBB222.bin", b"info");
    bac.fichier("$Recycle.Bin/S-1-5-21-essai/$RCCC333/sous/f.bin", b"dossier");
    bac.fichier("$Recycle.Bin/S-1-5-21-essai/$ICCC333", b"info");
    bac.fichier("$Recycle.Bin/S-1-5-21-essai/desktop.ini", b"ini");
    let precieux = bac.dossier("precieux");
    bac.fichier("precieux/photo.jpg", b"souvenir");
    jonction(&dossier.join("$RDDD444"), &precieux);
    let _verrou = OpenOptions::new().read(true).share_mode(0x1).open(&ouvert).unwrap();

    let restes = corbeille::vider_element_par_element(&dossier);
    assert_eq!(restes, vec![ouvert.clone()]);
    assert!(ouvert.exists() && dossier.join("$IAAA111.bin").exists(), "l’élément ouvert garde son $I");
    for nom in ["$RBBB222.bin", "$IBBB222.bin", "$RCCC333", "$ICCC333", "$RDDD444"] {
        assert!(!dossier.join(nom).exists(), "{nom} doit être supprimé");
    }
    assert!(dossier.join("desktop.ini").exists());
    assert!(precieux.join("photo.jpg").exists(), "la jonction n’est jamais traversée");
}

#[test]
fn un_fichier_apparu_apres_l_apercu_reste() {
    let bac = BacASable::nouveau("nouveau");
    let cible = bac.dossier("cache");
    bac.fichier("cache/ancien.bin", b"ancien");
    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    let nouveau = bac.fichier("cache/nouveau.bin", b"nouveau");
    let corbeille = CorbeilleFactice::nouvelle(&bac);
    corbeille::executer(&apercu, &interdits, &corbeille).unwrap();
    assert!(nouveau.exists());
    assert!(!cible.join("ancien.bin").exists());
}

#[test]
fn fichiers_particuliers_deplaces_intacts() {
    let bac = BacASable::nouveau("particuliers");
    let cible = bac.dossier("cache");
    let lecture_seule = bac.fichier("cache/lecture-seule.bin", b"ro");
    let mut permissions = fs::metadata(&lecture_seule).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&lecture_seule, permissions).unwrap();
    let cache = bac.fichier("cache/cache-systeme.bin", b"hs");
    Command::new("attrib").args(["+H", "+S"]).arg(chemins_sans_prefixe(&cache)).status().unwrap();
    bac.fichier("cache/accents éèà ç/漢字 😀.txt", "unicode".as_bytes());
    // Chemin de plus de 260 caractères.
    let profond: PathBuf =
        (0..12).fold(PathBuf::from("cache/profond"), |c, i| c.join(format!("niveau-{i:02}-{}", "x".repeat(20))));
    let long = bac.fichier(&profond.join("fichier-au-bout.txt").display().to_string(), b"bout");
    assert!(long.as_os_str().len() > 300);

    let avant = empreinte(&cible);
    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    assert_eq!(apercu.fichiers, 4, "{:?}", apercu.elements);
    let corbeille = CorbeilleFactice::nouvelle(&bac);
    let rapport = corbeille::executer(&apercu, &interdits, &corbeille).unwrap();
    assert_eq!(rapport.deplaces.len(), 4, "{:?}", rapport.sautes);
    assert!(rapport.sautes.is_empty(), "{:?}", rapport.sautes);
    // Tout est dans la corbeille, intact : on remet chaque élément et on compare.
    for deplace in &rapport.deplaces {
        fs::rename(&deplace.corbeille, &deplace.chemin).unwrap();
    }
    assert_eq!(empreinte(&cible), avant);
}

#[test]
fn nom_termine_par_un_point_laisse_en_place() {
    let bac = BacASable::nouveau("point");
    let cible = bac.dossier("cache");
    // Seul un chemin `\\?\` permet de créer ces noms.
    let piege = cible.join("nom.");
    fs::write(&piege, b"point").unwrap();
    fs::write(cible.join("nom"), b"sans point").unwrap();
    fs::write(cible.join("espace "), b"espace").unwrap();
    let interdits = interdits();
    let apercu = apercu::preparer(&contenu(&cible), &[], &interdits).unwrap();
    let elements: Vec<String> =
        apercu.elements.iter().map(|e| e.chemin.file_name().unwrap().to_string_lossy().into()).collect();
    assert_eq!(elements, vec!["nom".to_string()]);
    assert_eq!(apercu.laisses.len(), 2);
}

#[test]
fn methode_dossier_ne_prend_que_le_dossier() {
    let bac = BacASable::nouveau("dossier");
    let projet = bac.dossier("projet");
    bac.fichier("projet/Cargo.toml", b"[package]");
    bac.fichier("projet/src/main.rs", b"fn main() {}");
    let target = bac.dossier("projet/target");
    bac.fichier("projet/target/debug/app.exe", &[0u8; 10_000]);
    let interdits = interdits();
    let apercu = apercu::preparer(&dossier_entier(&target), &[], &interdits).unwrap();
    assert_eq!(apercu.elements.len(), 1);
    let corbeille = CorbeilleFactice::nouvelle(&bac);
    corbeille::executer(&apercu, &interdits, &corbeille).unwrap();
    assert!(!target.exists());
    assert!(projet.join("src").join("main.rs").exists());
    assert!(projet.join("Cargo.toml").exists());
}

#[test]
fn emplacement_qui_est_un_lien_refuse() {
    let bac = BacASable::nouveau("emplacement-lien");
    let precieux = bac.dossier("precieux");
    bac.fichier("precieux/a.txt", b"a");
    let lien = bac.chemin("cache");
    jonction(&lien, &precieux);
    let interdits = interdits();
    assert!(matches!(apercu::preparer(&contenu(&lien), &[], &interdits), Err(Refus::Lien)));
    assert!(matches!(apercu::preparer(&dossier_entier(&lien), &[], &interdits), Err(Refus::Lien)));
}

#[test]
fn emplacements_systeme_refuses() {
    let interdits = interdits();
    let profil = PathBuf::from(std::env::var("USERPROFILE").unwrap());
    for chemin in [
        profil.clone(),
        profil.join("AppData"),
        PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()),
        PathBuf::from(r"C:\"),
    ] {
        assert!(apercu::preparer(&contenu(&chemin), &[], &interdits).is_err(), "{}", chemin.display());
        assert!(apercu::preparer(&dossier_entier(&chemin), &[], &interdits).is_err(), "{}", chemin.display());
    }
    let windows = PathBuf::from(std::env::var("SystemRoot").unwrap());
    assert!(apercu::preparer(&contenu(&windows.join("Temp")), &[], &interdits).is_err());
}

#[test]
fn interdits_partages_entre_fils() {
    // La garde est appelée depuis le fil de la corbeille : les interdits doivent être partagés.
    let interdits = interdits();
    let copie = Arc::clone(&interdits);
    std::thread::spawn(move || {
        assert!(verifier_cible(Path::new(r"C:\Windows"), &copie).is_err());
    })
    .join()
    .unwrap();
}
