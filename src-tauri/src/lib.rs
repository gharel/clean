//! Application Clean : la fenêtre Tauri branchée sur `clean-core`. Ici, rien d'autre que de la
//! colle : chaque commande appelle le [`service::Service`], testé sans fenêtre.

#![forbid(unsafe_code)]

pub mod service;

use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use clean_core::catalogue::{Catalogue, environnement_reel};
use clean_core::chemins::Interdits;
use clean_core::corbeille::{CorbeilleWindows, EtatCorbeille};
use clean_core::journal::Journal;

use service::{
    ApercuVue, DemandeVidage, EntreeJournal, Espace, MesureSauvee, RapportVue, RegleVue, Service, dossier_donnees,
};

struct Etat(Arc<Service>);

/// Lance une tâche bloquante hors du fil de la fenêtre.
async fn a_part<T: Send + 'static>(
    service: &State<'_, Etat>,
    tache: impl FnOnce(&Service) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let service = Arc::clone(&service.0);
    tauri::async_runtime::spawn_blocking(move || tache(&service)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn catalogue(etat: State<'_, Etat>) -> Result<Vec<RegleVue>, String> {
    Ok(etat.0.catalogue())
}

#[tauri::command]
async fn derniere_mesure(etat: State<'_, Etat>) -> Result<Option<MesureSauvee>, String> {
    a_part(&etat, |s| Ok(s.derniere_mesure())).await
}

/// Mesure le catalogue ; chaque règle arrive par l'événement `mesure-ligne`.
#[tauri::command]
async fn mesurer(app: AppHandle, etat: State<'_, Etat>) -> Result<MesureSauvee, String> {
    a_part(&etat, move |s| {
        s.mesurer(&|ligne| {
            let _ = app.emit("mesure-ligne", ligne);
        })
    })
    .await
}

#[tauri::command]
async fn espace(etat: State<'_, Etat>) -> Result<Espace, String> {
    a_part(&etat, |s| s.espace()).await
}

#[tauri::command]
async fn etat_corbeille(etat: State<'_, Etat>) -> Result<EtatCorbeille, String> {
    a_part(&etat, |s| s.etat_corbeille()).await
}

#[tauri::command]
async fn preparer(regles: Vec<String>, etat: State<'_, Etat>) -> Result<ApercuVue, String> {
    a_part(&etat, move |s| s.preparer(&regles)).await
}

/// Exécute l'aperçu `id` ; l'avancement arrive par l'événement `avancement`.
#[tauri::command]
async fn executer(id: u64, app: AppHandle, etat: State<'_, Etat>) -> Result<RapportVue, String> {
    a_part(&etat, move |s| {
        s.executer(id, &|a| {
            let _ = app.emit("avancement", a);
        })
    })
    .await
}

#[tauri::command]
async fn journal(etat: State<'_, Etat>) -> Result<Vec<EntreeJournal>, String> {
    a_part(&etat, |s| Ok(s.journal())).await
}

#[tauri::command]
async fn demander_vidage(etat: State<'_, Etat>) -> Result<DemandeVidage, String> {
    a_part(&etat, |s| s.demander_vidage()).await
}

#[tauri::command]
async fn vider_corbeille(jeton: u64, etat: State<'_, Etat>) -> Result<u64, String> {
    a_part(&etat, move |s| s.vider_corbeille(jeton)).await
}

/// Ouvre la corbeille de Windows dans l'Explorateur (pour restaurer).
#[tauri::command]
async fn ouvrir_corbeille() -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg("shell:RecycleBinFolder")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Ouvre l'outil d'une règle ou d'un emplacement (lanceur de jeux, réglages de Windows). Le lien
/// vient du catalogue, revérifié par le service : la fenêtre ne donne que des identifiants.
#[tauri::command]
async fn ouvrir_lien(regle: String, cle: Option<String>, etat: State<'_, Etat>) -> Result<(), String> {
    let lien = a_part(&etat, move |s| s.lien(&regle, cle.as_deref())).await?;
    std::process::Command::new("explorer.exe").arg(lien).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn service() -> Result<Service, String> {
    let interdits = Interdits::du_systeme();
    let catalogue = Catalogue::integre(&interdits).map_err(|e| e.to_string())?;
    let donnees = dossier_donnees().map_err(|e| e.to_string())?;
    let volume = format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()));
    Ok(Service::nouveau(
        interdits,
        catalogue,
        Box::new(environnement_reel),
        Box::new(CorbeilleWindows),
        Journal { chemin: donnees.join("journal.jsonl") },
        donnees.join("derniere-mesure.json"),
        volume,
    ))
}

/// Démarre l'application.
pub fn lancer() {
    let service = match service() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Clean ne peut pas démarrer : {e}");
            std::process::exit(1);
        }
    };
    let resultat = tauri::Builder::default()
        .manage(Etat(Arc::new(service)))
        .invoke_handler(tauri::generate_handler![
            catalogue,
            derniere_mesure,
            mesurer,
            espace,
            etat_corbeille,
            preparer,
            executer,
            journal,
            demander_vidage,
            vider_corbeille,
            ouvrir_corbeille,
            ouvrir_lien
        ])
        .run(tauri::generate_context!());
    if let Err(e) = resultat {
        eprintln!("Clean s’est arrêté : {e}");
        std::process::exit(1);
    }
}
