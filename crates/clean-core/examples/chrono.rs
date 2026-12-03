//! Chronomètre la mesure d'un ou plusieurs dossiers : `cargo run --release --example chrono -- <chemin>…`

use std::time::Instant;

fn main() {
    for chemin in std::env::args().skip(1) {
        let debut = Instant::now();
        let mesure = clean_core::mesure::mesurer(std::path::Path::new(&chemin));
        println!(
            "{:>8.2} s  {:>9} fichiers  {:>14} octets  {chemin}",
            debut.elapsed().as_secs_f64(),
            mesure.fichiers,
            mesure.taille
        );
    }
}
