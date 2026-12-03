//! Rappel du disque plein (spec 009) : la vraie tâche planifiée, créée puis retirée. Seulement dans
//! l'intégration continue (`CLEAN_ESSAI_RAPPEL=1`) : jamais de tâche créée sur un vrai PC par les tests.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use clean_core::rappel;

#[test]
#[ignore = "crée et retire une vraie tâche planifiée : CLEAN_ESSAI_RAPPEL=1 et --include-ignored"]
fn tache_planifiee_creee_puis_retiree() {
    if std::env::var("CLEAN_ESSAI_RAPPEL").as_deref() != Ok("1") {
        eprintln!("CLEAN_ESSAI_RAPPEL absent : test sauté");
        return;
    }
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_clean-app"));
    rappel::supprimer().unwrap();
    assert!(!rappel::existe());

    rappel::creer(&exe).unwrap();
    assert!(rappel::existe());
    let requete = Command::new("schtasks").args(["/Query", "/TN", rappel::TACHE, "/XML"]).output().unwrap();
    let xml = String::from_utf8_lossy(&requete.stdout).to_string();
    eprintln!("{xml}");
    // Le Planificateur n'écrit pas le niveau par défaut (LeastPrivilege) : seul compte qu'il ne soit pas élevé.
    assert!(!xml.contains("HighestAvailable"), "jamais élevée : {xml}");
    assert!(xml.contains("InteractiveToken"), "{xml}");
    assert!(xml.contains("--verifier"), "{xml}");
    assert!(xml.contains("clean-app"), "{xml}");
    // Recréer remplace la tâche, sans erreur ni doublon.
    rappel::creer(&exe).unwrap();
    assert!(rappel::existe());

    // Sous le seuil : rien d'affiché, code 0, et le processus s'arrête aussitôt.
    let debut = Instant::now();
    let sortie = Command::new(&exe).args([rappel::ARG_VERIFIER, "--seuil", "100"]).output().unwrap();
    assert_eq!(sortie.status.code(), Some(0), "{sortie:?}");
    assert!(debut.elapsed() < Duration::from_secs(20), "{:?}", debut.elapsed());
    // Arguments inattendus : code 1, rien ne s'affiche.
    for args in [&["--verifier", "--seuil", "0"][..], &["--verifier", "--seuil"], &["--verifier", "x"]] {
        let sortie = Command::new(&exe).args(args).output().unwrap();
        assert_eq!(sortie.status.code(), Some(1), "{args:?}");
    }

    rappel::supprimer().unwrap();
    assert!(!rappel::existe());
    rappel::supprimer().unwrap();
}
