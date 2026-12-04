//! L'aide de la durée du démarrage (spec 020, lot D, ADR 0009), lancée pour de vrai mais sans
//! l'invite UAC (`eleve` à faux) : elle ne fait que lire le journal Diagnostics-Performance. Sans
//! droits, Windows refuse la lecture et l'aide le dit par le tube ; en administrateur
//! (intégration continue), elle rend les démarrages mesurés.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use clean_core::diagnostic;
use clean_core::eleve::ErreurRapide;

#[test]
fn duree_du_demarrage_par_l_aide() {
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_clean-app"));
    match diagnostic::mesurer(&exe, false) {
        Ok(d) => {
            assert!(d.ralentisseurs.len() <= 10);
            assert!(d.demarrages.windows(2).all(|p| p[0].date >= p[1].date), "du plus récent au plus ancien");
        }
        Err(ErreurRapide::Aide(texte)) => assert!(!texte.trim().is_empty()),
        Err(e) => panic!("l'aide n'a pas répondu : {e}"),
    }
}

/// Des arguments qui ne sont pas exactement ceux de Clean : l'aide s'arrête sans rien lire.
#[test]
fn l_aide_refuse_d_autres_arguments() {
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_clean-app"));
    for arguments in [vec!["--duree-demarrage"], vec!["--duree-demarrage", "--canal", "autre"]] {
        let statut = std::process::Command::new(&exe).args(&arguments).status().unwrap();
        assert_ne!(statut.code(), Some(0), "{arguments:?}");
    }
}
