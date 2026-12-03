//! Banc de la spec 005 : parcourt un volume entier sans droits (lecture seule), puis donne la
//! durée, le nombre de fichiers, la mémoire et les plus gros dossiers de premier niveau.
//!   cargo run --release -p clean-core --example chrono_disque -- C:

use std::time::{Duration, Instant};

use clean_core::disque::{self, Progression};
use clean_core::format::taille;

fn main() {
    let volume = std::env::args().nth(1).unwrap_or_else(|| "C:".to_string());
    let progression = Progression::default();
    let debut = Instant::now();
    let resultat = std::thread::scope(|s| {
        let fil = s.spawn(|| disque::parcourir_volume(&volume, &progression));
        let mut releves = 0u32;
        while !fil.is_finished() {
            std::thread::sleep(Duration::from_millis(250));
            releves += 1;
            if releves.is_multiple_of(20) {
                let a = progression.instantane();
                eprintln!("  {:>5.1} s : {} fichiers, {}", debut.elapsed().as_secs_f64(), a.fichiers, taille(a.taille));
            }
        }
        fil.join()
    });
    let arbre = match resultat {
        Ok(Ok(a)) => a,
        Ok(Err(e)) => {
            eprintln!("Refusé : {e}");
            std::process::exit(1);
        }
        Err(_) => std::process::exit(2),
    };
    println!(
        "{volume} : {} en {:.1} s ; {} fichiers, {} dossiers, {} nœuds, {} illisibles, {} liens, {} en ligne seulement",
        taille(arbre.taille()),
        arbre.duree_ms as f64 / 1000.0,
        arbre.fichiers,
        arbre.dossiers,
        arbre.len(),
        arbre.illisibles,
        arbre.liens,
        arbre.en_ligne,
    );
    if let Some(m) = disque::memoire_crete() {
        println!("Mémoire de crête : {}", taille(m));
    }
    for e in arbre.enfants_tries(0).into_iter().take(12) {
        let n = arbre.noeud(e).map_or(0, |n| n.taille);
        println!("  {:>10}  {}", taille(n), arbre.nom(e));
    }
}
