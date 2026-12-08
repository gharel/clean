//! Lancer un programme externe sans fenêtre, avec un délai et une annulation (specs 012 et suivantes).
//!
//! Le programme et ses arguments sont toujours construits par le cœur ; rien ne vient de la fenêtre.

use std::io::{self, Read};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Ce qu'a rendu un programme : son code de sortie et ses deux flux, en octets bruts.
#[derive(Debug, Clone, Default)]
pub struct Sortie {
    /// Code de sortie ; `None` si le programme a été arrêté.
    pub code: Option<i32>,
    pub sortie: Vec<u8>,
    pub erreur: Vec<u8>,
}

impl Sortie {
    /// Le code de sortie lu comme un HRESULT (`0x8A15…` pour winget).
    pub fn hresult(&self) -> Option<u32> {
        self.code.map(|c| c as u32)
    }
}

/// Lance `programme` sans fenêtre et attend sa fin. Au-delà du `delai`, ou dès que `annule` passe à
/// vrai, le programme est arrêté et l'erreur est `TimedOut` ou `Interrupted`.
pub fn executer(programme: &Path, arguments: &[String], delai: Duration, annule: &AtomicBool) -> io::Result<Sortie> {
    executer_avec(programme, arguments, &[], delai, annule)
}

/// Comme [`executer`], avec des variables d'environnement en plus (`GIT_TERMINAL_PROMPT=0`…).
pub fn executer_avec(
    programme: &Path,
    arguments: &[String],
    env: &[(&str, &str)],
    delai: Duration,
    annule: &AtomicBool,
) -> io::Result<Sortie> {
    let mut enfant = Command::new(programme)
        .args(arguments)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    let lire = |flux: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut octets = Vec::new();
            if let Some(mut f) = flux {
                let _ = f.read_to_end(&mut octets);
            }
            octets
        })
    };
    let sortie = lire(enfant.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let erreur = lire(enfant.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let debut = Instant::now();
    let statut = loop {
        if let Some(statut) = enfant.try_wait()? {
            break statut;
        }
        let annulation = annule.load(Ordering::Relaxed);
        if annulation || debut.elapsed() > delai {
            let _ = enfant.kill();
            let _ = enfant.wait();
            let genre = if annulation { io::ErrorKind::Interrupted } else { io::ErrorKind::TimedOut };
            return Err(io::Error::new(genre, "la commande a été arrêtée"));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    // Un installateur ou une appli relancée peut avoir hérité des tubes : après la fin du
    // processus, on attend leurs lecteurs 5 s au plus, sans bloquer la file.
    let joindre = |lecteur: std::thread::JoinHandle<Vec<u8>>| {
        let fin = Instant::now();
        while !lecteur.is_finished() && fin.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(20));
        }
        if lecteur.is_finished() { lecteur.join().unwrap_or_default() } else { Vec::new() }
    };
    Ok(Sortie { code: statut.code(), sortie: joindre(sortie), erreur: joindre(erreur) })
}

/// Texte d'une sortie en UTF-8 (winget écrit en UTF-8 quand sa sortie est redirigée), sans
/// marque d'ordre des octets.
pub fn texte(octets: &[u8]) -> String {
    String::from_utf8_lossy(octets).trim_start_matches('\u{feff}').to_string()
}
