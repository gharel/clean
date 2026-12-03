//! Chronomètre chaque règle du catalogue : recherche des emplacements, puis mesure.
//! `cargo run --release -p clean-core --example chrono_catalogue`

use std::time::Instant;

use clean_core::catalogue::{self, Catalogue, environnement_reel};
use clean_core::chemins::Interdits;
use clean_core::mesure;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let interdits = Interdits::du_systeme();
    let catalogue = Catalogue::integre(&interdits)?;
    let debut_total = Instant::now();
    for regle in &catalogue.regles {
        let debut = Instant::now();
        let emplacements = catalogue::resoudre(regle, &environnement_reel);
        let recherche = debut.elapsed().as_secs_f64();
        let debut = Instant::now();
        let (mut fichiers, mut taille) = (0, 0);
        for e in &emplacements {
            let m = mesure::mesurer_rapide_sauf(&e.chemin, &regle.exclure);
            fichiers += m.fichiers;
            taille += m.taille;
        }
        let mesure = debut.elapsed().as_secs_f64();
        println!(
            "{:<18} recherche {recherche:>6.2} s  mesure {mesure:>6.2} s  {fichiers:>8} fichiers  {:>6.1} Go",
            regle.id,
            taille as f64 / 1073741824.0
        );
    }
    println!("total {:.2} s", debut_total.elapsed().as_secs_f64());
    Ok(())
}
