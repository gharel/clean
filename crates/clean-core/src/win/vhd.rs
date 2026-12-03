//! Disques virtuels (spec 008) : vérifier que personne ne tient le fichier, puis le compacter par
//! l'API de Windows (`compact vdisk` de diskpart), après l'avoir attaché **en lecture seule** et
//! sans lettre. Le compactage ne rend que l'espace libre : aucune donnée n'est retirée.

use std::ffi::OsStr;
use std::io;
use std::path::Path;

use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS, GENERIC_READ, HANDLE, WIN32_ERROR};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_MODE, OPEN_EXISTING};
use windows::Win32::Storage::Vhd::{
    ATTACH_VIRTUAL_DISK_FLAG_NO_DRIVE_LETTER, ATTACH_VIRTUAL_DISK_FLAG_READ_ONLY, ATTACH_VIRTUAL_DISK_PARAMETERS,
    ATTACH_VIRTUAL_DISK_VERSION_1, AttachVirtualDisk, COMPACT_VIRTUAL_DISK_FLAG_NONE, COMPACT_VIRTUAL_DISK_PARAMETERS,
    COMPACT_VIRTUAL_DISK_VERSION_1, CompactVirtualDisk, DETACH_VIRTUAL_DISK_FLAG_NONE, DetachVirtualDisk,
    OPEN_VIRTUAL_DISK_FLAG_NONE, OPEN_VIRTUAL_DISK_PARAMETERS, OPEN_VIRTUAL_DISK_VERSION_1, OpenVirtualDisk,
    VIRTUAL_DISK_ACCESS_ATTACH_RO, VIRTUAL_DISK_ACCESS_DETACH, VIRTUAL_DISK_ACCESS_METAOPS, VIRTUAL_STORAGE_TYPE,
    VIRTUAL_STORAGE_TYPE_DEVICE_VHDX, VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT,
};
use windows::Win32::System::RestartManager::{
    CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources, RmStartSession,
};
use windows::core::{PCWSTR, PWSTR};

use super::{Poignee, depuis_large, erreur_io, large};

fn erreur_win(code: WIN32_ERROR) -> io::Error {
    io::Error::from_raw_os_error(code.0 as i32)
}

