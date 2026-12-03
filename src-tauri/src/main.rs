//! Point d'entrée de l'application Clean.

#![forbid(unsafe_code)]
// Pas de console derrière la fenêtre en version publiée.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Aide élevée du scan rapide (spec 006) : `clean-app.exe --mft C: --canal …`, lancée par
    // l'invite UAC ; elle lit la MFT, répond par le tube, puis s'arrête. Rien d'autre ne démarre.
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().map(String::as_str) == Some(clean_core::eleve::ARG_MFT) {
        std::process::exit(clean_core::eleve::servir(&arguments));
    }
    // Aide élevée du compactage (spec 008) : `clean-app.exe --compacter <wsl:{GUID}|docker>
    // --canal …` ; elle relit le chemin du disque elle-même, le compacte, répond, et s'arrête.
    if arguments.first().map(String::as_str) == Some(clean_core::virtuels::ARG_COMPACTER) {
        std::process::exit(clean_core::virtuels::servir_compactage(&arguments));
    }
    clean_app::lancer();
}
