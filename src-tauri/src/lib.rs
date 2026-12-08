//! Application Clean : la fenêtre Tauri branchée sur `clean-core`. Ici, rien d'autre que de la
//! colle : chaque commande appelle le [`service::Service`], testé sans fenêtre.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod mise_a_jour;
pub mod service;
pub mod systeme;
pub mod vue_bilan;
pub mod vue_demarrage;
pub mod vue_depots;
pub mod vue_disque;
pub mod vue_doublons;
pub mod vue_icones;
pub mod vue_mises_a_jour;
pub mod vue_programmes;
pub mod vue_rappel;
pub mod vue_reglages;
pub mod vue_securite;
pub mod vue_virtuels;
pub mod vue_vitesse;

use std::sync::Arc;

use tauri::{AppHandle, Emitter, State, WebviewWindow};

use clean_core::catalogue::{Catalogue, environnement_reel};
use clean_core::chemins::Interdits;
use clean_core::corbeille::{CorbeilleWindows, EtatCorbeille};
use clean_core::journal::Journal;
use clean_core::vitesse::Geste;

use mise_a_jour::NouvelleVersion;
use service::{
    ApercuVue, DemandeVidage, EntreeJournal, ErreurNettoyage, Espace, MesureSauvee, RapportVue, RegleVue, Service,
    dossier_donnees,
};
use vue_bilan::{BilanVue, SanteVue};
use vue_demarrage::DemarrageVue;
use vue_disque::{Cible, NiveauDisque, ResumeDisque, VolumeDisque};
use vue_doublons::{DoublonsVue, GrosFichier};
use vue_mises_a_jour::{LogicielsVue, ResumeMisesAJour};
use vue_programmes::{DesinstallationVue, ProgrammesVue, ResteVue};
use vue_reglages::{CorbeilleReglee, Liste, ReglagesVue};
use vue_virtuels::{CompactageVue, DockerVue, RapportCompactage, RapportDocker};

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

/// Prépare l'aperçu ; la progression arrive par l'événement `apercu-avancee` (spec 023).
/// `laisser` : laisse de côté ce que retiennent les programmes ouverts.
#[tauri::command]
async fn preparer(
    regles: Vec<String>,
    laisser: Option<bool>,
    app: AppHandle,
    etat: State<'_, Etat>,
) -> Result<ApercuVue, String> {
    a_part(&etat, move |s| {
        s.preparer_avec(&regles, laisser.unwrap_or(false), &|a| {
            let _ = app.emit("apercu-avancee", a);
        })
    })
    .await
}

/// Laisse de côté ce que retiennent les programmes ouverts, sans remesurer (spec 025).
#[tauri::command]
async fn laisser_de_cote(id: u64, etat: State<'_, Etat>) -> Result<ApercuVue, String> {
    a_part(&etat, move |s| s.laisser_de_cote(id)).await
}

#[tauri::command]
async fn reverifier_apercu(id: u64, etat: State<'_, Etat>) -> Result<ApercuVue, String> {
    a_part(&etat, move |s| s.reverifier(id)).await
}

/// Demande aux programmes qui bloquaient l'aperçu `id` de se fermer (ADR 0011).
#[tauri::command]
async fn fermer_bloquants(id: u64, etat: State<'_, Etat>) -> Result<clean_core::fermeture::Fermeture, String> {
    a_part(&etat, move |s| s.fermer_bloquants(id)).await
}

/// Exécute l'aperçu `id` ; l'avancement arrive par l'événement `avancement`.
#[tauri::command]
async fn executer(id: u64, app: AppHandle, etat: State<'_, Etat>) -> Result<RapportVue, ErreurNettoyage> {
    // L'erreur est typée (spec 031) : la fenêtre refait l'aperçu ou relance sans l'élément en cause.
    let service = Arc::clone(&etat.0);
    tauri::async_runtime::spawn_blocking(move || {
        service.executer(id, &|a| {
            let _ = app.emit("avancement", a);
        })
    })
    .await
    .map_err(|e| ErreurNettoyage::from(e.to_string()))?
}

#[tauri::command]
async fn journal(etat: State<'_, Etat>) -> Result<Vec<EntreeJournal>, String> {
    a_part(&etat, |s| Ok(s.journal())).await
}

#[tauri::command]
async fn demander_vidage(etat: State<'_, Etat>) -> Result<DemandeVidage, String> {
    a_part(&etat, |s| s.demander_vidage()).await
}

