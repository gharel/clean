#![forbid(unsafe_code)]

use std::sync::Arc;

use clean_cli::{Contexte, USAGE, lancer};
use clean_core::catalogue::{Catalogue, environnement_reel};
use clean_core::chemins::Interdits;
use clean_core::corbeille::CorbeilleWindows;
use clean_core::journal::Journal;

fn main() {
    let interdits = Arc::new(Interdits::du_systeme());
    let catalogue = match Catalogue::integre(&interdits) {
        Ok(catalogue) => catalogue,
        Err(e) => {
            eprintln!("Catalogue invalide : {e}");
            std::process::exit(USAGE);
        }
    };
    let ctx = Contexte {
        env: &environnement_reel,
        interdits,
        catalogue,
        corbeille: &CorbeilleWindows,
        journal: Journal::par_defaut(),
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = lancer(&args, &ctx, &mut std::io::stdout());
    std::process::exit(code);
}
