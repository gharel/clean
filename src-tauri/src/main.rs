//! Point d'entrée de l'application Clean.

#![forbid(unsafe_code)]
// Pas de console derrière la fenêtre en version publiée.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    clean_app::lancer();
}
