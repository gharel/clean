//! Intègre chaque règle de `catalogue/` à l'exécutable, dans l'ordre alphabétique : ajouter une
//! règle, c'est seulement ajouter son fichier TOML.

use std::fs;
use std::path::PathBuf;

fn main() {
    let dossier = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalogue");
    println!("cargo:rerun-if-changed={}", dossier.display());
    let mut fichiers: Vec<PathBuf> = fs::read_dir(&dossier)
        .map(|e| e.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect())
        .unwrap_or_default();
    fichiers.sort();
    let mut code = String::from("[\n");
    for chemin in &fichiers {
        println!("cargo:rerun-if-changed={}", chemin.display());
        let nom = chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        code.push_str(&format!("    ({nom:?}, include_str!({:?})),\n", chemin.display().to_string()));
    }
    code.push(']');
    let sortie = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default()).join("catalogue.rs");
    if let Err(e) = fs::write(&sortie, code) {
        panic!("écriture de {} : {e}", sortie.display());
    }
}
