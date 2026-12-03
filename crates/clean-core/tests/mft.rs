//! Scan rapide (spec 006) : arguments de l'aide, tube réservé, lecture seule, et égalité avec le
//! parcours standard sur un disque virtuel (intégration continue, en administrateur).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use clean_core::disque::{self, Arbre, Genre, LIEN_PHYSIQUE, Progression};
use clean_core::eleve;
use clean_core::mft;

fn args(liste: &[&str]) -> Vec<String> {
    liste.iter().map(|s| s.to_string()).collect()
}

const CANAL: &str = "clean-mft-0123456789abcdef0123456789abcdef";

#[test]
fn l_aide_n_accepte_qu_une_lettre_de_volume_et_un_canal() {
    let systeme = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    assert_eq!(eleve::analyser_arguments(&args(&["--mft", &systeme, "--canal", CANAL])).unwrap().volume, systeme);
    let libre = ('M'..='Y').rev().find(|l| !Path::new(&format!("{l}:\\")).exists()).unwrap();
    let refuses = [
        vec![],
        vec!["--mft"],
        vec!["--mft", "C:"],
        vec!["--mft", r"C:\Windows", "--canal", CANAL],
        vec!["--mft", r"\\?\C:", "--canal", CANAL],
        vec!["--mft", r"\\.\C:", "--canal", CANAL],
        vec!["--mft", r"\\serveur\partage", "--canal", CANAL],
        vec!["--mft", "C:\\", "--canal", CANAL],
        vec!["--mft", "1:", "--canal", CANAL],
        vec!["--mft", "C:", "--canal", "clean-mft-court"],
        vec!["--mft", "C:", "--canal", r"..\..\autre"],
        vec!["--mft", "C:", "--canal", "clean-mft-0123456789ABCDEF0123456789ABCDEF"],
        vec!["--mft", "C:", "--canal", CANAL, "--en-plus"],
        vec!["--autre", "C:", "--canal", CANAL],
    ];
    for liste in refuses {
        assert!(eleve::analyser_arguments(&args(&liste)).is_err(), "{liste:?} accepté");
    }
    let absent = format!("{libre}:");
    assert!(eleve::analyser_arguments(&args(&["--mft", &absent, "--canal", CANAL])).is_err());
    // Le code de sortie, sans canal valide : rien n'est ouvert.
    assert_eq!(eleve::servir(&args(&["--mft", "C:", "--canal", "x"])), 2);
}

#[test]
fn noms_de_canal_au_hasard() {
    let a = eleve::nom_de_canal().unwrap();
    let b = eleve::nom_de_canal().unwrap();
    assert_ne!(a, b);
    assert!(eleve::analyser_arguments(&args(&["--mft", "C:", "--canal", &a])).is_ok());
}

#[test]
fn un_client_inattendu_est_rejete() {
    assert!(eleve::essai_client_inattendu().unwrap(), "le tube a accepté un client qui n'est pas l'aide lancée");
}

#[test]
fn sans_droits_le_scan_rapide_le_dit() {
    match mft::scanner_volume("C:", &Progression::default()) {
        Err(erreur) => {
            assert!(!eleve::peut_lire_la_mft("C:"));
            assert!(eleve::droits_manquants(&erreur), "{erreur}");
        }
        // Intégration continue : la table des fichiers d'un vrai volume système est lue.
        Ok(arbre) => {
            assert!(eleve::peut_lire_la_mft("C:"));
            assert!(arbre.rapide && arbre.complet && arbre.fichiers > 10_000, "{} fichiers", arbre.fichiers);
            eprintln!("C: lu par la MFT : {} fichiers en {} ms", arbre.fichiers, arbre.duree_ms);
        }
    }
}

/// Lit un fichier source du cœur sans ses commentaires.
fn code(relatif: &str) -> String {
    let texte = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(relatif)).unwrap();
    texte.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n")
}

