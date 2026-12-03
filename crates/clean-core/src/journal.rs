//! Journal des actions, une ligne JSON par vidage, dans `%LOCALAPPDATA%\Clean\journal.jsonl`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

use crate::corbeille::Rapport;

#[derive(Debug, Serialize)]
struct Entree<'a> {
    horodatage: u64,
    regle: &'a str,
    emplacement: &'a Path,
    rapport: &'a Rapport,
}

#[derive(Debug, Clone)]
pub struct Journal {
    pub chemin: PathBuf,
}

impl Journal {
    pub fn par_defaut() -> Option<Journal> {
        let local = std::env::var_os("LOCALAPPDATA")?;
        Some(Journal { chemin: PathBuf::from(local).join("Clean").join("journal.jsonl") })
    }

    pub fn ecrire(&self, regle: &str, emplacement: &Path, rapport: &Rapport) -> io::Result<()> {
        if let Some(dossier) = self.chemin.parent() {
            fs::create_dir_all(dossier)?;
        }
        let horodatage = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let ligne =
            serde_json::to_string(&Entree { horodatage, regle, emplacement, rapport }).map_err(io::Error::other)?;
        let mut fichier = OpenOptions::new().create(true).append(true).open(&self.chemin)?;
        writeln!(fichier, "{ligne}")
    }

    pub fn lire(&self) -> io::Result<Vec<serde_json::Value>> {
        let texte = fs::read_to_string(&self.chemin)?;
        texte
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).map_err(io::Error::other))
            .collect()
    }
}
