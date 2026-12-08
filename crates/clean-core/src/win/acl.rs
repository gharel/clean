//! Droits d'un fichier (spec 034) : est-il lisible par d'autres comptes que le vôtre ?
//! Lecture seule de la liste de contrôle d'accès (DACL) ; rien n'est jamais réglé.

use std::ffi::c_void;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{ConvertSidToStringSidW, GetNamedSecurityInfoW, SE_FILE_OBJECT};
use windows::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, GetAce, INHERIT_ONLY_ACE, PSECURITY_DESCRIPTOR,
    PSID,
};
use windows::core::{PCWSTR, PWSTR};

/// Les groupes qui comptent comme « d'autres comptes » : Tout le monde, Utilisateurs
/// authentifiés, Utilisateurs, Invités, Ouverture de session anonyme.
const AUTRES: [&str; 5] = ["S-1-1-0", "S-1-5-11", "S-1-5-32-545", "S-1-5-32-546", "S-1-5-7"];
/// Lire les données (`FILE_READ_DATA`), `GENERIC_READ`, `GENERIC_ALL`.
const LIRE: u32 = 0x1 | 0x8000_0000 | 0x1000_0000;
const ACCES_PERMIS: u8 = 0;

fn sid_texte(sid: PSID) -> Option<String> {
    let mut texte = PWSTR::null();
    // SÛRETÉ : `sid` pointe dans une ACE de la DACL, vivante tant que le descripteur l'est ;
    // `texte` reçoit une chaîne allouée par Windows, libérée ci-dessous.
    unsafe { ConvertSidToStringSidW(sid, &raw mut texte) }.ok()?;
    // SÛRETÉ : chaîne terminée par zéro allouée par Windows, lue une fois.
    let s = unsafe { texte.to_string() }.ok();
    // SÛRETÉ : mémoire allouée par ConvertSidToStringSidW, libérée une seule fois.
    unsafe {
        LocalFree(Some(HLOCAL(texte.0.cast())));
    }
    s
}

/// Vrai si un groupe large (Tout le monde, Utilisateurs…) peut lire le fichier, ou si le fichier
/// n'a aucune liste de contrôle (tout le monde y a accès).
pub fn lisible_par_d_autres(chemin: &Path) -> io::Result<bool> {
    let large: Vec<u16> = chemin.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut descripteur = PSECURITY_DESCRIPTOR::default();
    // SÛRETÉ : chemin terminé par zéro, vivant pendant l'appel ; `dacl` pointe dans le descripteur
    // alloué par Windows, libéré par LocalFree à la fin.
    let erreur = unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(large.as_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&raw mut dacl),
            None,
            &raw mut descripteur,
        )
    };
    if erreur != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(erreur.0 as i32));
    }
    let mut lisible = dacl.is_null();
    if !dacl.is_null() {
        // SÛRETÉ : `dacl` non nul, rempli par Windows, vivant tant que le descripteur l'est.
        let nombre = unsafe { (*dacl).AceCount };
        for i in 0..u32::from(nombre) {
            let mut ace: *mut c_void = std::ptr::null_mut();
            // SÛRETÉ : indice inférieur au nombre d'ACE ; `ace` pointe dans la DACL.
            if unsafe { GetAce(dacl, i, &raw mut ace) }.is_err() || ace.is_null() {
                continue;
            }
            // SÛRETÉ : chaque ACE commence par un ACE_HEADER.
            let entete = unsafe { &*ace.cast::<ACE_HEADER>() };
            if entete.AceType != ACCES_PERMIS || u32::from(entete.AceFlags) & INHERIT_ONLY_ACE.0 != 0 {
                continue;
            }
            // SÛRETÉ : une ACE « accès permis » a la forme ACCESS_ALLOWED_ACE ; son SID suit le masque.
            let permis = unsafe { &*ace.cast::<ACCESS_ALLOWED_ACE>() };
            if permis.Mask & LIRE == 0 {
                continue;
            }
            let sid = PSID((&raw const permis.SidStart).cast_mut().cast());
            if sid_texte(sid).is_some_and(|s| AUTRES.contains(&s.as_str())) {
                lisible = true;
                break;
            }
        }
    }
    // SÛRETÉ : descripteur alloué par GetNamedSecurityInfoW, libéré une seule fois.
    unsafe {
        LocalFree(Some(HLOCAL(descripteur.0)));
    }
    Ok(lisible)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profil_reserve_et_dossier_public() {
        // Un fichier du profil n'est lisible que par vous (et le système) ; C:\Users l'est par tous.
        let profil = std::env::var("USERPROFILE").unwrap_or_default();
        if !profil.is_empty() {
            assert_eq!(lisible_par_d_autres(Path::new(&profil)).ok(), Some(false));
        }
        let users = Path::new(r"C:\Users");
        if users.exists() {
            assert_eq!(lisible_par_d_autres(users).ok(), Some(true));
        }
        assert!(lisible_par_d_autres(Path::new(r"C:\n-existe-pas\x")).is_err());
    }
}
