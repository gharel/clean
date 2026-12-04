//! Plans d'alimentation (spec 020) : lire le plan actif et deux de ses réglages sur secteur, et,
//! au clic seulement (lot E, ADR 0010), activer un plan livré avec Windows. Aucune écriture de
//! réglage : `PowerSetActiveScheme` ne fait que choisir le plan actif, comme le Panneau de
//! configuration, et se défait de la même façon.

use std::io;

use windows::Win32::Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree};
use windows::Win32::System::Power::{PowerGetActiveScheme, PowerReadACValueIndex, PowerSetActiveScheme};
use windows::core::GUID;

/// Le plan actif, s'il se lit.
pub(crate) fn plan_actif() -> Option<GUID> {
    let mut plan: *mut GUID = std::ptr::null_mut();
    // SÛRETÉ : `plan` reçoit un GUID alloué par Windows, copié puis libéré par LocalFree ci-dessous.
    let erreur = unsafe { PowerGetActiveScheme(None, &raw mut plan) };
    if erreur != ERROR_SUCCESS || plan.is_null() {
        return None;
    }
    // SÛRETÉ : pointeur non nul rendu par PowerGetActiveScheme, valide jusqu'à LocalFree.
    let copie = unsafe { *plan };
    // SÛRETÉ : mémoire allouée par Windows pour cet appel, libérée une seule fois.
    unsafe { LocalFree(Some(HLOCAL(plan.cast()))) };
    Some(copie)
}

/// La valeur sur secteur d'un réglage du plan `plan`.
pub(crate) fn valeur_secteur(plan: &GUID, sous_groupe: &GUID, reglage: &GUID) -> Option<u32> {
    let mut valeur = 0u32;
    // SÛRETÉ : trois GUID empruntés, valides pendant l'appel ; `valeur` vit pendant l'appel.
    let erreur = unsafe { PowerReadACValueIndex(None, Some(plan), Some(sous_groupe), Some(reglage), &raw mut valeur) };
    (erreur == ERROR_SUCCESS).then_some(valeur)
}

/// Rend `plan` actif (sans droits pour un plan installé).
pub(crate) fn activer(plan: &GUID) -> io::Result<()> {
    // SÛRETÉ : GUID emprunté, valide pendant l'appel.
    let erreur = unsafe { PowerSetActiveScheme(None, Some(plan)) };
    if erreur == ERROR_SUCCESS { Ok(()) } else { Err(io::Error::from_raw_os_error(erreur.0 as i32)) }
}
