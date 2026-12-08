//! Copies de travail et branches (spec 033, ADR 0014) sur de **vrais dépôts** créés par le test
//! dans son bac à sable (`%TEMP%\clean-essai\…`), avec le git de la machine. Rien n'est lu ni
//! touché hors du bac ; aucun réseau. Sans git, le test ne fait rien.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod commun;

use std::path::Path;
use std::process::Command;

use clean_core::git::{EtatBranche, EtatCopie, Git, chercher_depots};
use commun::*;

/// Lance git dans `dossier`, avec un auteur factice et une date fixe (il y a longtemps).
fn git(dossier: &Path, args: &[&str]) {
    let s = Command::new("git")
        .args(["-c", "user.name=Essai", "-c", "user.email=essai@exemple.invalid", "-c", "core.hooksPath=NUL"])
        .args(["-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false"])
        .arg("-C")
        .arg(dossier)
        .args(args)
        .env("GIT_AUTHOR_DATE", "2026-01-01T12:00:00")
        .env("GIT_COMMITTER_DATE", "2026-01-01T12:00:00")
        .output()
        .unwrap();
    assert!(s.status.success(), "git {args:?} : {}", String::from_utf8_lossy(&s.stderr));
}

fn commit(dossier: &Path, fichier: &str) {
    std::fs::write(dossier.join(fichier), fichier).unwrap();
    git(dossier, &["add", "."]);
    git(dossier, &["commit", "-q", "-m", fichier]);
}

#[test]
fn etats_et_gestes_sur_de_vrais_depots() {
    let Some(g) = Git::trouver() else {
        eprintln!("git introuvable : test sauté");
        return;
    };
    let bac = BacASable::nouveau("git");
    let projets = chemins_sans_prefixe(&bac.chemin("projets"));
    let depot = projets.join("site");
    std::fs::create_dir_all(&depot).unwrap();
    git(&depot, &["init", "-q"]);
    commit(&depot, "a.txt");
    // Une branche fusionnée (au même commit que main, puis main avance).
    git(&depot, &["branch", "fusionnee"]);
    git(&depot, &["branch", "wt-fusionnee"]);
    git(&depot, &["branch", "wt-modifiee"]);
    git(&depot, &["branch", "wt-disparue"]);
    commit(&depot, "b.txt");
    // Une branche non fusionnée.
    git(&depot, &["switch", "-q", "-c", "a-moi"]);
    commit(&depot, "c.txt");
    git(&depot, &["switch", "-q", "main"]);

    let wt = |nom: &str| depot.join(".claude").join("worktrees").join(nom);
    for (nom, branche) in [("fusionnee", "wt-fusionnee"), ("modifiee", "wt-modifiee"), ("disparue", "wt-disparue")] {
        git(&depot, &["worktree", "add", "-q", wt(nom).to_str().unwrap(), branche]);
    }
    git(&depot, &["worktree", "add", "-q", "-b", "wt-pas-fusionnee", wt("pas-fusionnee").to_str().unwrap()]);
    commit(&wt("pas-fusionnee"), "d.txt");
    std::fs::write(wt("modifiee").join("brouillon.txt"), "en cours").unwrap();
    std::fs::remove_dir_all(wt("disparue")).unwrap();

    assert_eq!(chercher_depots(std::slice::from_ref(&projets), 3), std::slice::from_ref(&depot));

    // Dans un mois : plus rien n'est « en cours ».
    let plus_tard = 1_900_000_000;
    let d = g.lire_depot(&depot, plus_tard);
    assert_eq!(d.erreur, None);
    assert_eq!(d.defaut.as_deref(), Some("main"));
    let etat = |fin: &str| d.copies.iter().find(|c| c.chemin.ends_with(fin)).map(|c| c.etat);
    assert_eq!(etat("fusionnee"), Some(EtatCopie::Fusionnee));
    assert_eq!(etat("modifiee"), Some(EtatCopie::Modifiee));
    assert_eq!(etat("disparue"), Some(EtatCopie::DossierDisparu));
    assert_eq!(etat("pas-fusionnee"), Some(EtatCopie::NonFusionnee));
    assert_eq!(d.copies.len(), 4, "jamais la copie principale");
    assert!(d.copies.iter().find(|c| c.chemin.ends_with("fusionnee")).unwrap().taille > 0);

    let branche = |nom: &str| d.branches.iter().find(|b| b.nom == nom).map(|b| b.etat);
    assert_eq!(branche("fusionnee"), Some(EtatBranche::Fusionnee));
    assert_eq!(branche("a-moi"), Some(EtatBranche::NonFusionnee));
    assert_eq!(branche("main"), None, "jamais la branche par défaut");
    assert_eq!(branche("wt-fusionnee"), None, "jamais une branche extraite dans une copie");

    // Aujourd'hui : la copie fusionnée vient d'être touchée, elle est « en cours ».
    let maintenant = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let d2 = g.lire_depot(&depot, maintenant);
    assert_eq!(d2.copies.iter().find(|c| c.chemin.ends_with("fusionnee")).map(|c| c.etat), Some(EtatCopie::EnCours));

    // Gestes : élaguer, retirer une branche fusionnée, la remettre ; git refuse une non fusionnée.
    g.elaguer(&depot).unwrap();
    let d3 = g.lire_depot(&depot, plus_tard);
    assert!(!d3.copies.iter().any(|c| c.chemin.ends_with("disparue")));
    let sha = d.branches.iter().find(|b| b.nom == "fusionnee").unwrap().sha.clone();
    g.retirer_branche(&depot, "fusionnee").unwrap();
    assert!(!g.lire_depot(&depot, plus_tard).branches.iter().any(|b| b.nom == "fusionnee"));
    g.remettre_branche(&depot, "fusionnee", &sha).unwrap();
    assert!(g.remettre_branche(&depot, "fusionnee", &sha).is_err(), "nom pris");
    assert!(g.retirer_branche(&depot, "a-moi").is_err(), "git -d refuse une branche non fusionnée");
    assert!(g.retirer_branche(&depot, "--force").is_err());
    assert!(g.lire_depot(&depot, plus_tard).branches.iter().any(|b| b.nom == "a-moi"));
}
