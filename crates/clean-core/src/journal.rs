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

    /// Un programme désinstallé par son assistant (spec 010, ADR 0007) : ce que Clean a lancé et
    /// ce qu'il a constaté ensuite.
    pub fn ecrire_desinstallation(&self, programme: &str, nom: &str, issue: &str) -> io::Result<()> {
        self.ajouter(&serde_json::json!({
            "horodatage": maintenant(), "action": "desinstalle", "programme": programme, "nom": nom, "issue": issue,
        }))
    }

    /// Une entrée du démarrage désactivée ou réactivée (spec 011), avec la valeur d'avant pour
    /// pouvoir la remettre.
    pub fn ecrire_demarrage(&self, entree: &str, nom: &str, active: bool, avant: Option<&[u8]>) -> io::Result<()> {
        let avant: Option<String> = avant.map(|o| o.iter().map(|b| format!("{b:02x}")).collect());
        self.ajouter(&serde_json::json!({
            "horodatage": maintenant(), "action": if active { "demarrage-reactive" } else { "demarrage-desactive" },
            "entree": entree, "nom": nom, "avant": avant,
        }))
    }

    /// Une entrée de démarrage orpheline retirée (spec 032, ADR 0013), notée **avant** le retrait :
    /// la valeur `Run` exacte (type, octets, état) ou le raccourci mis à la corbeille.
    pub fn ecrire_retrait_demarrage(
        &self,
        entree: &str,
        nom: &str,
        valeur: Option<&crate::demarrage::ValeurRun>,
        raccourci: Option<&Path>,
    ) -> io::Result<()> {
        self.ajouter(&serde_json::json!({
            "horodatage": maintenant(), "regle": "demarrage", "action": "demarrage-retire", "entree": entree,
            "nom": nom, "valeur": valeur, "raccourci": raccourci.map(|r| r.display().to_string()),
        }))
    }

    /// Une entrée de démarrage remise par « Remettre l'entrée », ou un retrait qui a échoué après
    /// avoir été noté (`remise` faux).
    pub fn ecrire_remise_demarrage(&self, entree: &str, nom: &str, remise: bool) -> io::Result<()> {
        self.ajouter(&serde_json::json!({
            "horodatage": maintenant(), "regle": "demarrage",
            "action": if remise { "demarrage-remis" } else { "demarrage-non-retire" }, "entree": entree, "nom": nom,
        }))
    }

    /// Une branche git retirée (notée **avant**, avec son SHA), remise, ou dont le retrait a été
    /// refusé par git (spec 033, ADR 0014).
    pub fn ecrire_branche(&self, depot: &str, branche: &str, sha: &str, action: &str) -> io::Result<()> {
        self.ajouter(&serde_json::json!({
            "horodatage": maintenant(), "regle": "depots", "action": action, "depot": depot, "branche": branche,
            "sha": sha, "nom": branche,
        }))
    }

    /// Un geste de l'écran « Vitesse » (spec 020, ADR 0010) : lequel, et ce qu'il a donné.
    pub fn ecrire_geste(&self, geste: &str, nom: &str, fait: bool, message: &str) -> io::Result<()> {
        self.ajouter(&serde_json::json!({
            "horodatage": maintenant(), "regle": "vitesse", "action": "geste", "geste": geste, "nom": nom,
            "issue": if fait { "fait" } else { "echec" }, "message": message,
        }))
    }

    /// Une demande de fermeture polie des programmes qui bloquaient un aperçu (spec 023, ADR 0011).
    pub fn ecrire_fermeture(&self, demandes: &[String], fermes: &[String]) -> io::Result<()> {
        self.ajouter(&serde_json::json!({
            "horodatage": maintenant(), "regle": "apercu", "action": "fermeture", "nom": "Programmes qui bloquaient",
            "demandes": demandes, "fermes": fermes,
        }))
    }

    /// Une mise à jour lancée par winget (spec 012) : versions et issue.
    pub fn ecrire_mise_a_jour(
        &self,
        id: &str,
        nom: &str,
        avant: &str,
        apres: &str,
        issue: &str,
        message: Option<&str>,
    ) -> io::Result<()> {
        self.ajouter(&serde_json::json!({
            "horodatage": maintenant(), "action": "mis-a-jour", "id": id, "nom": nom,
            "avant": avant, "apres": apres, "issue": issue, "message": message,
        }))
    }

    /// Ce que Clean a retiré depuis le début : mis à la corbeille, gagné en compactant, retiré par
    /// Docker. Lignes illisibles ignorées.
    pub fn total_retire(&self) -> u64 {
        self.lire().unwrap_or_default().iter().map(retire_par).sum()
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

/// Octets retirés par une ligne du journal.
fn retire_par(ligne: &serde_json::Value) -> u64 {
    let n = |cle: &str| ligne[cle].as_u64().unwrap_or(0);
    match ligne["action"].as_str() {
        Some("compacte") => n("avant").saturating_sub(n("apres")),
        Some("definitif") => n("recupere"),
        Some(_) => 0,
        None => ligne["rapport"]["total_deplace"].as_u64().unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_retire_depuis_le_debut() {
        let dossier = std::env::temp_dir().join(format!("clean-essai-journal-{}", std::process::id()));
        let journal = Journal { chemin: dossier.join("journal.jsonl") };
        journal.ecrire_compactage("wsl", "wsl:{X}", 10_000, 4_000).unwrap();
        journal.ecrire_docker("docker", 500).unwrap();
        journal.ecrire_desinstallation("hkcu:Exemple", "Exemple", "termine").unwrap();
        journal.ecrire_demarrage("hkcu-run:Exemple", "Exemple", false, Some(&[2, 0, 0, 0])).unwrap();
        let ligne = serde_json::json!({"horodatage": 1, "regle": "npm", "emplacement": "x", "rapport": {"total_deplace": 1_500}});
        journal.ajouter(&ligne).unwrap();
        assert_eq!(journal.total_retire(), 6_000 + 500 + 1_500);
        let lignes = journal.lire().unwrap();
        assert_eq!(lignes[3]["action"], "demarrage-desactive");
        assert_eq!(lignes[3]["avant"], "02000000");
        let _ = fs::remove_dir_all(&dossier);
    }
}
