//! Microsoft Defender (spec 034, ADR 0015) : son état, lu sans droits, et ses exclusions, lues par
//! une aide élevée d'un seul usage **en lecture seule** (`clean-app.exe --exclusions-defender
//! --canal …`, comme l'ADR 0009). Clean ne change aucun réglage de Defender : pour retirer une
//! exclusion, il montre la commande (`montrees::retirer_exclusion`), à lancer vous-même.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalogue::{Environnement, developper};
use crate::eleve::ErreurRapide;
use crate::{chemins, diagnostic, montrees, powershell, secrets};

pub const ARG_EXCLUSIONS: &str = "--exclusions-defender";

const REGLES: &str = include_str!("../../../catalogue/securite/exclusions.toml");

/// État sans droits : protection en temps réel, mode, âge des définitions, dernière analyse.
pub const SCRIPT_ETAT: &str = r#"$r = @{}
try {
  $s = Get-MpComputerStatus
  $fins = @($s.QuickScanEndTime, $s.FullScanEndTime) | Where-Object { $_ } | ForEach-Object { [DateTimeOffset]::new($_).ToUnixTimeSeconds() }
  $r.temps_reel = [bool]$s.RealTimeProtectionEnabled
  $r.antivirus = [bool]$s.AntivirusEnabled
  $r.mode = [string]$s.AMRunningMode
  $r.age_definitions = [int]$s.AntivirusSignatureAge
  $r.analyse = ($fins | Measure-Object -Maximum).Maximum
} catch { $r.erreur = [string]$_.Exception.Message }
ConvertTo-Json -InputObject $r -Compress"#;

/// Les exclusions : lues par l'aide élevée seulement (`Get-MpPreference` les cache sinon).
pub const SCRIPT_EXCLUSIONS: &str = r#"$r = @{}
try {
  $p = Get-MpPreference
  $r.chemins = @($p.ExclusionPath | Where-Object { $_ })
  $r.extensions = @($p.ExclusionExtension | Where-Object { $_ })
  $r.processus = @($p.ExclusionProcess | Where-Object { $_ })
  $r.ip = @($p.ExclusionIpAddress | Where-Object { $_ })
} catch { $r.erreur = [string]$_.Exception.Message }
ConvertTo-Json -InputObject $r -Depth 3 -Compress"#;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Actif,
    /// Un autre antivirus protège ; Defender ne fait que des analyses ponctuelles.
    Passif,
    Desactive,
    Inconnu,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EtatDefender {
    pub temps_reel: bool,
    pub mode: Mode,
    /// En jours.
    pub age_definitions: Option<u32>,
    /// Fin de la dernière analyse, rapide ou complète (secondes depuis 1970).
    pub derniere_analyse: Option<u64>,
}

