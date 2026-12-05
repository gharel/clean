//! Fenêtres des programmes (spec 023, ADR 0011) : demander à un programme de se fermer, comme un
//! clic sur la croix de sa fenêtre. Le seul message envoyé est `WM_CLOSE` ; le programme décide
//! (il peut demander d'enregistrer, ou refuser). Jamais de fermeture forcée.

use std::collections::HashSet;
use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetWindow, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
};
use windows::core::BOOL;

/// Les fenêtres principales du bureau : visibles, de premier niveau, sans propriétaire.
/// Rend (fenêtre, processus).
fn fenetres_principales() -> Vec<(isize, u32)> {
    let mut liste: Vec<(isize, u32)> = Vec::new();
    // SÛRETÉ : `noter` ne reçoit que ce pointeur vers `liste`, qui vit pendant tout l'appel,
    // synchrone.
    let _ = unsafe { EnumWindows(Some(noter), LPARAM(&raw mut liste as isize)) };
    liste
}

unsafe extern "system" fn noter(fenetre: HWND, parametre: LPARAM) -> BOOL {
    // SÛRETÉ : `parametre` est le pointeur vers la liste passée par `fenetres_principales`, seule
    // à appeler `EnumWindows` avec ce rappel ; la fenêtre vient d'`EnumWindows`.
    unsafe {
        let liste = &mut *(parametre.0 as *mut Vec<(isize, u32)>);
        let sans_proprietaire = GetWindow(fenetre, GW_OWNER).map_or(true, |p| p.is_invalid());
        if IsWindowVisible(fenetre).as_bool() && sans_proprietaire {
            let mut pid = 0u32;
            GetWindowThreadProcessId(fenetre, Some(&raw mut pid));
            if pid != 0 {
                liste.push((fenetre.0 as isize, pid));
            }
        }
    }
    BOOL(1)
}

/// Les processus qui ont au moins une fenêtre principale sur le bureau.
pub(crate) fn processus_avec_fenetre() -> HashSet<u32> {
    fenetres_principales().into_iter().map(|(_, pid)| pid).collect()
}

/// Poste `WM_CLOSE` aux fenêtres principales de ces processus. Rend le nombre de fenêtres
/// prévenues.
pub(crate) fn demander_fermeture(pids: &HashSet<u32>) -> usize {
    let mut prevenues = 0;
    for (fenetre, pid) in fenetres_principales() {
        if !pids.contains(&pid) {
            continue;
        }
        // SÛRETÉ : message posté sans pointeur ; une fenêtre disparue entre-temps fait seulement
        // échouer l'appel.
        let poste = unsafe { PostMessageW(Some(HWND(fenetre as *mut c_void)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        if poste.is_ok() {
            prevenues += 1;
        }
    }
    prevenues
}
