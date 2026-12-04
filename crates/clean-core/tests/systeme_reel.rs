//! Essais réels de l'entretien du PC (specs 010 et 011), **dans l'intégration continue
//! seulement** : ils écrivent dans le registre de l'utilisateur (une clé factice, retirée à la
//! fin) et lancent un faux désinstallateur. Jamais sur un vrai PC : chaque test est ignoré par
//! défaut et ne fait rien sans sa variable d'environnement.
//!
//! - `CLEAN_ESSAI_DESINSTALLER=1` : un faux programme inscrit dans HKCU, listé, désinstallé par
//!   Clean (le faux désinstallateur rend la main tout de suite et se relance, comme beaucoup
//!   d'assistants), clé disparue, restes trouvés puis mis à la corbeille d'essai ;
//! - `CLEAN_ESSAI_DEMARRAGE=1` : une entrée `Run` factice de HKCU désactivée puis réactivée par
//!   `StartupApproved`, la valeur `Run` identique octet pour octet.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod commun;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use clean_core::demarrage::{self, Etat, Source};
use clean_core::programmes::{self, Desinstallation, Lancement, Recherche};
use clean_core::{apercu, corbeille};
use commun::*;

const UNINSTALL: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\CleanEssaiDesinstaller";
const NOM_PROGRAMME: &str = "Clean essai désinstallation";
const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const APPROUVE_RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NOM_ENTREE: &str = "CleanEssaiDemarrage";

fn active(variable: &str) -> bool {
    if std::env::var(variable).as_deref() == Ok("1") {
        return true;
    }
    eprintln!("{variable} absent : test sauté (intégration continue seulement)");
    false
}

fn systeme32() -> PathBuf {
    PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32")
}

fn reg(arguments: &[&str]) -> std::process::Output {
    Command::new(systeme32().join("reg.exe")).args(arguments).output().unwrap()
}

