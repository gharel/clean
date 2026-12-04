//! État des disques tel que Windows le rapporte (spec 014), sans droits et en lecture seule.
//!
//! Clean ne lit pas lui-même les attributs SMART : il relaie `MSFT_PhysicalDisk.HealthStatus`
//! (module Storage de Windows), par un script PowerShell constant. Il ne donne **ni note ni
//! pourcentage** : sain, avertissement, défaillant ou inconnu, avec une phrase.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::Serialize;

use crate::powershell;

/// Page Stockage des Paramètres de Windows (disques et volumes).
pub const PAGE_STOCKAGE: &str = "ms-settings:storagesense";

pub const SCRIPT_SANTE: &str = r#"$d = @(Get-PhysicalDisk | ForEach-Object {
  [pscustomobject]@{ numero = [string]$_.DeviceId; type = [string]$_.MediaType; etat = [string]$_.HealthStatus; bus = [string]$_.BusType }
})
$v = @(Get-Partition | Where-Object DriveLetter | ForEach-Object {
  [pscustomobject]@{ lettre = [string]$_.DriveLetter; disque = [string]$_.DiskNumber }
})
ConvertTo-Json -InputObject @{ disques = $d; volumes = $v } -Depth 3 -Compress"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Etat {
    Sain,
    Avertissement,
    Defaillant,
    Inconnu,
}

impl Etat {
    pub fn depuis(texte: &str) -> Etat {
        match texte.trim().to_lowercase().as_str() {
            "healthy" | "0" => Etat::Sain,
            "warning" | "1" => Etat::Avertissement,
            "unhealthy" | "2" => Etat::Defaillant,
            _ => Etat::Inconnu,
        }
    }

    /// La phrase affichée : jamais « Sain » seul (une fausse assurance), jamais d'alarme inventée.
    pub fn phrase(self) -> &'static str {
        match self {
            Etat::Sain => "Windows ne signale aucun problème. Cela ne remplace pas une sauvegarde.",
            Etat::Avertissement | Etat::Defaillant => {
                "Windows signale un problème sur ce disque. Sauvegardez vos fichiers dès maintenant."
            }
            Etat::Inconnu => "État non communiqué par Windows.",
        }
    }

    pub fn alerte(self) -> bool {
        matches!(self, Etat::Avertissement | Etat::Defaillant)
    }
}

/// L'état du disque qui porte un volume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EtatVolume {
    /// « C: ».
    pub volume: String,
    /// « SSD », « disque dur » ou `None`.
    pub support: Option<String>,
    pub etat: Etat,
    pub phrase: String,
}

fn texte(v: &serde_json::Value, cle: &str) -> String {
    v.get(cle).and_then(serde_json::Value::as_str).unwrap_or_default().trim().to_string()
}

/// Le JSON du script, volume par volume.
pub fn depuis_json(valeur: &serde_json::Value) -> Vec<EtatVolume> {
    let disques = powershell::liste(valeur.get("disques").cloned().unwrap_or_default());
    powershell::liste(valeur.get("volumes").cloned().unwrap_or_default())
        .iter()
        .filter_map(|v| {
            let lettre = texte(v, "lettre");
            let lettre = lettre.chars().next().filter(char::is_ascii_alphabetic)?.to_ascii_uppercase();
            let numero = texte(v, "disque");
            let disque = disques.iter().find(|d| texte(d, "numero") == numero);
            let etat = disque.map_or(Etat::Inconnu, |d| Etat::depuis(&texte(d, "etat")));
            let support = disque.and_then(|d| match texte(d, "type").to_lowercase().as_str() {
                "ssd" | "4" => Some("SSD".to_string()),
                "hdd" | "3" => Some("disque dur".to_string()),
                _ => None,
            });
            Some(EtatVolume { volume: format!("{lettre}:"), support, etat, phrase: etat.phrase().to_string() })
        })
        .collect()
}

/// L'état des disques de ce PC (quelques secondes, lecture seule).
pub fn lire(annule: &AtomicBool) -> Result<Vec<EtatVolume>, String> {
    let json = powershell::lire(SCRIPT_SANTE, Duration::from_secs(60), annule).map_err(|e| e.to_string())?;
    Ok(depuis_json(&json))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etats_factices() {
        let json = serde_json::json!({
            "disques": [
                {"numero": "0", "type": "SSD", "etat": "Healthy"},
                {"numero": "1", "type": "HDD", "etat": "Warning"},
                {"numero": "2", "type": "Unspecified", "etat": "Unhealthy"}
            ],
            "volumes": [
                {"lettre": "C", "disque": "0"}, {"lettre": "d", "disque": "1"},
                {"lettre": "E", "disque": "2"}, {"lettre": "F", "disque": "9"}, {"lettre": "", "disque": "0"}
            ]
        });
        let v = depuis_json(&json);
        assert_eq!(v.len(), 4);
        assert_eq!((v[0].volume.as_str(), v[0].support.as_deref(), v[0].etat), ("C:", Some("SSD"), Etat::Sain));
        assert!(v[0].phrase.contains("ne remplace pas une sauvegarde"), "« sain » n'est jamais écrit seul");
        assert_eq!(
            (v[1].volume.as_str(), v[1].support.as_deref(), v[1].etat),
            ("D:", Some("disque dur"), Etat::Avertissement)
        );
        assert!(v[1].etat.alerte() && v[1].phrase.contains("Sauvegardez"));
        assert_eq!((v[2].support.as_deref(), v[2].etat), (None, Etat::Defaillant));
        assert_eq!(v[3].etat, Etat::Inconnu, "disque absent du rapport : inconnu, pas sain");
        // Un objet seul (PowerShell n'en fait pas une liste) est lu aussi.
        let seul = serde_json::json!({"disques": {"numero": "0", "etat": "Healthy"}, "volumes": {"lettre": "C", "disque": "0"}});
        assert_eq!(depuis_json(&seul)[0].etat, Etat::Sain);
    }

    #[test]
    fn script_en_lecture_seule() {
        for verbe in powershell::VERBES_INTERDITS {
            assert!(!SCRIPT_SANTE.contains(verbe), "{verbe}");
        }
    }

    #[test]
    fn lecture_reelle_en_lecture_seule() {
        let v = lire(&AtomicBool::new(false)).unwrap();
        assert!(v.iter().any(|e| e.volume == "C:"));
    }
}
