//! Notification de Windows du rappel (spec 009), et décalage de l'heure locale.

use std::sync::mpsc;
use std::time::Duration;

use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO, MessageBoxW};
use windows::core::{HSTRING, PCWSTR};

use super::large;

fn echapper(texte: &str) -> String {
    texte.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Montre la notification ; `Ok(vrai)` si elle est cliquée avant `attente`, `Err` si Windows la
/// refuse (application sans raccourci du menu Démarrer, notifications impossibles).
fn toast(application: &str, titre: &str, texte: &str, attente: Duration) -> windows::core::Result<bool> {
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
        echapper(titre),
        echapper(texte)
    )))?;
    let notification = ToastNotification::CreateToastNotification(&xml)?;
    let (envoi, reception) = mpsc::channel::<Option<bool>>();
    let e = envoi.clone();
    notification.Activated(&TypedEventHandler::new(move |_, _| {
        let _ = e.send(Some(true));
        Ok(())
    }))?;
    let e = envoi.clone();
    notification.Dismissed(&TypedEventHandler::new(move |_, _| {
        let _ = e.send(Some(false));
        Ok(())
    }))?;
    notification.Failed(&TypedEventHandler::new(move |_, _| {
        let _ = envoi.send(None);
        Ok(())
    }))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(application))?.Show(&notification)?;
    match reception.recv_timeout(attente) {
        Ok(Some(clic)) => Ok(clic),
        Ok(None) => Err(E_FAIL.into()),
        // Restée affichée (ou rangée dans le centre de notifications) : on ne l'attend plus.
        Err(_) => Ok(false),
    }
}

/// Notification de Windows, ou boîte de message si Windows la refuse ; vrai si l'utilisateur
/// demande d'ouvrir Clean.
pub(crate) fn montrer(application: &str, titre: &str, texte: &str, attente: Duration) -> bool {
    // SÛRETÉ : initialise COM pour ce fil ; défait plus bas seulement s'il a été fait ici.
    let init = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let resultat = toast(application, titre, texte, attente);
    if init.is_ok() {
        // SÛRETÉ : appariement avec l'initialisation réussie ci-dessus ; la notification et ses
        // gestionnaires ont été libérés à la sortie de `toast`.
        unsafe { CoUninitialize() };
    }
    match resultat {
        Ok(clic) => clic,
        Err(_) => {
            let corps = large(format!("{texte}\n\nOuvrir Clean maintenant ?").as_ref());
            let titre = large(titre.as_ref());
            // SÛRETÉ : chaînes terminées par zéro, vivantes pendant l'appel (bloquant), sans fenêtre parente.
            let reponse = unsafe {
                MessageBoxW(
                    None,
                    PCWSTR(corps.as_ptr()),
                    PCWSTR(titre.as_ptr()),
                    MB_YESNO | MB_ICONWARNING | MB_SETFOREGROUND,
                )
            };
            reponse == IDYES
        }
    }
}

/// Minutes à ajouter à l'UTC pour obtenir l'heure locale (heure d'été comprise).
pub(crate) fn decalage_local() -> i64 {
    let mut zone = TIME_ZONE_INFORMATION::default();
    // SÛRETÉ : `zone` est une structure possédée ici, remplie par Windows.
    let id = unsafe { GetTimeZoneInformation(&raw mut zone) };
    let biais = i64::from(zone.Bias)
        + match id {
            1 => i64::from(zone.StandardBias),
            2 => i64::from(zone.DaylightBias),
            _ => 0,
        };
    if id == u32::MAX { 0 } else { -biais }
}