/// Retire ce que le test a écrit au registre, même s'il échoue en route.
struct Nettoyage(Vec<Vec<&'static str>>);

impl Drop for Nettoyage {
    fn drop(&mut self) {
        for arguments in &self.0 {
            let _ = reg(arguments);
        }
    }
}

/// Texte d'un fichier `.reg` : `\` et `"` échappés.
fn echapper(texte: &str) -> String {
    texte.replace('\\', r"\\").replace('"', "\\\"")
}

/// Inscrit le faux programme par `reg import` (UTF-16 avec BOM), sans souci de guillemets.
fn inscrire(bac: &BacASable, valeurs: &[(&str, String)]) {
    let mut texte =
        format!("Windows Registry Editor Version 5.00\r\n\r\n[{}]\r\n", UNINSTALL.replace("HKCU", "HKEY_CURRENT_USER"));
    for (nom, valeur) in valeurs {
        texte.push_str(&format!("\"{nom}\"=\"{}\"\r\n", echapper(valeur)));
    }
    let mut octets = vec![0xFF, 0xFE];
    for u in texte.encode_utf16() {
        octets.extend_from_slice(&u.to_le_bytes());
    }
    let fichier = bac.fichier("programme.reg", &octets);
    let sortie = reg(&["import", fichier.to_str().unwrap()]);
    assert!(sortie.status.success(), "reg import : {}", String::from_utf8_lossy(&sortie.stderr));
}

#[test]
#[ignore = "écrit au registre et lance un faux désinstallateur : CLEAN_ESSAI_DESINSTALLER=1 et --include-ignored"]
fn desinstallation_reelle_d_un_faux_programme() {
    if !active("CLEAN_ESSAI_DESINSTALLER") {
        return;
    }
    let _nettoyage = Nettoyage(vec![vec!["delete", UNINSTALL, "/f"]]);
    let bac = BacASable::nouveau("desinstaller");

    // Le faux désinstallateur : une copie de cmd.exe dans le bac à sable, qui relance reg.exe en
    // arrière-plan puis rend la main ; c'est reg.exe qui retire la clé, un peu plus tard.
    let faux = bac.chemin("desinstalleur.exe");
    fs::copy(systeme32().join("cmd.exe"), &faux).unwrap();
    let commande = format!(
        r#""{}" /c start "" /min "{}" delete "{UNINSTALL}" /f"#,
        faux.display(),
        systeme32().join("reg.exe").display()
    );
    // Ce que le programme a laissé dans le « profil » (des bases du bac à sable).
    let programs = bac.dossier("Programs");
    let installation = bac.dossier(&format!("Programs/{NOM_PROGRAMME}"));
    bac.fichier(&format!("Programs/{NOM_PROGRAMME}/outil.exe"), &[0u8; 4096]);
    let roaming = bac.dossier("Roaming");
    bac.fichier(&format!("Roaming/{NOM_PROGRAMME}/reglages.txt"), b"theme=sombre");
    inscrire(
        &bac,
        &[
            ("DisplayName", NOM_PROGRAMME.to_string()),
            ("Publisher", "Clean essai".to_string()),
            ("DisplayVersion", "1.0".to_string()),
            ("UninstallString", commande),
            ("InstallLocation", installation.display().to_string()),
        ],
    );

    // Listé comme dans les Paramètres, avec la commande déclarée telle quelle.
    let tous = programmes::lire_registre();
    let p = tous.iter().find(|p| p.nom == NOM_PROGRAMME).expect("le faux programme doit être listé");
    match &p.desinstallation {
        Desinstallation::Commande { exe, arguments } => {
            assert_eq!(chemins_sans_prefixe(exe), chemins_sans_prefixe(&faux));
            assert!(arguments.starts_with("/c start"), "{arguments}");
        }
        autre => panic!("commande non comprise : {autre:?}"),
    }
    assert!(programmes::encore_installe(p));

    // Désinstallé par Clean : l'assistant rend la main, puis Clean regarde jusqu'à ce que la clé
    // disparaisse (l'assistant relancé finit ailleurs).
    let (lancement, assistant) = programmes::desinstaller(p).unwrap();
    assert_eq!(lancement, Lancement::Assistant);
    assert_eq!(assistant.expect("assistant suivi").attendre(30_000), Some(0));
    let debut = Instant::now();
    while programmes::encore_installe(p) {
        assert!(debut.elapsed() < Duration::from_secs(30), "la clé n'a pas disparu");
        std::thread::sleep(Duration::from_millis(200));
    }

    // Les restes : l'ancien dossier d'installation (coché d'office) et le dossier au nom du
    // programme (à vérifier), puis la corbeille d'essai.
    let interdits = interdits();
    let existe = |c: &Path| c.exists();
    let recherche = Recherche {
        bases: vec![roaming.clone(), programs.clone()],
        bases_information: Vec::new(),
        autres_emplacements: &[],
        processus: &[],
        autres_noms: &[],
        interdits: &interdits,
        existe: &existe,
        donnees: &programmes::contient_des_donnees,
    };
    let restes = programmes::restes(p, &recherche);
    assert_eq!(restes.len(), 2, "{restes:?}");
    let installe = restes.iter().find(|r| r.installation).expect("ancien dossier d'installation");
    assert_eq!(chemins_sans_prefixe(&installe.chemin), chemins_sans_prefixe(&installation));
    assert!(restes.iter().all(|r| r.deplacable));

    let corbeille_essai = CorbeilleFactice::nouvelle(&bac);
    for r in &restes {
        let a = apercu::preparer(&dossier_entier(&r.chemin), &[], &interdits).unwrap();
        let rapport = corbeille::executer(&a, &interdits, &corbeille_essai).unwrap();
        assert!(!rapport.deplaces.is_empty(), "{:?}", r.chemin);
        assert!(!r.chemin.exists(), "{:?} devrait être dans la corbeille d'essai", r.chemin);
    }
}

#[test]
#[ignore = "écrit dans StartupApproved : CLEAN_ESSAI_DEMARRAGE=1 et --include-ignored"]
fn desactiver_puis_reactiver_une_entree_de_l_utilisateur() {
    if !active("CLEAN_ESSAI_DEMARRAGE") {
        return;
    }
    let _nettoyage = Nettoyage(vec![
        vec!["delete", RUN, "/v", NOM_ENTREE, "/f"],
        vec!["delete", APPROUVE_RUN, "/v", NOM_ENTREE, "/f"],
    ]);
    let commande = systeme32().join("notepad.exe").display().to_string();
    assert!(reg(&["add", RUN, "/v", NOM_ENTREE, "/t", "REG_SZ", "/d", &commande, "/f"]).status.success());
    let valeur_run = || reg(&["query", RUN, "/v", NOM_ENTREE]).stdout;
    let avant = valeur_run();

    let brutes = demarrage::lire_brutes();
    let b = brutes.iter().find(|b| b.nom == NOM_ENTREE).expect("entrée factice lue");
    assert_eq!(b.source, Source::HkcuRun);
    assert_eq!(b.etat, Etat::Activee);

    // Une source de la machine n'est jamais écrite.
    assert!(demarrage::regler(Source::HklmRun, NOM_ENTREE, false, 1).is_err());

    let ancien = demarrage::regler(Source::HkcuRun, NOM_ENTREE, false, 0x01DB_0102_0304_0506).unwrap();
    assert_eq!(ancien, None);
    let (etat, octets) = demarrage::relire(Source::HkcuRun, NOM_ENTREE);
    assert_eq!(etat, Etat::Desactivee);
    assert_eq!(octets.as_deref().map(|o| o[0]), Some(3));

    let ancien = demarrage::regler(Source::HkcuRun, NOM_ENTREE, true, 0x01DB_0102_0304_0507).unwrap();
    assert_eq!(ancien.map(|o| o[0]), Some(3));
    assert_eq!(demarrage::relire(Source::HkcuRun, NOM_ENTREE).0, Etat::Activee);

    // L'entrée elle-même n'a jamais été touchée.
    assert_eq!(valeur_run(), avant);
}
