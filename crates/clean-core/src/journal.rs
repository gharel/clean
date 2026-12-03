//! Journal des actions, une ligne JSON par vidage, dans `%LOCALAPPDATA%\Clean\journal.jsonl`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

use crate::corbeille::Rapport;

fn maintenant() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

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
        let horodatage = maintenant();
        let ligne =
            serde_json::to_string(&Entree { horodatage, regle, emplacement, rapport }).map_err(io::Error::other)?;
        let mut fichier = OpenOptions::new().create(true).append(true).open(&self.chemin)?;
        writeln!(fichier, "{ligne}")
    }

    fn ajouter(&self, ligne: &serde_json::Value) -> io::Result<()> {
        if let Some(dossier) = self.chemin.parent() {
            fs::create_dir_all(dossier)?;
        }
        let mut fichier = OpenOptions::new().create(true).append(true).open(&self.chemin)?;
        writeln!(fichier, "{ligne}")
    }

    /// Un disque virtuel compacté (spec 008) : une ligne « compacte », distincte des mises à la
    /// corbeille, avec la taille occupée avant et après.
    pub fn ecrire_compactage(&self, regle: &str, disque: &str, avant: u64, apres: u64) -> io::Result<()> {
        self.ajouter(&serde_json::json!({
            "horodatage": maintenant(), "regle": regle, "action": "compacte",
            "disque": disque, "avant": avant, "apres": apres,
        }))
    }

    /// Ce que Docker a retiré : définitif (ADR 0002).
    pub fn ecrire_docker(&self, regle: &str, recupere: u64) -> io::Result<()> {
        self.ajouter(&serde_json::json!({
            "horodatage": maintenant(), "regle": regle, "action": "definitif", "recupere": recupere,
        }))
    }

    /// Heure du dernier compactage de ce disque, s'il y en a eu un.
    pub fn dernier_compactage(&self, disque: &str) -> Option<u64> {
        self.lire()
            .ok()?
            .iter()
            .filter(|l| l["action"] == "compacte" && l["disque"] == disque)
            .filter_map(|l| l["horodatage"].as_u64())
            .max()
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