#[test]
fn le_chemin_de_l_aide_ne_fait_que_lire() {
    let volume = code("src/win/volume.rs");
    assert_eq!(volume.matches("CreateFileW(").count(), 1, "une seule ouverture du volume");
    assert!(volume.contains("GENERIC_READ.0"));
    for interdit in [
        "GENERIC_WRITE",
        "GENERIC_ALL",
        "FILE_GENERIC_WRITE",
        "WriteFile",
        "FSCTL_LOCK",
        "FSCTL_DISMOUNT",
        "DeleteFile",
        "MoveFile",
        "SetFile",
    ] {
        assert!(!volume.contains(interdit), "win/volume.rs : {interdit}");
    }
    for fichier in ["src/mft.rs", "src/eleve.rs", "src/win/volume.rs"] {
        let texte = code(fichier);
        for interdit in [
            "corbeille",
            "recycler",
            "apercu",
            "journal",
            "File::create",
            "fs::write",
            "create(true)",
            "remove_file",
            "remove_dir",
            "fs::rename",
            "fs::copy",
            "set_len",
            "DeleteFile",
            "MoveFile",
            "SHFileOperation",
            "IFileOperation",
        ] {
            assert!(!texte.contains(interdit), "{fichier} : {interdit}");
        }
    }
    // L'aide n'ouvre qu'un fichier : le tube du principal.
    let aide = code("src/eleve.rs");
    assert_eq!(aide.matches("OpenOptions").count(), 1);
    assert!(aide.contains(r#"OpenOptions::new().write(true).open(format!("{TUBES}{canal}"))"#));
}

// ---------------------------------------------------------------------------------------------
// Intégration continue : un disque virtuel NTFS (`CLEAN_ESSAI_MFT_VOLUME`, en administrateur).
// ---------------------------------------------------------------------------------------------

fn ecrire(chemin: &Path, contenu: &[u8]) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, contenu).unwrap();
}

fn cmd(arguments: &[&str]) {
    let s = Command::new("cmd").arg("/c").args(arguments).status().unwrap();
    assert!(s.success(), "{arguments:?}");
}

fn remplir(essai: &Path) {
    ecrire(&essai.join("petit.txt"), b"abcde");
    ecrire(&essai.join("vide.txt"), b"");
    ecrire(&essai.join("moyen.bin"), &[7u8; 700]);
    ecrire(&essai.join("gros.bin"), &vec![9u8; 300_000]);
    ecrire(&essai.join(r"a\b\c\profond.bin"), &vec![1u8; 70_000]);
    ecrire(&essai.join("été").join("日本語 ünïcode.txt"), &[4u8; 4096]);
    for i in 0..2000 {
        ecrire(&essai.join(format!(r"beaucoup\f-{i:04}.bin")), &vec![(i % 251) as u8; (i * 37) % 9000]);
    }
    // Liens physiques, dans un même dossier : un seul compte.
    ecrire(&essai.join(r"liens\original.bin"), &vec![3u8; 100_000]);
    for i in 1..=3 {
        fs::hard_link(essai.join(r"liens\original.bin"), essai.join(format!(r"liens\lien-{i}.bin"))).unwrap();
    }
    // Deux cents noms : l'enregistrement déborde et NTFS crée une liste d'attributs.
    ecrire(&essai.join(r"liste\source.bin"), &vec![5u8; 50_000]);
    for i in 0..200 {
        fs::hard_link(
            essai.join(r"liste\source.bin"),
            essai.join(format!(r"liste\un-nom-assez-long-pour-remplir-l-enregistrement-{i:03}.bin")),
        )
        .unwrap();
    }
    // Compressé par NTFS.
    let texte = "Clean ne fait que lire le disque. ".repeat(40_000);
    ecrire(&essai.join(r"compresse\texte.txt"), texte.as_bytes());
    cmd(&["compact", "/c", "/q", &essai.join(r"compresse\texte.txt").display().to_string()]);
    // Creux : 64 Mo annoncés, 4 Ko écrits.
    let creux = essai.join(r"creux\creux.bin");
    ecrire(&creux, &[8u8; 4096]);
    cmd(&["fsutil", "sparse", "setflag", &creux.display().to_string()]);
    fs::OpenOptions::new().write(true).open(&creux).unwrap().set_len(64 << 20).unwrap();
    // Jonction et lien symbolique : montrés, jamais suivis.
    cmd(&["mklink", "/J", &essai.join("jonction").display().to_string(), &essai.join("a").display().to_string()]);
    std::os::windows::fs::symlink_file(essai.join("petit.txt"), essai.join("lien-symbolique.txt")).unwrap();
}

/// Noms, tailles et dates de tout ce qu'il y a sous `dossier` (sans suivre les liens).
fn empreinte(dossier: &Path) -> BTreeMap<String, (u64, Option<std::time::SystemTime>)> {
    let mut carte = BTreeMap::new();
    let mut pile = vec![dossier.to_path_buf()];
    while let Some(d) = pile.pop() {
        for e in fs::read_dir(&d).unwrap() {
            let e = e.unwrap();
            let m = fs::symlink_metadata(e.path()).unwrap();
            carte.insert(e.path().display().to_string(), (m.len(), m.modified().ok()));
            if m.is_dir() && !m.file_type().is_symlink() && !e.path().ends_with("jonction") {
                pile.push(e.path());
            }
        }
    }
    carte
}