fn texte(v: &Value, cle: &str) -> Option<String> {
    v.get(cle).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

pub fn etat_depuis_json(v: &Value) -> Result<EtatDefender, String> {
    if let Some(e) = texte(v, "erreur") {
        return Err(e);
    }
    let antivirus = v.get("antivirus").and_then(Value::as_bool).unwrap_or(false);
    let mode = match texte(v, "mode").unwrap_or_default().to_lowercase() {
        m if m.starts_with("normal") => Mode::Actif,
        m if m.contains("passive") || m.contains("edr") => Mode::Passif,
        m if m.contains("not running") || m.is_empty() && !antivirus => Mode::Desactive,
        _ => Mode::Inconnu,
    };
    Ok(EtatDefender {
        temps_reel: v.get("temps_reel").and_then(Value::as_bool).unwrap_or(false),
        mode,
        age_definitions: v.get("age_definitions").and_then(Value::as_u64).map(|a| a.min(u64::from(u32::MAX)) as u32),
        derniere_analyse: v.get("analyse").and_then(Value::as_u64).filter(|&x| x > 0),
    })
}

pub fn lire_etat() -> Result<EtatDefender, String> {
    let annule = AtomicBool::new(false);
    let json = powershell::lire(SCRIPT_ETAT, Duration::from_secs(30), &annule).map_err(|e| e.to_string())?;
    etat_depuis_json(&json)
}

// ---------------------------------------------------------------------------------------------
// Exclusions
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum GenreExclusion {
    Chemin,
    Extension,
    Processus,
    Adresse,
}

impl GenreExclusion {
    /// Le nom du paramètre de `Remove-MpPreference` (`-ExclusionPath`…).
    fn parametre(self) -> &'static str {
        match self {
            GenreExclusion::Chemin => "Path",
            GenreExclusion::Extension => "Extension",
            GenreExclusion::Processus => "Process",
            GenreExclusion::Adresse => "IpAddress",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum Classe {
    Large,
    CheminAbsent,
    Ciblee,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Exclusion {
    pub genre: GenreExclusion,
    pub valeur: String,
    pub classe: Classe,
    pub explication: String,
    /// À lancer vous-même dans un terminal administrateur ; vide pour une exclusion ciblée.
    pub commandes: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Regles {
    dossiers: Vec<String>,
    extensions: Vec<String>,
    processus: Vec<String>,
}

fn regles() -> Result<Regles, String> {
    toml::from_str(REGLES).map_err(|e| format!("exclusions.toml : {e}"))
}

fn racine_de_disque(t: &str) -> bool {
    let t = t.trim_end_matches(['\\', '*']);
    t.len() == 2 && t.as_bytes()[0].is_ascii_alphabetic() && t.ends_with(':')
}

/// Classe une exclusion d'après les règles en données.
pub fn classer(genre: GenreExclusion, valeur: &str, env: Environnement<'_>) -> Result<Exclusion, String> {
    let r = regles()?;
    let bas = valeur.trim().to_lowercase();
    let (classe, explication) = match genre {
        GenreExclusion::Extension => {
            let ext = bas.trim_start_matches('*').trim_start_matches('.');
            if r.extensions.iter().any(|e| e == ext) {
                (Classe::Large, format!("Tout fichier .{ext}, où qu’il soit, échappe à l’analyse."))
            } else {
                (Classe::Ciblee, format!("Les fichiers .{ext} ne sont pas analysés."))
            }
        }
        GenreExclusion::Processus => {
            let nom = bas.rsplit('\\').next().unwrap_or(&bas);
            if nom.contains('*') || r.processus.iter().any(|p| p == nom) {
                (
                    Classe::Large,
                    "Ce que ce programme ouvre échappe à l’analyse ; les logiciels malveillants s’en servent souvent."
                        .to_string(),
                )
            } else {
                (Classe::Ciblee, "Les fichiers ouverts par ce programme ne sont pas analysés.".to_string())
            }
        }
        GenreExclusion::Adresse => (Classe::Ciblee, "Le trafic de cette adresse n’est pas inspecté.".to_string()),
        GenreExclusion::Chemin => {
            let chemin = developper(valeur.trim(), env).unwrap_or_else(|| PathBuf::from(valeur.trim()));
            let texte = chemin.display().to_string();
            let propre = PathBuf::from(texte.trim_end_matches(['\\', '*']));
            let larges: Vec<PathBuf> = r.dossiers.iter().filter_map(|d| developper(d, env)).collect();
            let contient_large = larges.iter().any(|l| chemins::est_dans(l, &propre));
            if racine_de_disque(&texte) || contient_large || secrets::synchronise(&propre, env) {
                (
                    Classe::Large,
                    "Tout ce qui s’y trouve échappe à l’analyse : un logiciel malveillant téléchargé ou lancé depuis là n’est pas vu."
                        .to_string(),
                )
            } else if !propre.exists() && !texte.contains('*') {
                (Classe::CheminAbsent, "Ce dossier n’existe plus : l’exclusion ne sert à rien.".to_string())
            } else {
                (Classe::Ciblee, "Un dossier précis, exclu pour un programme ou un projet.".to_string())
            }
        }
    };
    let commandes = if classe == Classe::Ciblee {
        Vec::new()
    } else {
        montrees::retirer_exclusion(genre.parametre(), valeur.trim()).unwrap_or_default()
    };
    Ok(Exclusion { genre, valeur: valeur.trim().to_string(), classe, explication, commandes })
}

fn liste_textes(v: &Value, cle: &str) -> Vec<String> {
    powershell::liste(v.get(cle).cloned().unwrap_or(Value::Null))
        .iter()
        .filter_map(|x| x.as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string))
        .collect()
}

/// Les exclusions lues par l'aide, classées : les larges d'abord.
pub fn exclusions_depuis_json(v: &Value, env: Environnement<'_>) -> Result<Vec<Exclusion>, String> {
    if let Some(e) = texte(v, "erreur") {
        return Err(e);
    }
    let mut sortie = Vec::new();
    for (cle, genre) in [
        ("chemins", GenreExclusion::Chemin),
        ("extensions", GenreExclusion::Extension),
        ("processus", GenreExclusion::Processus),
        ("ip", GenreExclusion::Adresse),
    ] {
        for valeur in liste_textes(v, cle) {
            // Sans droits, Defender répond « N/A: Must be an administrator to view exclusions ».
            if valeur.starts_with("N/A") {
                return Err("Il faut les droits d’administrateur pour lire les exclusions.".into());
            }
            sortie.push(classer(genre, &valeur, env)?);
        }
    }
    sortie.sort_by(|a, b| a.classe.cmp(&b.classe).then(a.genre.cmp(&b.genre)).then_with(|| a.valeur.cmp(&b.valeur)));
    Ok(sortie)
}

/// Côté principal : lance l'aide élevée (invite UAC) et rend les exclusions classées.
pub fn lire_exclusions(exe: &Path, eleve: bool, env: Environnement<'_>) -> Result<Vec<Exclusion>, ErreurRapide> {
    let json = diagnostic::lancer_aide(exe, ARG_EXCLUSIONS, eleve)?;
    exclusions_depuis_json(&json, env).map_err(ErreurRapide::Aide)
}

/// Point d'entrée de l'aide (`clean-app.exe --exclusions-defender --canal …`).
pub fn servir(arguments: &[String]) -> i32 {
    diagnostic::servir_script(ARG_EXCLUSIONS, SCRIPT_EXCLUSIONS, arguments)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn env(nom: &str) -> Option<String> {
        match nom {
            "USERPROFILE" => Some(r"C:\Users\Utilisateur".into()),
            "APPDATA" => Some(r"C:\Users\Utilisateur\AppData\Roaming".into()),
            "LOCALAPPDATA" => Some(r"C:\Users\Utilisateur\AppData\Local".into()),
            "TEMP" => Some(r"C:\Users\Utilisateur\AppData\Local\Temp".into()),
            "SystemRoot" => Some(r"C:\Windows".into()),
            "ProgramData" => Some(r"C:\ProgramData".into()),
            "PUBLIC" => Some(r"C:\Users\Public".into()),
            _ => None,
        }
    }

    fn classe(genre: GenreExclusion, v: &str) -> Classe {
        classer(genre, v, &env).unwrap().classe
    }

    #[test]
    fn scripts_en_lecture_seule() {
        for script in [SCRIPT_ETAT, SCRIPT_EXCLUSIONS] {
            for verbe in powershell::VERBES_INTERDITS {
                assert!(!script.contains(verbe), "{verbe}");
            }
            assert!(!script.contains("MpPreference -") && !script.contains("Add-Mp"), "aucun réglage");
        }
    }

    #[test]
    fn exclusions_classees() {
        use GenreExclusion::*;
        for large in [
            r"C:\",
            "D:",
            r"C:\Users",
            r"C:\Users\Utilisateur",
            r"%USERPROFILE%\Downloads",
            r"C:\Users\Utilisateur\AppData\Local\Temp\",
            r"C:\Users\Utilisateur\AppData",
        ] {
            assert_eq!(classe(Chemin, large), Classe::Large, "{large}");
        }
        assert_eq!(classe(Chemin, r"C:\n-existe-pas\projet"), Classe::CheminAbsent);
        assert_eq!(classe(Chemin, r"C:\Windows\System32"), Classe::Ciblee);
        assert_eq!(classe(Extension, ".exe"), Classe::Large);
        assert_eq!(classe(Extension, "*.ps1"), Classe::Large);
        assert_eq!(classe(Extension, "vhdx"), Classe::Ciblee);
        assert_eq!(classe(Processus, "powershell.exe"), Classe::Large);
        assert_eq!(classe(Processus, r"C:\Windows\System32\cmd.exe"), Classe::Large);
        assert_eq!(classe(Processus, r"C:\Outils\compilateur.exe"), Classe::Ciblee);
        let e = classer(Chemin, r"C:\Users", &env).unwrap();
        assert_eq!(e.commandes, ["Remove-MpPreference -ExclusionPath 'C:\\Users'"]);
        assert!(classer(Chemin, r"C:\Windows\System32", &env).unwrap().commandes.is_empty());
    }

    #[test]
    fn json_de_l_aide() {
        let v = json!({"chemins": [r"C:\Windows\System32", r"C:\"], "extensions": "exe", "processus": [], "ip": null});
        let l = exclusions_depuis_json(&v, &env).unwrap();
        assert_eq!(l.len(), 3);
        assert_eq!(l[0].classe, Classe::Large);
        assert_eq!(l[2].classe, Classe::Ciblee);
        let refus = json!({"chemins": ["N/A: Must be an administrator to view exclusions"]});
        assert!(exclusions_depuis_json(&refus, &env).unwrap_err().contains("administrateur"));
        assert_eq!(exclusions_depuis_json(&json!({"erreur": "non"}), &env), Err("non".to_string()));
    }

    #[test]
    fn etat_lu() {
        let e = etat_depuis_json(&json!({"temps_reel": true, "antivirus": true, "mode": "Normal", "age_definitions": 1, "analyse": 1_700_000_000u64})).unwrap();
        assert_eq!(
            (e.temps_reel, e.mode, e.age_definitions, e.derniere_analyse),
            (true, Mode::Actif, Some(1), Some(1_700_000_000))
        );
        assert_eq!(etat_depuis_json(&json!({"mode": "Passive Mode"})).unwrap().mode, Mode::Passif);
        assert_eq!(etat_depuis_json(&json!({"mode": "", "antivirus": false})).unwrap().mode, Mode::Desactive);
    }

    /// Dans ce processus : sans droits (ce PC), une erreur en clair ; administrateur (intégration
    /// continue), la liste, peut-être vide. Rien n'est réglé.
    #[test]
    fn lecture_reelle_des_exclusions() {
        let annule = AtomicBool::new(false);
        let Ok(json) = powershell::lire(SCRIPT_EXCLUSIONS, Duration::from_secs(60), &annule) else { return };
        match exclusions_depuis_json(&json, &crate::catalogue::environnement_reel) {
            Ok(l) => assert!(l.iter().all(|e| !e.valeur.is_empty())),
            Err(e) => assert!(!e.is_empty()),
        }
        let _ = lire_etat();
    }

    #[test]
    fn arguments_stricts() {
        let canal = format!("clean-mft-{}", "a".repeat(32));
        let a = |v: &[&str]| {
            diagnostic::analyser_arguments_de(ARG_EXCLUSIONS, &v.iter().map(|s| s.to_string()).collect::<Vec<_>>())
        };
        assert_eq!(a(&[ARG_EXCLUSIONS, "--canal", &canal]), Ok(canal.clone()));
        assert!(a(&[diagnostic::ARG_DUREE, "--canal", &canal]).is_err());
        assert!(a(&[ARG_EXCLUSIONS, "--canal", &canal, "x"]).is_err());
    }
}
