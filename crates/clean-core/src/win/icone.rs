//! Icône d'un fichier local et type de lecteur (spec 018, ADR 0008).
//!
//! `SHDefExtractIconW` lit les ressources du fichier sans charger de gestionnaire d'icônes tiers.
//! Chaque icône et chaque bitmap obtenus de Windows sont libérés dans la fonction qui les reçoit.

use std::ffi::OsStr;
use std::path::Path;

use windows::Win32::Foundation::S_OK;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP,
    HGDIOBJ, ReleaseDC,
};
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::UI::Shell::SHDefExtractIconW;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
use windows::core::PCWSTR;

use super::large;

/// `DRIVE_FIXED` : un disque interne (ni réseau, ni amovible, ni lecteur absent).
const DRIVE_FIXED: u32 = 3;

/// Vrai si la lettre désigne un disque fixe de ce PC.
pub(crate) fn disque_fixe(lettre: char) -> bool {
    let racine = large(OsStr::new(&format!("{lettre}:\\")));
    // SÛRETÉ : chaîne terminée par zéro, lue seulement pendant l'appel.
    unsafe { GetDriveTypeW(PCWSTR(racine.as_ptr())) == DRIVE_FIXED }
}

/// Libère un bitmap reçu de Windows (nul : rien à faire).
fn liberer(bitmap: HBITMAP) {
    if !bitmap.is_invalid() {
        // SÛRETÉ : bitmap reçu de `GetIconInfo`, possédé ici et libéré une seule fois.
        unsafe {
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
        }
    }
}

/// Les pixels d'un bitmap en BGRA, de haut en bas, avec sa largeur et sa hauteur.
fn pixels(bitmap: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    let mut info = BITMAP::default();
    // SÛRETÉ : `info` est un BITMAP possédé ici, dont la taille exacte est passée.
    let lu = unsafe { GetObjectW(HGDIOBJ(bitmap.0), size_of::<BITMAP>() as i32, Some((&raw mut info).cast())) };
    let (largeur, hauteur) = (u32::try_from(info.bmWidth).ok()?, u32::try_from(info.bmHeight).ok()?);
    if lu == 0 || largeur == 0 || hauteur == 0 || largeur > 256 || hauteur > 256 {
        return None;
    }
    let mut tete = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: info.bmWidth,
            // Négative : les lignes de haut en bas.
            biHeight: -info.bmHeight,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut octets = vec![0u8; (largeur * hauteur * 4) as usize];
    // SÛRETÉ : contexte de l'écran, rendu juste après ; `octets` a la place de `hauteur` lignes de
    // `largeur` pixels de 32 bits, comme le décrit `tete`.
    let copiees = unsafe {
        let dc = GetDC(None);
        let n = GetDIBits(dc, bitmap, 0, hauteur, Some(octets.as_mut_ptr().cast()), &raw mut tete, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        n
    };
    (copiees == hauteur as i32).then_some((largeur, hauteur, octets))
}

/// Une icône lue : `(largeur, hauteur, BGRA, masque en BGRA)`.
pub(crate) type Pixels = (u32, u32, Vec<u8>, Option<Vec<u8>>);

/// L'icône `index` du fichier (index négatif : identifiant de ressource), à `taille` pixels.
/// `None` si le fichier n'en a pas ou si elle est monochrome. Le chemin doit avoir passé
/// `icones::chemin_permis`.
pub(crate) fn extraire(chemin: &Path, index: i32, taille: u32) -> Option<Pixels> {
    let texte = large(chemin.as_os_str());
    let mut icone = HICON::default();
    // SÛRETÉ : chaîne terminée par zéro ; `icone` reçoit au plus une icône, détruite plus bas.
    // `S_FALSE` (pas d'icône à cet index) est refusé comme une erreur.
    let resultat =
        unsafe { SHDefExtractIconW(PCWSTR(texte.as_ptr()), index, 0, Some(&raw mut icone), None, taille & 0xFFFF) };
    if resultat != S_OK || icone.is_invalid() {
        return None;
    }
    let mut info = ICONINFO::default();
    // SÛRETÉ : `icone` vient d'être reçue ; `info` est possédé ici. Les deux bitmaps qu'il reçoit
    // sont libérés par `liberer`, puis l'icône est détruite.
    let lue = unsafe { GetIconInfo(icone, &raw mut info) }.is_ok();
    let resultat = if lue && !info.hbmColor.is_invalid() {
        pixels(info.hbmColor).map(|(l, h, couleur)| {
            let masque = pixels(info.hbmMask).filter(|(lm, hm, _)| (*lm, *hm) == (l, h)).map(|(_, _, m)| m);
            (l, h, couleur, masque)
        })
    } else {
        None
    };
    liberer(info.hbmColor);
    liberer(info.hbmMask);
    // SÛRETÉ : icône reçue de `SHDefExtractIconW`, détruite une seule fois.
    unsafe {
        let _ = DestroyIcon(icone);
    }
    resultat
}

/// Les objets GDI ouverts par ce processus : pour vérifier qu'aucune icône ne fuit.
#[cfg(test)]
pub(crate) fn objets_gdi() -> u32 {
    use windows::Win32::System::Threading::{GR_GDIOBJECTS, GetCurrentProcess, GetGuiResources};
    // SÛRETÉ : pseudo-handle du processus courant, rien à libérer.
    unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) }
}
