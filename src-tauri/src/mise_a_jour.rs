//! Mise à jour de Clean par GitHub, avec votre accord (spec 024, ADR 0012).
//!
//! Le greffon officiel de Tauri lit le manifeste de la dernière Release publiée, à l'adresse fixée
//! dans `tauri.conf.json`, et vérifie la signature de l'installateur avec la clé publique livrée.
//! La fenêtre n'a aucune permission du greffon : elle demande « vérifier » puis « installer la
//! version vérifiée », jamais une adresse ni un fichier.

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

/// La page de la dernière version, ouverte par la version portable.
pub const PAGE_VERSION: &str = "https://github.com/gharel/clean/releases/latest";
const DELAI: Duration = Duration::from_secs(15);

/// La version trouvée par la dernière vérification, seule installable.
#[derive(Default)]
pub struct EnAttente(pub Mutex<Option<Update>>);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NouvelleVersion {
    pub version: String,
    pub actuelle: String,
    /// Les nouveautés, telles que le CHANGELOG les écrit (Markdown simple).
    pub notes: String,
    /// `false` pour la version portable : Clean ouvre alors la page de la version.
    pub installable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AvanceeMiseAJour {
    pub recu: u64,
    pub total: Option<u64>,
}

/// Clean est-il installé (et non lancé depuis l'exécutable portable) ? L'installateur pose
/// `uninstall.exe` à côté de l'exécutable.
pub fn installe_dans(dossier: &Path) -> bool {
    dossier.join("uninstall.exe").is_file()
}

pub fn installe() -> bool {
    std::env::current_exe().ok().and_then(|e| e.parent().map(installe_dans)).unwrap_or(false)
}

/// Demande à GitHub s'il existe une version plus récente, et la garde pour l'installer.
pub async fn verifier(app: &AppHandle) -> Result<Option<NouvelleVersion>, String> {
    let trouvee = app
        .updater_builder()
        .timeout(DELAI)
        .build()
        .map_err(|e| format!("Vérification impossible : {e}."))?
        .check()
        .await
        .map_err(|e| format!("Vérification impossible : {e}."))?;
    let vue = trouvee.as_ref().map(|u| NouvelleVersion {
        version: u.version.clone(),
        actuelle: u.current_version.clone(),
        notes: u.body.clone().unwrap_or_default(),
        installable: installe(),
    });
    if let Ok(mut garde) = app.state::<EnAttente>().0.lock() {
        *garde = trouvee;
    }
    Ok(vue)
}

/// Télécharge la version vérifiée, vérifie sa signature, lance l'installateur (mode passif) et
/// relance Clean. L'avancée arrive par l'événement `maj-clean-avancee`.
pub async fn installer(app: &AppHandle) -> Result<(), String> {
    if !installe() {
        return Err(
            "Cette copie de Clean est la version portable : téléchargez la nouvelle version depuis sa page.".into()
        );
    }
    let maj = app
        .state::<EnAttente>()
        .0
        .lock()
        .map_err(|_| "Mise à jour indisponible.".to_string())?
        .take()
        .ok_or("Aucune nouvelle version vérifiée : vérifiez d'abord.")?;
    let mut recu = 0u64;
    let mut dernier = Instant::now() - Duration::from_secs(1);
    let emetteur = app.clone();
    maj.download_and_install(
        move |morceau, total| {
            recu += morceau as u64;
            if dernier.elapsed() >= Duration::from_millis(150) || total == Some(recu) {
                dernier = Instant::now();
                let _ = emetteur.emit("maj-clean-avancee", AvanceeMiseAJour { recu, total });
            }
        },
        || {},
    )
    .await
    .map_err(|e| format!("Mise à jour non installée : {e}."))?;
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_sans_desinstallateur() {
        let d = std::env::temp_dir().join(format!("clean-essai-maj-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(!installe_dans(&d));
        std::fs::write(d.join("uninstall.exe"), b"").unwrap();
        assert!(installe_dans(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn adresse_et_cle_fixees_dans_la_configuration() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tauri.conf.json"))).unwrap();
        let maj = &conf["plugins"]["updater"];
        assert_eq!(
            maj["endpoints"],
            serde_json::json!(["https://github.com/gharel/clean/releases/latest/download/latest.json"])
        );
        assert!(maj["pubkey"].as_str().is_some_and(|c| c.len() > 100));
        assert_eq!(conf["bundle"]["createUpdaterArtifacts"], true);
        // La fenêtre n'a aucune permission du greffon.
        let droits = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/capabilities/principale.json"));
        assert!(!droits.contains("updater"));
    }
}