/// Vide la corbeille ; la progression arrive par l'événement `vidage-avancee` (spec 025).
#[tauri::command]
async fn vider_corbeille(jeton: u64, app: AppHandle, etat: State<'_, Etat>) -> Result<u64, String> {
    a_part(&etat, move |s| {
        s.vider_corbeille_avec(jeton, &|a| {
            let _ = app.emit("vidage-avancee", a);
        })
    })
    .await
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

#[tauri::command]
async fn volumes(etat: State<'_, Etat>) -> Result<Vec<VolumeDisque>, String> {
    a_part(&etat, |s| Ok(s.volumes_disque())).await
}

/// Scan rapide d'un volume (« C: ») par la MFT : l'invite UAC de Windows s'ouvre, l'aide élevée
/// ne fait que lire. `null` si l'invite est refusée. Le volume est revérifié par le cœur (liste
/// des volumes, NTFS) : la fenêtre ne donne jamais de chemin.
#[tauri::command]
async fn scan_rapide(volume: String, app: AppHandle, etat: State<'_, Etat>) -> Result<Option<ResumeDisque>, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    a_part(&etat, move |s| {
        s.scan_rapide(&volume, &exe, true, &|a| {
            let _ = app.emit("disque-avancee", a);
        })
    })
    .await
}

/// Parcourt tout un volume (« C: ») ; l'avancement arrive par l'événement `disque-avancee`.
#[tauri::command]
async fn scanner_disque(volume: String, app: AppHandle, etat: State<'_, Etat>) -> Result<ResumeDisque, String> {
    a_part(&etat, move |s| {
        s.scanner_disque(Cible::Volume(volume), &|a| {
            let _ = app.emit("disque-avancee", a);
        })
    })
    .await
}

#[tauri::command]
async fn annuler_disque(etat: State<'_, Etat>) -> Result<(), String> {
    etat.0.annuler_disque();
    Ok(())
}

#[tauri::command]
async fn niveau_disque(generation: u32, noeud: u32, etat: State<'_, Etat>) -> Result<NiveauDisque, String> {
    a_part(&etat, move |s| s.niveau_disque(generation, noeud)).await
}