/// Ouvre le fichier sans aucun partage, puis le referme : `Err` (partage refusé) s'il est utilisé.
pub(crate) fn essayer_seul(chemin: &Path) -> io::Result<()> {
    let nom = large(chemin.as_os_str());
    // SÛRETÉ : `nom` terminé par zéro ; la poignée rendue est fermée par `Poignee`.
    let poignee = unsafe {
        CreateFileW(
            PCWSTR(nom.as_ptr()),
            GENERIC_READ.0,
            FILE_SHARE_MODE(0),
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .map_err(erreur_io)?;
    drop(Poignee(poignee));
    Ok(())
}

/// Les programmes qui tiennent le fichier ouvert, d'après le Gestionnaire de redémarrage de
/// Windows (vide s'il ne sait pas les nommer).
pub(crate) fn qui_utilise(chemin: &Path) -> Vec<String> {
    let mut session = 0u32;
    let mut cle = [0u16; CCH_RM_SESSION_KEY as usize + 1];
    // SÛRETÉ : `session` et `cle` (assez grande, terminée par zéro) vivent pendant l'appel.
    if unsafe { RmStartSession(&raw mut session, None, PWSTR(cle.as_mut_ptr())) } != ERROR_SUCCESS {
        return Vec::new();
    }
    let nom = large(chemin.as_os_str());
    let mut noms = Vec::new();
    // SÛRETÉ : la session ouverte ci-dessus est refermée à la fin ; `nom` vit pendant
    // l'enregistrement ; `infos` est possédé ici et sa longueur est passée à RmGetList.
    unsafe {
        let fichiers = [PCWSTR(nom.as_ptr())];
        if RmRegisterResources(session, Some(&fichiers), None, None) == ERROR_SUCCESS {
            let mut besoin = 0u32;
            let mut nombre = 0u32;
            let mut raisons = 0u32;
            let premier = RmGetList(session, &raw mut besoin, &raw mut nombre, None, &raw mut raisons);
            if premier == ERROR_MORE_DATA || (premier == ERROR_SUCCESS && besoin > 0) {
                let mut infos = vec![RM_PROCESS_INFO::default(); besoin as usize + 2];
                nombre = infos.len() as u32;
                if RmGetList(session, &raw mut besoin, &raw mut nombre, Some(infos.as_mut_ptr()), &raw mut raisons)
                    == ERROR_SUCCESS
                {
                    for info in infos.iter().take(nombre as usize) {
                        let texte = depuis_large(&info.strAppName).to_string_lossy().trim().to_string();
                        if !texte.is_empty() && !noms.contains(&texte) {
                            noms.push(texte);
                        }
                    }
                }
            }
        }
        let _ = RmEndSession(session);
    }
    noms
}

/// Un disque virtuel ouvert par l'API de Windows.
struct Disque(HANDLE);

impl Drop for Disque {
    fn drop(&mut self) {
        // SÛRETÉ : poignée rendue par OpenVirtualDisk, fermée une seule fois. Un disque attaché
        // sans durée permanente est détaché par Windows à la fermeture.
        unsafe {
            let _ = DetachVirtualDisk(self.0, DETACH_VIRTUAL_DISK_FLAG_NONE, 0);
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// Compacte un VHDX : ouverture, attachement en lecture seule et sans lettre (pour que Windows
/// sache quel espace est libre), compactage, détachement. Si l'attachement est refusé, le
/// compactage se fait sans (il ne rend alors que les blocs déjà marqués libres).
pub(crate) fn compacter(chemin: &Path) -> io::Result<()> {
    let nom = large(OsStr::new(chemin.as_os_str()));
    let genre = VIRTUAL_STORAGE_TYPE {
        DeviceId: VIRTUAL_STORAGE_TYPE_DEVICE_VHDX,
        VendorId: VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT,
    };
    let mut ouverture = OPEN_VIRTUAL_DISK_PARAMETERS { Version: OPEN_VIRTUAL_DISK_VERSION_1, ..Default::default() };
    ouverture.Anonymous.Version1.RWDepth = 1;
    let mut poignee = HANDLE::default();
    // SÛRETÉ : `genre`, `nom` (terminé par zéro) et `ouverture` vivent pendant l'appel ;
    // la poignée rendue est gardée par `Disque`, qui la détache et la ferme.
    let code = unsafe {
        OpenVirtualDisk(
            &raw const genre,
            PCWSTR(nom.as_ptr()),
            VIRTUAL_DISK_ACCESS_ATTACH_RO | VIRTUAL_DISK_ACCESS_DETACH | VIRTUAL_DISK_ACCESS_METAOPS,
            OPEN_VIRTUAL_DISK_FLAG_NONE,
            Some(&raw const ouverture),
            &raw mut poignee,
        )
    };
    if code != ERROR_SUCCESS {
        return Err(erreur_win(code));
    }
    let disque = Disque(poignee);
    let attache = ATTACH_VIRTUAL_DISK_PARAMETERS { Version: ATTACH_VIRTUAL_DISK_VERSION_1, ..Default::default() };
    // SÛRETÉ : poignée valide gardée par `disque` ; `attache` vit pendant l'appel (synchrone).
    let _ = unsafe {
        AttachVirtualDisk(
            disque.0,
            None,
            ATTACH_VIRTUAL_DISK_FLAG_READ_ONLY | ATTACH_VIRTUAL_DISK_FLAG_NO_DRIVE_LETTER,
            0,
            Some(&raw const attache),
            None,
        )
    };
    let compact = COMPACT_VIRTUAL_DISK_PARAMETERS { Version: COMPACT_VIRTUAL_DISK_VERSION_1, ..Default::default() };
    // SÛRETÉ : poignée valide gardée par `disque` ; `compact` vit pendant l'appel (synchrone).
    let code = unsafe { CompactVirtualDisk(disque.0, COMPACT_VIRTUAL_DISK_FLAG_NONE, Some(&raw const compact), None) };
    drop(disque);
    if code != ERROR_SUCCESS {
        return Err(erreur_win(code));
    }
    Ok(())
}
