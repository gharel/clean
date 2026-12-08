//! Lectures par un script PowerShell **constant**, écrit dans le cœur (specs 011, 013 et 014).
//!
//! Certaines informations de Windows ne s'obtiennent simplement que par ses objets d'administration
//! (WMI, Planificateur de tâches, agent Windows Update). Plutôt que des centaines de lignes de COM
//! `unsafe`, Clean lance `powershell.exe` (celui de `System32`, jamais un autre trouvé dans le
//! `PATH`) avec un script figé, passé par `-EncodedCommand`. Aucun texte venu de la fenêtre n'y
//! entre jamais. Le script écrit du JSON en UTF-8, que le cœur relit avec `serde_json`.
//!
//! Ces scripts **lisent seulement** ; un test vérifie qu'aucun ne contient de verbe qui écrit.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::commande;

/// En-tête de chaque script : erreurs arrêtantes, sortie en UTF-8, pas de barre de progression.
const PREAMBULE: &str = "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false); ";

/// Verbes interdits dans un script de lecture.
pub const VERBES_INTERDITS: [&str; 20] = [
    "Set-",
    "Remove-",
    "New-Item",
    "Install-",
    "Uninstall-",
    "Disable-",
    "Enable-",
    "Register-",
    "Unregister-",
    "Start-Process",
    "Stop-",
    "Restart-",
    "CreateUpdateInstaller",
    "CreateUpdateDownloader",
    ".Install(",
    ".Download(",
    "Invoke-Expression",
    // Spec 015 : rien qui règle l'alimentation ni n'optimise un disque.
    "powercfg",
    "Optimize-",
    "defrag.exe",
];

#[derive(Debug, thiserror::Error)]
pub enum ErreurScript {
    #[error("PowerShell ne répond pas")]
    Delai,
    #[error("lecture annulée")]
    Annulee,
    #[error("{0}")]
    Echec(String),
}

pub(crate) fn base64(octets: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut sortie = String::with_capacity(octets.len().div_ceil(3) * 4);
    for bloc in octets.chunks(3) {
        let n = (u32::from(bloc[0]) << 16)
            | (u32::from(*bloc.get(1).unwrap_or(&0)) << 8)
            | u32::from(*bloc.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= bloc.len() {
                sortie.push(TABLE[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                sortie.push('=');
            }
        }
    }
    sortie
}

/// Le script tel qu'il part : préambule, puis le corps, encodé en UTF-16LE puis en base64.
pub fn encoder(corps: &str) -> String {
    let texte = format!("{PREAMBULE}{corps}");
    let octets: Vec<u8> = texte.encode_utf16().flat_map(u16::to_le_bytes).collect();
    base64(&octets)
}

/// `%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`.
pub fn exe() -> PathBuf {
    let racine = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    racine.join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
}

/// Lance un script de lecture et rend sa sortie JSON.
pub fn lire(corps: &str, delai: Duration, annule: &AtomicBool) -> Result<serde_json::Value, ErreurScript> {
    let arguments: Vec<String> =
        vec!["-NoProfile".into(), "-NonInteractive".into(), "-EncodedCommand".into(), encoder(corps)];
    let sortie = commande::executer(&exe(), &arguments, delai, annule).map_err(|e| match e.kind() {
        std::io::ErrorKind::TimedOut => ErreurScript::Delai,
        std::io::ErrorKind::Interrupted => ErreurScript::Annulee,
        _ => ErreurScript::Echec(e.to_string()),
    })?;
    let texte = commande::texte(&sortie.sortie);
    if sortie.code != Some(0) {
        let erreur = commande::texte(&sortie.erreur);
        let premiere = erreur.lines().find(|l| !l.trim().is_empty()).unwrap_or("erreur inconnue").trim();
        return Err(ErreurScript::Echec(premiere.to_string()));
    }
    let texte = texte.trim();
    if texte.is_empty() {
        return Ok(serde_json::Value::Array(Vec::new()));
    }
    serde_json::from_str(texte).map_err(|e| ErreurScript::Echec(format!("réponse illisible : {e}")))
}

/// Une valeur JSON vue comme une liste (PowerShell rend un objet seul quand il n'y en a qu'un).
pub fn liste(valeur: serde_json::Value) -> Vec<serde_json::Value> {
    match valeur {
        serde_json::Value::Array(v) => v,
        serde_json::Value::Null => Vec::new(),
        autre => vec![autre],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_connu() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn script_reel_en_lecture_seule() {
        let annule = AtomicBool::new(false);
        let v = lire("ConvertTo-Json -InputObject @(@{ a = 'é' ; b = 2 }) -Compress", Duration::from_secs(60), &annule)
            .unwrap();
        let l = liste(v);
        assert_eq!(l[0]["a"], "é");
        assert_eq!(l[0]["b"], 2);
        assert!(matches!(lire("throw 'non'", Duration::from_secs(60), &annule), Err(ErreurScript::Echec(_))));
    }
}