/// Ouvre un emplacement du Nettoyage dans l'Explorateur (spec 028) ; un fichier (disque virtuel)
/// est montré sélectionné dans son dossier.
#[tauri::command]
async fn ouvrir_emplacement(regle: String, cle: String, etat: State<'_, Etat>) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let chemin = a_part(&etat, move |s| s.dossier_emplacement(&regle, &cle)).await?;
    let dossier = chemin.is_dir();
    let texte = chemin.display().to_string();
    let texte = texte.strip_prefix(r"\\?\").unwrap_or(&texte).replace('"', "");
    let argument = if dossier { format!("\"{texte}\"") } else { format!("/select,\"{texte}\"") };
    std::process::Command::new("explorer.exe").raw_arg(argument).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Écran Sécurité (spec 034) : les secrets en clair, jamais leur valeur.
#[tauri::command]
async fn chercher_secrets(etat: State<'_, Etat>) -> Result<vue_securite::SecretsVue, String> {
    a_part(&etat, |s| s.chercher_secrets()).await
}

#[tauri::command]
async fn annuler_secrets(etat: State<'_, Etat>) -> Result<(), String> {
    etat.0.annuler_secrets();
    Ok(())
}

#[tauri::command]
async fn etat_defender(etat: State<'_, Etat>) -> Result<vue_securite::DefenderVue, String> {
    a_part(&etat, |s| Ok(s.etat_defender())).await
}

/// Les exclusions de Defender par l'aide élevée (invite UAC) ; `None` : invite refusée.
#[tauri::command]
async fn lire_exclusions(etat: State<'_, Etat>) -> Result<Option<vue_securite::ExclusionsVue>, String> {
    a_part(&etat, |s| s.lire_exclusions()).await
}

#[tauri::command]
async fn ports(etat: State<'_, Etat>) -> Result<vue_securite::PortsVue, String> {
    a_part(&etat, |s| s.ports()).await
}

/// Montre le fichier d'une trouvaille ou l'exécutable d'une écoute, sélectionné dans l'Explorateur.
#[tauri::command]
async fn ouvrir_dossier_securite(cle: String, etat: State<'_, Etat>) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let chemin = a_part(&etat, move |s| s.fichier_securite(&cle)).await?;
    let texte = chemin.display().to_string();
    let texte = texte.strip_prefix(r"\\?\").unwrap_or(&texte).replace('"', "");
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{texte}\""))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Les inscriptions du Centre de sécurité de Windows et les orphelines (spec 029), lecture seule.
#[tauri::command]
async fn inscriptions_securite(etat: State<'_, Etat>) -> Result<Vec<crate::vue_programmes::InscriptionVue>, String> {
    a_part(&etat, |s| Ok(s.inscriptions_securite())).await
}

/// Ouvre le dossier d'un programme dans l'Explorateur (spec 023).
#[tauri::command]
async fn ouvrir_dossier_programme(id: String, etat: State<'_, Etat>) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let chemin = a_part(&etat, move |s| s.dossier_programme(&id)).await?;
    let texte = chemin.display().to_string();
    let texte = texte.strip_prefix(r"\\?\").unwrap_or(&texte).replace('"', "");
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("\"{texte}\""))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Montre un élément de l'arbre dans l'Explorateur, sélectionné.
#[tauri::command]
async fn ouvrir_explorateur(generation: u32, noeud: u32, etat: State<'_, Etat>) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let chemin = a_part(&etat, move |s| s.chemin_disque(generation, noeud)).await?;
    let texte = chemin.display().to_string();
    let texte = texte.strip_prefix(r"\\?\").unwrap_or(&texte).replace('"', "");
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{texte}\""))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn reglages(etat: State<'_, Etat>) -> Result<ReglagesVue, String> {
    a_part(&etat, |s| Ok(s.reglages())).await
}

/// Ouvre le sélecteur de dossiers de Windows devant la fenêtre ; vrai si un dossier a été ajouté.
#[tauri::command]
async fn ajouter_dossier(liste: Liste, fenetre: WebviewWindow, etat: State<'_, Etat>) -> Result<bool, String> {
    let parent = fenetre.hwnd().ok().map(|h| h.0 as isize);
    a_part(&etat, move |s| s.ajouter_dossier(liste, parent)).await
}

#[tauri::command]
async fn retirer_dossier(liste: Liste, index: u32, etat: State<'_, Etat>) -> Result<(), String> {
    a_part(&etat, move |s| s.retirer_dossier(liste, index)).await
}

#[tauri::command]
async fn regler_delai(jours: u32, etat: State<'_, Etat>) -> Result<(), String> {
    a_part(&etat, move |s| s.regler_delai(jours)).await
}

#[tauri::command]
async fn regler_conservation(jours: u32, etat: State<'_, Etat>) -> Result<(), String> {
    a_part(&etat, move |s| s.regler_conservation(jours)).await
}

#[tauri::command]
async fn regler_scan_ouverture(actif: bool, etat: State<'_, Etat>) -> Result<(), String> {
    a_part(&etat, move |s| s.regler_scan_ouverture(actif)).await
}

/// Active ou désactive le rappel du disque plein : crée ou retire la tâche planifiée de l'utilisateur.
#[tauri::command]
async fn regler_rappel(actif: bool, etat: State<'_, Etat>) -> Result<(), String> {
    a_part(&etat, move |s| s.regler_rappel(actif)).await
}

#[tauri::command]
async fn agrandir_corbeille(go: u32, etat: State<'_, Etat>) -> Result<CorbeilleReglee, String> {
    a_part(&etat, move |s| s.agrandir_corbeille(go)).await
}

/// Aperçu du compactage d'un disque virtuel (`wsl:{GUID}` ou `docker`, jamais un chemin).
/// N'arrête rien.
#[tauri::command]
async fn preparer_compactage(disque: String, etat: State<'_, Etat>) -> Result<CompactageVue, String> {
    a_part(&etat, move |s| s.preparer_compactage(&disque)).await
}

/// Compacte le disque de l'aperçu `id` ; chaque étape arrive par l'événement `compactage`.
#[tauri::command]
async fn compacter(id: u64, app: AppHandle, etat: State<'_, Etat>) -> Result<RapportCompactage, String> {
    a_part(&etat, move |s| {
        s.compacter(id, &|e| {
            let _ = app.emit("compactage", e);
        })
    })
    .await
}

#[tauri::command]
async fn preparer_docker(etat: State<'_, Etat>) -> Result<DockerVue, String> {
    a_part(&etat, |s| s.preparer_docker()).await
}

/// Retire ce que Docker n'utilise plus (définitif, jamais les volumes), pour l'aperçu `id`.
#[tauri::command]
async fn nettoyer_docker(id: u64, etat: State<'_, Etat>) -> Result<RapportDocker, String> {
    a_part(&etat, move |s| s.nettoyer_docker(id)).await
}

/// Cherche les doublons de plus de 100 Mo dans l'arbre `generation` ; l'avancement arrive par
/// l'événement `doublons-avancee`. Lecture seule, à faible priorité.
#[tauri::command]
async fn chercher_doublons(generation: u32, app: AppHandle, etat: State<'_, Etat>) -> Result<DoublonsVue, String> {
    a_part(&etat, move |s| {
        s.chercher_doublons(generation, clean_core::doublons::SEUIL, &|a| {
            let _ = app.emit("doublons-avancee", a);
        })
    })
    .await
}

#[tauri::command]
async fn annuler_doublons(etat: State<'_, Etat>) -> Result<(), String> {
    etat.0.annuler_doublons();
    Ok(())
}

/// Aperçu de la mise à la corbeille des copies cochées (clés opaques de la dernière recherche).
#[tauri::command]
async fn preparer_doublons(copies: Vec<String>, etat: State<'_, Etat>) -> Result<ApercuVue, String> {
    a_part(&etat, move |s| s.preparer_doublons(&copies)).await
}

#[tauri::command]
async fn gros_fichiers(generation: u32, nombre: u32, etat: State<'_, Etat>) -> Result<Vec<GrosFichier>, String> {
    a_part(&etat, move |s| s.gros_fichiers(generation, nombre)).await
}

// ---------------------------------------------------------------------------------------------
// Entretien du PC (specs 010 à 014)
// ---------------------------------------------------------------------------------------------

#[tauri::command]
async fn bilan(etat: State<'_, Etat>) -> Result<BilanVue, String> {
    a_part(&etat, |s| Ok(s.bilan())).await
}

#[tauri::command]
async fn sante_disques(etat: State<'_, Etat>) -> Result<Vec<SanteVue>, String> {
    a_part(&etat, |s| s.sante_disques()).await
}

#[tauri::command]
async fn programmes(etat: State<'_, Etat>) -> Result<ProgrammesVue, String> {
    a_part(&etat, |s| Ok(s.programmes())).await
}

/// Mesure le dossier de chaque programme ; chaque taille arrive par l'événement `programme-taille`.
#[tauri::command]
async fn mesurer_programmes(app: AppHandle, etat: State<'_, Etat>) -> Result<(), String> {
    a_part(&etat, move |s| {
        s.mesurer_programmes(&|t| {
            let _ = app.emit("programme-taille", t);
        })
    })
    .await
}

/// Lance l'assistant de l'éditeur (visible) ; une adresse de lanceur de jeux est ouverte par le Shell.
#[tauri::command]
async fn desinstaller_programme(id: String, etat: State<'_, Etat>) -> Result<DesinstallationVue, String> {
    let resultat = a_part(&etat, move |s| s.desinstaller_programme(&id)).await?;
    if let clean_core::programmes::Lancement::Adresse { adresse } = &resultat.lancement {
        std::process::Command::new("explorer.exe").arg(adresse).spawn().map_err(|e| e.to_string())?;
    }
    Ok(resultat)
}

#[tauri::command]
async fn verifier_programme(id: String, etat: State<'_, Etat>) -> Result<bool, String> {
    a_part(&etat, move |s| s.verifier_programme(&id)).await
}

#[tauri::command]
async fn restes_programme(id: String, etat: State<'_, Etat>) -> Result<Vec<ResteVue>, String> {
    a_part(&etat, move |s| s.restes_programme(&id)).await
}

#[tauri::command]
async fn preparer_restes(id: String, cles: Vec<String>, etat: State<'_, Etat>) -> Result<ApercuVue, String> {
    a_part(&etat, move |s| s.preparer_restes(&id, &cles)).await
}

/// Icônes des programmes, par clés opaques (spec 018) ; `None` pour une clé inconnue.
#[tauri::command]
async fn icones(cles: Vec<String>, etat: State<'_, Etat>) -> Result<Vec<Option<String>>, String> {
    a_part(&etat, move |s| Ok(s.icones(&cles))).await
}

#[tauri::command]
async fn demarrage(etat: State<'_, Etat>) -> Result<DemarrageVue, String> {
    a_part(&etat, |s| s.demarrage()).await
}

#[tauri::command]
async fn regler_demarrage(
    id: String,
    activer: bool,
    etat: State<'_, Etat>,
) -> Result<clean_core::demarrage::Etat, String> {
    a_part(&etat, move |s| s.regler_demarrage(&id, activer)).await
}

#[tauri::command]
async fn regler_demarrage_eleve(
    ids: Vec<String>,
    activer: bool,
    etat: State<'_, Etat>,
) -> Result<vue_demarrage::LotVue, String> {
    a_part(&etat, move |s| s.regler_demarrage_eleve(&ids, activer)).await
}

#[tauri::command]
async fn lot_demarrage(activer: bool, etat: State<'_, Etat>) -> Result<vue_demarrage::LotVue, String> {
    a_part(&etat, move |s| s.lot_demarrage(activer)).await
}

#[tauri::command]
async fn depots(etat: State<'_, Etat>) -> Result<vue_depots::DepotsVue, String> {
    a_part(&etat, |s| Ok(s.depots())).await
}

#[tauri::command]
async fn nettoyer_depots(cles: Vec<String>, etat: State<'_, Etat>) -> Result<vue_depots::ResultatDepots, String> {
    a_part(&etat, move |s| s.nettoyer_depots(&cles)).await
}

#[tauri::command]
async fn remettre_branche(cle: String, etat: State<'_, Etat>) -> Result<String, String> {
    a_part(&etat, move |s| s.remettre_branche(&cle)).await
}

#[tauri::command]
async fn retirer_demarrage(id: String, etat: State<'_, Etat>) -> Result<String, String> {
    a_part(&etat, move |s| s.retirer_demarrage(&id)).await
}

#[tauri::command]
async fn remettre_demarrage(id: String, etat: State<'_, Etat>) -> Result<String, String> {
    a_part(&etat, move |s| s.remettre_demarrage(&id)).await
}

#[tauri::command]
async fn chercher_logiciels(accepter_sources: bool, etat: State<'_, Etat>) -> Result<LogicielsVue, String> {
    a_part(&etat, move |s| s.chercher_logiciels(accepter_sources)).await
}

#[tauri::command]
async fn annuler_logiciels(etat: State<'_, Etat>) -> Result<(), String> {
    etat.0.annuler_logiciels();
    Ok(())
}

#[tauri::command]
async fn ne_plus_proposer(id: String, oui: bool, etat: State<'_, Etat>) -> Result<(), String> {
    a_part(&etat, move |s| s.ne_plus_proposer(&id, oui)).await
}

/// Met à jour une à une ; chaque étape arrive par l'événement `mise-a-jour-etape`.
#[tauri::command]
async fn mettre_a_jour_logiciels(
    ids: Vec<String>,
    accepter_licences: bool,
    app: AppHandle,
    etat: State<'_, Etat>,
) -> Result<ResumeMisesAJour, String> {
    a_part(&etat, move |s| {
        s.mettre_a_jour_logiciels(&ids, accepter_licences, &|e| {
            let _ = app.emit("mise-a-jour-etape", e);
        })
    })
    .await
}

#[tauri::command]
async fn arreter_mises_a_jour(etat: State<'_, Etat>) -> Result<(), String> {
    etat.0.arreter_mises_a_jour();
    Ok(())
}

#[tauri::command]
async fn chercher_pilotes(etat: State<'_, Etat>) -> Result<clean_core::pilotes::Recherche, String> {
    a_part(&etat, |s| s.chercher_pilotes()).await
}

#[tauri::command]
async fn annuler_pilotes(etat: State<'_, Etat>) -> Result<(), String> {
    etat.0.annuler_pilotes();
    Ok(())
}

/// L'écran « Vitesse » : mesure en lecture seule (spec 015).
#[tauri::command]
async fn mesurer_vitesse(processus: bool, etat: State<'_, Etat>) -> Result<vue_vitesse::VitesseVue, String> {
    a_part(&etat, move |s| s.vitesse(processus)).await
}

#[tauri::command]
async fn annuler_vitesse(etat: State<'_, Etat>) -> Result<(), String> {
    etat.0.annuler_vitesse();
    Ok(())
}

/// Un geste de l'écran « Vitesse » (spec 020, ADR 0010) : la fenêtre n'en donne que le nom, et le
/// service ne fait que ceux que la dernière mesure propose.
#[tauri::command]
async fn faire_geste_vitesse(geste: Geste, etat: State<'_, Etat>) -> Result<String, String> {
    a_part(&etat, move |s| s.faire_geste(geste)).await
}

/// La durée des derniers démarrages (spec 020, ADR 0009), par l'invite UAC.
#[tauri::command]
async fn lire_duree_demarrage(etat: State<'_, Etat>) -> Result<Option<clean_core::diagnostic::DureeDemarrage>, String> {
    a_part(&etat, |s| s.duree_demarrage()).await
}

/// Ouvre un outil de Windows de la liste fermée du cœur : la fenêtre ne donne qu'un nom.
#[tauri::command]
async fn ouvrir_outil(outil: String) -> Result<(), String> {
    let l = clean_core::outils::lancement(&outil).ok_or("Outil inconnu.")?;
    std::process::Command::new(&l.programme).args(&l.arguments).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Mises à jour de Clean (spec 024) : à l'ouverture, seulement si vous l'avez accepté ;
/// « Vérifier maintenant » (`ouverture: false`) à votre clic.
#[tauri::command]
async fn verifier_mise_a_jour_clean(
    ouverture: bool,
    app: AppHandle,
    etat: State<'_, Etat>,
) -> Result<Option<NouvelleVersion>, String> {
    if ouverture && !etat.0.verification_permise_a_l_ouverture() {
        return Ok(None);
    }
    mise_a_jour::verifier(&app).await
}

/// Installe la version trouvée par la dernière vérification, puis relance Clean.
#[tauri::command]
async fn installer_mise_a_jour_clean(app: AppHandle) -> Result<(), String> {
    mise_a_jour::installer(&app).await
}

/// Version portable : la page de la dernière version, dans le navigateur (adresse fixe).
#[tauri::command]
async fn ouvrir_page_version() -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(mise_a_jour::PAGE_VERSION)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn regler_verif_maj_clean(actif: bool, etat: State<'_, Etat>) -> Result<(), String> {
    a_part(&etat, move |s| s.regler_verif_maj_clean(actif)).await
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
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(mise_a_jour::EnAttente::default())
        .manage(Etat(Arc::new(service)))
        .invoke_handler(tauri::generate_handler![
            catalogue,
            derniere_mesure,
            mesurer,
            espace,
            etat_corbeille,
            preparer,
            fermer_bloquants,
            laisser_de_cote,
            reverifier_apercu,
            ouvrir_dossier_programme,
            executer,
            journal,
            demander_vidage,
            vider_corbeille,
            ouvrir_corbeille,
            ouvrir_lien,
            ouvrir_emplacement,
            inscriptions_securite,
            volumes,
            scanner_disque,
            scan_rapide,
            annuler_disque,
            niveau_disque,
            ouvrir_explorateur,
            reglages,
            ajouter_dossier,
            retirer_dossier,
            regler_delai,
            regler_conservation,
            regler_scan_ouverture,
            regler_rappel,
            agrandir_corbeille,
            preparer_compactage,
            compacter,
            preparer_docker,
            nettoyer_docker,
            chercher_doublons,
            annuler_doublons,
            preparer_doublons,
            gros_fichiers,
            bilan,
            sante_disques,
            programmes,
            mesurer_programmes,
            desinstaller_programme,
            verifier_programme,
            restes_programme,
            preparer_restes,
            demarrage,
            icones,
            regler_demarrage,
            regler_demarrage_eleve,
            lot_demarrage,
            retirer_demarrage,
            depots,
            nettoyer_depots,
            remettre_branche,
            remettre_demarrage,
            chercher_logiciels,
            annuler_logiciels,
            ne_plus_proposer,
            mettre_a_jour_logiciels,
            arreter_mises_a_jour,
            chercher_pilotes,
            annuler_pilotes,
            mesurer_vitesse,
            annuler_vitesse,
            faire_geste_vitesse,
            lire_duree_demarrage,
            chercher_secrets,
            annuler_secrets,
            etat_defender,
            lire_exclusions,
            ports,
            ouvrir_dossier_securite,
            ouvrir_outil,
            verifier_mise_a_jour_clean,
            installer_mise_a_jour_clean,
            ouvrir_page_version,
            regler_verif_maj_clean
        ])
        .run(tauri::generate_context!());
    if let Err(e) = resultat {
        eprintln!("Clean s’est arrêté : {e}");
        std::process::exit(1);
    }
}