/// Compare deux sous-arbres nœud par nœud : mêmes noms, mêmes genres, mêmes tailles.
fn comparer(standard: &Arbre, s: u32, rapide: &Arbre, r: u32, ecarts: &mut Vec<String>) {
    let ns = standard.noeud(s).unwrap();
    let nr = rapide.noeud(r).unwrap();
    let chemin = standard.chemin(s).display().to_string();
    if ns.genre != nr.genre {
        ecarts.push(format!("{chemin} : genre {:?} / {:?}", ns.genre, nr.genre));
        return;
    }
    let lien = (ns.drapeaux | nr.drapeaux) & LIEN_PHYSIQUE != 0;
    if ns.taille != nr.taille && (ns.genre == Genre::Dossier || !lien) {
        ecarts.push(format!("{chemin} : taille {} / {}", ns.taille, nr.taille));
    }
    let enfants_r: BTreeMap<String, u32> = rapide.enfants(r).map(|e| (rapide.nom(e), e)).collect();
    let enfants_s: BTreeMap<String, u32> = standard.enfants(s).map(|e| (standard.nom(e), e)).collect();
    if enfants_r.keys().collect::<Vec<_>>() != enfants_s.keys().collect::<Vec<_>>() {
        ecarts.push(format!("{chemin} : {} enfants / {}", enfants_s.len(), enfants_r.len()));
    }
    for (nom, &e) in &enfants_s {
        if let Some(&f) = enfants_r.get(nom) {
            comparer(standard, e, rapide, f, ecarts);
        }
    }
}

#[test]
#[ignore = "administrateur et disque virtuel : intégration continue seulement"]
fn scan_rapide_egal_au_scan_standard() {
    let Ok(volume) = std::env::var("CLEAN_ESSAI_MFT_VOLUME") else {
        eprintln!("CLEAN_ESSAI_MFT_VOLUME absent : test sauté");
        return;
    };
    assert!(eleve::peut_lire_la_mft(&volume), "l'intégration continue peut ouvrir le volume");
    let racine = PathBuf::from(format!("{volume}\\"));
    let essai = racine.join("essai");
    let flux = racine.join("flux");
    let _ = fs::remove_dir_all(&essai);
    let _ = fs::remove_dir_all(&flux);
    remplir(&essai);
    // Un flux nommé : compté par le scan rapide (tous les flux `$DATA`), pas par la liste du dossier.
    ecrire(&flux.join("avec-flux.txt"), b"0123456789");
    fs::write(format!("{}:secret", flux.join("avec-flux.txt").display()), vec![6u8; 50_000]).unwrap();
    let lettre = volume.trim_end_matches(':');
    let ecrit = Command::new("powershell")
        .args(["-NoProfile", "-Command", &format!("Write-VolumeCache -DriveLetter {lettre}")])
        .status()
        .unwrap();
    assert!(ecrit.success(), "Write-VolumeCache");

    let avant = empreinte(&essai);
    let standard = disque::parcourir(&racine, &Progression::default()).unwrap();
    let progression = Progression::default();
    let debut = std::time::Instant::now();
    let rapide = mft::scanner_volume(&volume, &progression).unwrap();
    let duree = debut.elapsed();
    assert_eq!(empreinte(&essai), avant, "le scan rapide n'a rien modifié");

    assert!(rapide.rapide && rapide.complet);
    assert_eq!(rapide.rejetes, 0);
    assert!(progression.instantane().lus > 0);
    let s = standard.trouver(&essai).unwrap();
    let r = rapide.trouver(&essai).expect("essai dans l'arbre rapide");
    let mut ecarts = Vec::new();
    comparer(&standard, s, &rapide, r, &mut ecarts);
    assert!(ecarts.is_empty(), "écarts entre les deux scans :\n{}", ecarts.join("\n"));
    let jonction = rapide.trouver(&essai.join("jonction")).unwrap();
    assert_eq!(rapide.noeud(jonction).unwrap().genre, Genre::Lien);
    assert_eq!(rapide.enfants(jonction).count(), 0);

    let taille = |a: &Arbre, p: &Path| a.noeud(a.trouver(p).unwrap()).unwrap().taille;
    let avec_flux = flux.join("avec-flux.txt");
    assert!(taille(&rapide, &avec_flux) >= taille(&standard, &avec_flux) + 50_000, "le flux nommé compte");
    let systeme = rapide.trouver(&racine.join(mft::SYSTEME_DE_FICHIERS)).unwrap();
    let meta = rapide.noeud(systeme).unwrap().taille;
    assert!(meta > 0);
    eprintln!(
        "volume {volume} : standard {} octets, rapide {} octets dont {} de métadonnées NTFS, {} fichiers, lu en {:?}",
        standard.taille(),
        rapide.taille(),
        meta,
        rapide.fichiers,
        duree
    );
    let _ = fs::remove_dir_all(&essai);
    let _ = fs::remove_dir_all(&flux);
}
