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
    // Durée des démarrages (spec 020, ADR 0009) : `clean-app.exe --duree-demarrage --canal …`,
    // lancée par l'invite UAC ; elle lit le journal Diagnostics-Performance, répond, et s'arrête.
    if arguments.first().map(String::as_str) == Some(clean_core::diagnostic::ARG_DUREE) {
        std::process::exit(clean_core::diagnostic::servir(&arguments));
    }
    // Exclusions de Defender (spec 034, ADR 0015) : `clean-app.exe --exclusions-defender --canal …`,
    // lancée par l'invite UAC ; elle lit les exclusions, répond, et s'arrête. Rien n'est réglé.
    if arguments.first().map(String::as_str) == Some(clean_core::defender::ARG_EXCLUSIONS) {
        std::process::exit(clean_core::defender::servir(&arguments));
    }
    // Réglage d'entrées de démarrage (spec 036, ADR 0016) : `clean-app.exe --regler-demarrage
    // <identifiants> <0|1> --canal …`, lancée par l'invite UAC ; elle relit les entrées, règle
    // celles qui le permettent, répond, et s'arrête. Rien n'est retiré.
    if arguments.first().map(String::as_str) == Some(clean_core::reglage_demarrage::ARG_REGLER) {
        std::process::exit(clean_core::reglage_demarrage::servir(&arguments));
    }
    // Rappel du disque plein (spec 009) : `clean-app.exe --verifier`, lancé par la tâche planifiée de
    // l'utilisateur ; rien sous le seuil, sinon une notification. Puis le processus s'arrête.
    if arguments.first().map(String::as_str) == Some(clean_core::rappel::ARG_VERIFIER) {
        std::process::exit(clean_app::vue_rappel::verifier(&arguments));
    }
    clean_app::lancer();
}
