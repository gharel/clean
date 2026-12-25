//! Appels Windows. Seul module du dépôt où `unsafe` est permis : chaque bloc porte
//! un commentaire `SÛRETÉ :` qui dit pourquoi il l'est.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString, c_void};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{
    CloseHandle, E_ABORT, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS, HANDLE, RPC_E_CHANGED_MODE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_INFO, FILE_READ_ATTRIBUTES,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_STANDARD_INFO, FileIdInfo, FileStandardInfo,
    GetCompressedFileSizeW, GetDiskFreeSpaceExW, GetDriveTypeW, GetFileInformationByHandleEx, GetVolumeInformationW,
    GetVolumeNameForVolumeMountPointW, GetVolumePathNameW, OPEN_EXISTING,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, IBindCtx,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Shell::{
    FILEOPERATION_FLAGS, FOF_ALLOWUNDO, FOF_NO_UI, FOF_WANTNUKEWARNING, FOFX_RECYCLEONDELETE, FileOperation,
    IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem,
    SHCreateItemFromParsingName, SHQUERYRBINFO, SHQueryRecycleBinW, SIGDN_FILESYSPATH, TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows::core::{HRESULT, PCWSTR, Ref};
use windows_core::implement;

pub(crate) mod acl;
pub(crate) mod alimentation;
pub(crate) mod eleve;
pub(crate) mod empreinte;
pub(crate) mod fenetres;
pub(crate) mod fichier;
pub(crate) mod icone;
pub(crate) mod notification;
pub(crate) mod paquets;
pub(crate) mod registre;
pub(crate) mod vhd;
pub(crate) mod volume;

/// Drapeaux de l'opération de mise à la corbeille : annulable (corbeille), sans fenêtre,
/// **avec** l'avertissement avant toute suppression définitive, et la corbeille demandée
/// explicitement. `FOFX_EARLYFAILURE` est absent : un fichier verrouillé n'arrête pas le reste.
pub const DRAPEAUX_CORBEILLE: u32 = FOF_ALLOWUNDO.0 | FOF_NO_UI.0 | FOF_WANTNUKEWARNING.0 | FOFX_RECYCLEONDELETE.0;

pub(crate) const ATTR_REPARSE: u32 = 0x400;
pub(crate) const ATTR_COMPRESSE: u32 = 0x800;
pub(crate) const ATTR_CREUX: u32 = 0x200;
pub(crate) const ATTR_HORS_LIGNE: u32 = 0x1000;
pub(crate) const ATTR_RAPPEL_OUVERTURE: u32 = 0x4_0000;
pub(crate) const ATTR_RAPPEL_LECTURE: u32 = 0x40_0000;

const LECTEUR_FIXE: u32 = 3;

fn large(texte: &OsStr) -> Vec<u16> {
    texte.encode_wide().chain(std::iter::once(0)).collect()
}

fn depuis_large(tampon: &[u16]) -> OsString {
    let fin = tampon.iter().position(|&c| c == 0).unwrap_or(tampon.len());
    OsString::from_wide(&tampon[..fin])
}

fn erreur_io(e: windows::core::Error) -> io::Error {
    let code = e.code().0 as u32;
    if code & 0xFFFF_0000 == 0x8007_0000 {
        io::Error::from_raw_os_error((code & 0xFFFF) as i32)
    } else {
        io::Error::other(e)
    }
}

/// Chemin tel que l'attendent les API du Shell : sans le préfixe `\\?\`.
pub(crate) fn chemin_shell(chemin: &Path) -> PathBuf {
    let texte = chemin.as_os_str().to_string_lossy();
    if let Some(reste) = texte.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{reste}"))
    } else if let Some(reste) = texte.strip_prefix(r"\\?\") {
        PathBuf::from(reste)
    } else {
        chemin.to_path_buf()
    }
}

/// Clé de comparaison d'un chemin pour le Shell : sans préfixe, en minuscules, sans barre finale.
pub(crate) fn cle_shell(chemin: &Path) -> String {
    let texte = chemin_shell(chemin).to_string_lossy().to_lowercase();
    texte.trim_end_matches('\\').to_string()
}

struct Poignee(HANDLE);

impl Drop for Poignee {
    fn drop(&mut self) {
        // SÛRETÉ : la poignée vient d'un CreateFileW réussi et n'est fermée qu'ici, une fois.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Ouvre un fichier ou un dossier pour lire ses attributs, **sans suivre** un point d'analyse.
fn ouvrir_sans_suivre(chemin: &Path) -> io::Result<Poignee> {
    let nom = large(chemin.as_os_str());
    // SÛRETÉ : `nom` est une chaîne UTF-16 terminée par zéro, vivante pendant tout l'appel ;
    // l'API ne garde aucun pointeur.
    let poignee = unsafe {
        CreateFileW(
            PCWSTR(nom.as_ptr()),
            FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            None,
        )
    }
    .map_err(erreur_io)?;
    Ok(Poignee(poignee))
}

/// Identité d'un fichier sur son volume : change si le fichier ou le dossier est remplacé.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IdFichier {
    volume: u64,
    id: [u8; 16],
}

#[cfg(test)]
impl IdFichier {
    /// Une identité factice, pour les tests.
    pub(crate) fn essai(n: u8) -> Self {
        IdFichier { volume: 1, id: [n; 16] }
    }
}

fn id_de(poignee: &Poignee) -> io::Result<IdFichier> {
    let mut info = FILE_ID_INFO::default();
    // SÛRETÉ : `info` est une structure FILE_ID_INFO possédée ici, dont la taille exacte est
    // passée ; la poignée est ouverte.
    unsafe {
        GetFileInformationByHandleEx(
            poignee.0,
            FileIdInfo,
            (&raw mut info).cast::<c_void>(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    }
    .map_err(erreur_io)?;
    Ok(IdFichier { volume: info.VolumeSerialNumber, id: info.FileId.Identifier })
}

pub(crate) fn id_fichier(chemin: &Path) -> io::Result<IdFichier> {
    id_de(&ouvrir_sans_suivre(chemin)?)
}

pub(crate) struct InfosFichier {
    pub taille_disque: u64,
    pub liens: u32,
    /// Seulement pour un fichier à plusieurs liens physiques.
    pub id: Option<IdFichier>,
}

/// Taille sur le disque et nombre de liens physiques d'un fichier.
pub(crate) fn infos_fichier(chemin: &Path, attributs: u32) -> io::Result<InfosFichier> {
    let poignee = ouvrir_sans_suivre(chemin)?;
    let mut info = FILE_STANDARD_INFO::default();
    // SÛRETÉ : tampon FILE_STANDARD_INFO possédé ici, taille exacte passée, poignée ouverte.
    unsafe {
        GetFileInformationByHandleEx(
            poignee.0,
            FileStandardInfo,
            (&raw mut info).cast::<c_void>(),
            size_of::<FILE_STANDARD_INFO>() as u32,
        )
    }
    .map_err(erreur_io)?;
    let mut taille = info.AllocationSize.max(0) as u64;
    if attributs & (ATTR_COMPRESSE | ATTR_CREUX) != 0 {
        taille = taille_compressee(chemin)?;
    }
    let id = if info.NumberOfLinks > 1 { Some(id_de(&poignee)?) } else { None };
    Ok(InfosFichier { taille_disque: taille, liens: info.NumberOfLinks, id })
}

fn taille_compressee(chemin: &Path) -> io::Result<u64> {
    let nom = large(chemin.as_os_str());
    let mut haut = 0u32;
    // SÛRETÉ : `nom` terminé par zéro et `haut` vivent pendant l'appel.
    let bas = unsafe { GetCompressedFileSizeW(PCWSTR(nom.as_ptr()), Some(&raw mut haut)) };
    if bas == u32::MAX {
        let erreur = io::Error::last_os_error();
        if erreur.raw_os_error() != Some(0) {
            return Err(erreur);
        }
    }
    Ok((u64::from(haut) << 32) | u64::from(bas))
}

/// Une entrée lue dans la liste d'un dossier, sans ouvrir le fichier.
pub(crate) struct EntreeDossier {
    pub nom: OsString,
    pub attributs: u32,
    /// Taille allouée sur le disque, telle que la liste du dossier la donne.
    pub taille_disque: u64,
    /// Dernière écriture, en secondes depuis 1970.
    pub modifie: Option<u64>,
    pub id: [u8; 16],
    /// Type du point d'analyse (lien symbolique, jonction, compression WOF…), 0 sinon.
    pub reparse: u32,
}

const FILETIME_1970: i64 = 116_444_736_000_000_000;

/// Lit la liste d'un dossier par blocs de 64 Ko (FileIdExtdDirectoryInfo) : tailles,
/// attributs et identifiants de tous les fichiers, sans en ouvrir aucun.
pub(crate) fn lire_dossier(dossier: &Path, rappel: &mut dyn FnMut(EntreeDossier)) -> io::Result<()> {
    use windows::Win32::Storage::FileSystem::{FILE_ID_EXTD_DIR_INFO, FILE_LIST_DIRECTORY, FileIdExtdDirectoryInfo};
    const DECALAGE_NOM: usize = std::mem::offset_of!(FILE_ID_EXTD_DIR_INFO, FileName);
    let nom = large(dossier.as_os_str());
    // SÛRETÉ : `nom` terminé par zéro, vivant pendant l'appel ; la poignée est fermée par `Poignee`.
    let poignee = Poignee(
        unsafe {
            CreateFileW(
                PCWSTR(nom.as_ptr()),
                FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                None,
            )
        }
        .map_err(erreur_io)?,
    );
    // Tampon aligné sur 8 octets, comme l'exigent les structures rendues.
    let mut tampon = vec![0u64; 64 * 1024 / 8];
    let octets = tampon.len() * 8;
    loop {
        // SÛRETÉ : le tampon possédé ici fait `octets` octets, la taille passée ; la poignée est ouverte.
        let lu = unsafe {
            GetFileInformationByHandleEx(
                poignee.0,
                FileIdExtdDirectoryInfo,
                tampon.as_mut_ptr().cast::<c_void>(),
                octets as u32,
            )
        };
        if let Err(e) = lu {
            let e = erreur_io(e);
            return if e.raw_os_error() == Some(18) { Ok(()) } else { Err(e) }; // 18 : plus de fichiers
        }
        let base = tampon.as_ptr().cast::<u8>();
        let mut decalage = 0usize;
        loop {
            if decalage + DECALAGE_NOM > octets {
                break;
            }
            // SÛRETÉ : Windows a écrit une suite d'entrées FILE_ID_EXTD_DIR_INFO dans le tampon ;
            // `decalage` reste dans le tampon (vérifié ci-dessus) et la lecture est non alignée.
            let info = unsafe { std::ptr::read_unaligned(base.add(decalage).cast::<FILE_ID_EXTD_DIR_INFO>()) };
            let longueur = info.FileNameLength as usize / 2;
            if decalage + DECALAGE_NOM + longueur * 2 > octets {
                break;
            }
            let mut nom_large = vec![0u16; longueur];
            // SÛRETÉ : le nom suit l'en-tête et tient dans le tampon (vérifié ci-dessus) ; copie octet à octet.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    base.add(decalage + DECALAGE_NOM),
                    nom_large.as_mut_ptr().cast::<u8>(),
                    longueur * 2,
                );
            }
            if nom_large != [u16::from(b'.')] && nom_large != [u16::from(b'.'), u16::from(b'.')] {
                let modifie = (info.LastWriteTime > FILETIME_1970)
                    .then_some((info.LastWriteTime.saturating_sub(FILETIME_1970) / 10_000_000) as u64);
                rappel(EntreeDossier {
                    nom: OsString::from_wide(&nom_large),
                    attributs: info.FileAttributes,
                    taille_disque: info.AllocationSize.max(0) as u64,
                    modifie,
                    id: info.FileId.Identifier,
                    reparse: if info.FileAttributes & ATTR_REPARSE != 0 { info.ReparsePointTag } else { 0 },
                });
            }
            if info.NextEntryOffset == 0 {
                break;
            }
            decalage += info.NextEntryOffset as usize;
        }
    }
}

/// Taille réellement occupée par un fichier compressé ou creux.
pub(crate) fn taille_occupee(chemin: &Path) -> io::Result<u64> {
    taille_compressee(chemin)
}

/// Racine du volume qui porte `chemin` (« C:\ »).
pub(crate) fn racine_volume(chemin: &Path) -> io::Result<String> {
    let nom = large(chemin_shell(chemin).as_os_str());
    let mut tampon = [0u16; 1024];
    // SÛRETÉ : `nom` terminé par zéro ; `tampon` possédé ici, sa longueur est passée par la tranche.
    unsafe { GetVolumePathNameW(PCWSTR(nom.as_ptr()), &mut tampon) }.map_err(erreur_io)?;
    Ok(depuis_large(&tampon).to_string_lossy().into_owned())
}

/// Vrai pour un disque fixe local en NTFS ou ReFS (les seuls qui ont une corbeille fiable).
pub(crate) fn volume_local_avec_corbeille(racine: &str) -> Result<(), String> {
    let nom = large(OsStr::new(racine));
    // SÛRETÉ : `nom` terminé par zéro, vivant pendant l'appel.
    let type_lecteur = unsafe { GetDriveTypeW(PCWSTR(nom.as_ptr())) };
    if type_lecteur != LECTEUR_FIXE {
        return Err(format!("{racine} n’est pas un disque fixe local"));
    }
    let mut systeme = [0u16; 64];
    // SÛRETÉ : `nom` terminé par zéro ; `systeme` possédé ici, longueur passée par la tranche.
    unsafe { GetVolumeInformationW(PCWSTR(nom.as_ptr()), None, None, None, None, Some(&mut systeme)) }
        .map_err(|e| format!("{racine} illisible : {e}"))?;
    let systeme = depuis_large(&systeme).to_string_lossy().to_uppercase();
    if systeme == "NTFS" || systeme == "REFS" {
        Ok(())
    } else {
        Err(format!("{racine} est en {systeme}, sans corbeille fiable"))
    }
}

/// Écrit une valeur DWORD sous `HKEY_CURRENT_USER` (la clé est créée si besoin).
pub(crate) fn ecrire_dword_utilisateur(cle: &str, valeur: &str, donnee: u32) -> io::Result<()> {
    use windows::Win32::System::Registry::{REG_DWORD, RegSetKeyValueW};
    let cle = large(OsStr::new(cle));
    let valeur = large(OsStr::new(valeur));
    let octets = donnee.to_le_bytes();
    // SÛRETÉ : `cle` et `valeur` terminées par zéro ; `octets` vit pendant l'appel et sa
    // longueur exacte est passée.
    let code = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(cle.as_ptr()),
            PCWSTR(valeur.as_ptr()),
            REG_DWORD.0,
            Some(octets.as_ptr().cast()),
            octets.len() as u32,
        )
    };
    if code == ERROR_SUCCESS { Ok(()) } else { Err(io::Error::from_raw_os_error(code.0 as i32)) }
}

/// Ouvre le sélecteur de dossiers de Windows ; `None` si l'utilisateur annule. `parent` est la
/// fenêtre de Clean (HWND), pour que le sélecteur s'ouvre devant elle.
pub(crate) fn choisir_dossier(titre: &str, parent: Option<isize>) -> io::Result<Option<PathBuf>> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
    };
    let _com = Com::initialiser()?;
    // SÛRETÉ : COM initialisé sur ce fil (ci-dessus) ; l'objet est libéré par son `Drop`.
    let dialogue: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL) }.map_err(erreur_io)?;
    let titre = large(OsStr::new(titre));
    // SÛRETÉ : appels sur un objet COM valide ; `titre` terminé par zéro vit pendant l'appel.
    unsafe {
        let options = dialogue.GetOptions().map_err(erreur_io)?;
        dialogue.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST).map_err(erreur_io)?;
        dialogue.SetTitle(PCWSTR(titre.as_ptr())).map_err(erreur_io)?;
    }
    let fenetre = parent.map(|h| HWND(h as *mut c_void));
    // SÛRETÉ : fenêtre parente valide ou absente ; l'appel est modal sur ce fil.
    match unsafe { dialogue.Show(fenetre) } {
        Ok(()) => {}
        Err(e) if e.code() == windows::Win32::Foundation::ERROR_CANCELLED.to_hresult() => return Ok(None),
        Err(e) => return Err(erreur_io(e)),
    }
    // SÛRETÉ : le dialogue a été validé : il a un résultat.
    let element = unsafe { dialogue.GetResult() }.map_err(erreur_io)?;
    Ok(chemin_element(&element).map(PathBuf::from))
}

/// Vrai si le volume (« C:\ ») est en NTFS, seul système que le scan rapide sait lire.
pub(crate) fn systeme_ntfs(racine: &str) -> bool {
    let nom = large(OsStr::new(racine));
    let mut systeme = [0u16; 64];
    // SÛRETÉ : `nom` terminé par zéro ; `systeme` possédé ici, longueur passée par la tranche.
    unsafe { GetVolumeInformationW(PCWSTR(nom.as_ptr()), None, None, None, None, Some(&mut systeme)) }.is_ok()
        && depuis_large(&systeme).to_string_lossy().eq_ignore_ascii_case("NTFS")
}

/// Vrai si la lettre est un lecteur créé par `subst` (un dossier présenté comme un disque).
pub(crate) fn lecteur_subst(racine: &str) -> bool {
    use windows::Win32::Storage::FileSystem::QueryDosDeviceW;
    let lettre = racine.trim_end_matches(['\\', '/']);
    let nom = large(OsStr::new(lettre));
    let mut cible = vec![0u16; 1024];
    // SÛRETÉ : `nom` terminé par zéro ; `cible` possédé ici, sa longueur est passée par la tranche.
    let n = unsafe { QueryDosDeviceW(PCWSTR(nom.as_ptr()), Some(&mut cible)) };
    if n == 0 {
        return false;
    }
    let texte = depuis_large(&cible).to_string_lossy().into_owned();
    texte.starts_with(r"\??\")
}

/// Plus grande mémoire occupée par ce processus depuis son lancement (octets).
pub(crate) fn memoire_crete() -> Option<u64> {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::GetCurrentProcess;
    let mut compteurs = PROCESS_MEMORY_COUNTERS::default();
    let taille = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SÛRETÉ : `compteurs` possédé ici, sa taille exacte est passée ; la pseudo-poignée n'a pas à être fermée.
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut compteurs, taille) }.ok()?;
    Some(compteurs.PeakWorkingSetSize as u64)
}

/// Identifiant `{…}` du volume, tel qu'il apparaît dans les réglages de la corbeille.
pub(crate) fn guid_volume(racine: &str) -> io::Result<String> {
    let nom = large(OsStr::new(racine));
    let mut tampon = [0u16; 128];
    // SÛRETÉ : `nom` terminé par zéro ; `tampon` possédé ici, longueur passée par la tranche.
    unsafe { GetVolumeNameForVolumeMountPointW(PCWSTR(nom.as_ptr()), &mut tampon) }.map_err(erreur_io)?;
    let texte = depuis_large(&tampon).to_string_lossy().into_owned();
    match (texte.find('{'), texte.find('}')) {
        (Some(debut), Some(fin)) if fin > debut => Ok(texte[debut..=fin].to_string()),
        _ => Err(io::Error::other(format!("identifiant de volume inattendu : {texte}"))),
    }
}

pub(crate) fn taille_volume(racine: &str) -> io::Result<u64> {
    let nom = large(OsStr::new(racine));
    let mut total = 0u64;
    // SÛRETÉ : `nom` terminé par zéro et `total` vivent pendant l'appel.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(nom.as_ptr()), None, Some(&raw mut total), None) }.map_err(erreur_io)?;
    Ok(total)
}

/// Place libre et totale du volume, en octets.
pub(crate) fn espace_volume(racine: &str) -> io::Result<(u64, u64)> {
    let nom = large(OsStr::new(racine));
    let (mut libre, mut total) = (0u64, 0u64);
    // SÛRETÉ : `nom` terminé par zéro, `libre` et `total` vivent pendant l'appel.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(nom.as_ptr()), Some(&raw mut libre), Some(&raw mut total), None) }
        .map_err(erreur_io)?;
    Ok((libre, total))
}

/// Vide définitivement la corbeille du volume, sans fenêtre de Windows : la confirmation est
/// celle de Clean. Une corbeille déjà vide n'est pas une erreur.
pub(crate) fn vider_corbeille(racine: &str) -> io::Result<()> {
    use windows::Win32::UI::Shell::{SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW};
    if corbeille_occupee(racine)? == 0 {
        return Ok(());
    }
    let nom = large(OsStr::new(racine));
    // SÛRETÉ : `nom` terminé par zéro, vivant pendant l'appel ; pas de fenêtre parente.
    unsafe { SHEmptyRecycleBinW(None, PCWSTR(nom.as_ptr()), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) }
        .map_err(erreur_io)
}

/// Octets déjà dans la corbeille du volume.
pub(crate) fn corbeille_occupee(racine: &str) -> io::Result<u64> {
    let nom = large(OsStr::new(racine));
    let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    // SÛRETÉ : `nom` terminé par zéro ; `info` possédée ici, `cbSize` renseigné comme l'exige l'API.
    unsafe { SHQueryRecycleBinW(PCWSTR(nom.as_ptr()), &raw mut info) }.map_err(erreur_io)?;
    Ok(info.i64Size.max(0) as u64)
}

/// Lit une valeur DWORD sous HKEY_CURRENT_USER ; `None` si elle n'existe pas ou ne se lit pas.
pub(crate) fn dword_utilisateur(cle: &str, valeur: &str) -> Option<u32> {
    lire_dword_utilisateur(cle, valeur).ok().flatten()
}

/// Comme [`dword_utilisateur`], en distinguant une valeur absente (`Ok(None)`) d'une valeur
/// illisible (`Err`) : ce qui protège une suppression ne se devine pas (spec 042).
pub(crate) fn lire_dword_utilisateur(cle: &str, valeur: &str) -> io::Result<Option<u32>> {
    let cle = large(OsStr::new(cle));
    let valeur = large(OsStr::new(valeur));
    let mut donnee = 0u32;
    let mut taille = size_of::<u32>() as u32;
    // SÛRETÉ : chaînes terminées par zéro ; `donnee` et `taille` possédées ici, taille exacte passée.
    let resultat = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(cle.as_ptr()),
            PCWSTR(valeur.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut donnee).cast::<c_void>()),
            Some(&raw mut taille),
        )
    };
    match resultat {
        ERROR_SUCCESS => Ok(Some(donnee)),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        autre => Err(io::Error::from_raw_os_error(autre.0 as i32)),
    }
}

/// Ruche du registre lue par Clean (lecture seule).
#[derive(Debug, Clone, Copy)]
pub(crate) enum Ruche {
    Utilisateur,
    Machine,
}

fn ruche(r: Ruche) -> windows::Win32::System::Registry::HKEY {
    match r {
        Ruche::Utilisateur => HKEY_CURRENT_USER,
        Ruche::Machine => windows::Win32::System::Registry::HKEY_LOCAL_MACHINE,
    }
}

/// Lit une valeur texte (REG_SZ ou REG_EXPAND_SZ, développée) ; `None` si elle n'existe pas.
pub(crate) fn texte_registre(r: Ruche, cle: &str, valeur: &str) -> Option<String> {
    use windows::Win32::System::Registry::{RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ};
    let cle = large(OsStr::new(cle));
    let valeur = large(OsStr::new(valeur));
    let mut tampon = vec![0u16; 2048];
    let mut taille = (tampon.len() * 2) as u32;
    // SÛRETÉ : chaînes terminées par zéro ; `tampon` possédé ici, sa taille en octets est passée.
    let resultat = unsafe {
        RegGetValueW(
            ruche(r),
            PCWSTR(cle.as_ptr()),
            PCWSTR(valeur.as_ptr()),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            None,
            Some(tampon.as_mut_ptr().cast::<c_void>()),
            Some(&raw mut taille),
        )
    };
    (resultat == ERROR_SUCCESS).then(|| depuis_large(&tampon).to_string_lossy().into_owned())
}

/// Noms des sous-clés d'une clé du registre (lecture seule) ; vide si la clé n'existe pas.
pub(crate) fn sous_cles(r: Ruche, cle: &str) -> Vec<String> {
    use windows::Win32::System::Registry::{HKEY, KEY_READ, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW};
    let cle = large(OsStr::new(cle));
    let mut ouverte = HKEY::default();
    let mut noms = Vec::new();
    // SÛRETÉ : chaîne terminée par zéro ; la clé ouverte est refermée avant de sortir ; chaque
    // nom est écrit dans `tampon`, possédé ici, dont la taille en caractères est passée.
    unsafe {
        if RegOpenKeyExW(ruche(r), PCWSTR(cle.as_ptr()), None, KEY_READ, &raw mut ouverte) != ERROR_SUCCESS {
            return noms;
        }
        let mut index = 0u32;
        loop {
            let mut tampon = [0u16; 256];
            let mut longueur = tampon.len() as u32;
            let resultat = RegEnumKeyExW(
                ouverte,
                index,
                Some(windows::core::PWSTR(tampon.as_mut_ptr())),
                &raw mut longueur,
                None,
                None,
                None,
                None,
            );
            if resultat != ERROR_SUCCESS {
                break;
            }
            noms.push(depuis_large(&tampon[..longueur as usize]).to_string_lossy().into_owned());
            index += 1;
        }
        let _ = RegCloseKey(ouverte);
    }
    noms
}

/// Dossiers connus de Windows (profil, Documents, Bureau…), redirections comprises.
pub(crate) fn dossiers_connus(ids: &[windows::core::GUID]) -> Vec<PathBuf> {
    use windows::Win32::UI::Shell::{KNOWN_FOLDER_FLAG, SHGetKnownFolderPath};
    let mut dossiers = Vec::new();
    for id in ids {
        // SÛRETÉ : `id` pointe sur un GUID vivant ; la chaîne rendue est libérée par CoTaskMemFree
        // juste après sa copie.
        unsafe {
            if let Ok(texte) = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None) {
                if let Ok(chemin) = texte.to_string() {
                    dossiers.push(PathBuf::from(chemin));
                }
                CoTaskMemFree(Some(texte.0.cast::<c_void>().cast_const()));
            }
        }
    }
    dossiers
}

/// Noms des exécutables en cours (en minuscules).
pub(crate) fn processus() -> io::Result<Vec<String>> {
    // SÛRETÉ : instantané fermé par `Poignee` ; `entree` possédée ici avec `dwSize` renseigné.
    unsafe {
        let instantane = Poignee(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(erreur_io)?);
        let mut entree = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut noms = Vec::new();
        if Process32FirstW(instantane.0, &raw mut entree).is_ok() {
            loop {
                noms.push(depuis_large(&entree.szExeFile).to_string_lossy().to_lowercase());
                if Process32NextW(instantane.0, &raw mut entree).is_err() {
                    break;
                }
            }
        }
        Ok(noms)
    }
}

/// Identifiant et nom de chaque programme en cours (sans les ouvrir).
pub(crate) fn processus_pids() -> io::Result<Vec<(u32, String)>> {
    // SÛRETÉ : instantané fermé par `Poignee` ; `entree` possédée ici avec `dwSize` renseigné.
    unsafe {
        let instantane = Poignee(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(erreur_io)?);
        let mut entree = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut liste = Vec::new();
        if Process32FirstW(instantane.0, &raw mut entree).is_ok() {
            loop {
                liste.push((entree.th32ProcessID, depuis_large(&entree.szExeFile).to_string_lossy().into_owned()));
                if Process32NextW(instantane.0, &raw mut entree).is_err() {
                    break;
                }
            }
        }
        Ok(liste)
    }
}

/// Un programme en cours : son nom, et ce qu'on peut en lire sans droits (les programmes d'un
/// autre utilisateur ou du système restent sans chemin ni ligne de commande).
pub(crate) struct Processus {
    pub pid: u32,
    pub nom: String,
    pub image: Option<String>,
    pub ligne: Option<String>,
}

/// Tous les programmes en cours, avec leur exécutable et leur ligne de commande quand Windows les donne.
pub(crate) fn processus_detailles() -> io::Result<Vec<Processus>> {
    let mut liste = Vec::new();
    // SÛRETÉ : instantané fermé par `Poignee` ; `entree` possédée ici avec `dwSize` renseigné.
    unsafe {
        let instantane = Poignee(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(erreur_io)?);
        let mut entree = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(instantane.0, &raw mut entree).is_ok() {
            loop {
                let nom = depuis_large(&entree.szExeFile).to_string_lossy().into_owned();
                let (image, ligne) = details_processus(entree.th32ProcessID);
                liste.push(Processus { pid: entree.th32ProcessID, nom, image, ligne });
                if Process32NextW(instantane.0, &raw mut entree).is_err() {
                    break;
                }
            }
        }
    }
    Ok(liste)
}

fn details_processus(pid: u32) -> (Option<String>, Option<String>) {
    use windows::Wdk::System::Threading::{NtQueryInformationProcess, ProcessCommandLineInformation};
    use windows::Win32::Foundation::UNICODE_STRING;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    if pid == 0 {
        return (None, None);
    }
    // SÛRETÉ : ouverture en lecture limitée ; la poignée est fermée par `Poignee`.
    let Ok(poignee) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return (None, None);
    };
    let poignee = Poignee(poignee);

    let mut chemin = vec![0u16; 32_768];
    let mut longueur = chemin.len() as u32;
    // SÛRETÉ : tampon possédé de `longueur` caractères ; Windows y écrit au plus autant.
    let image = unsafe {
        QueryFullProcessImageNameW(
            poignee.0,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(chemin.as_mut_ptr()),
            &raw mut longueur,
        )
    }
    .ok()
    .map(|()| String::from_utf16_lossy(&chemin[..(longueur as usize).min(chemin.len())]));

    // La ligne de commande : un UNICODE_STRING suivi de son texte, dans le même tampon.
    let mut tampon = vec![0u64; 8192];
    let octets = (tampon.len() * 8) as u32;
    let mut rendu = 0u32;
    // SÛRETÉ : tampon possédé et aligné de `octets` octets ; poignée ouverte avec le droit demandé.
    let statut = unsafe {
        NtQueryInformationProcess(
            poignee.0,
            ProcessCommandLineInformation,
            tampon.as_mut_ptr().cast::<c_void>(),
            octets,
            &raw mut rendu,
        )
    };
    let ligne = if statut.is_ok() {
        // SÛRETÉ : en cas de succès, le début du tampon est un UNICODE_STRING dont `Buffer`
        // pointe dans ce même tampon, sur `Length` octets ; on vérifie qu'il y reste.
        unsafe {
            let chaine = std::ptr::read_unaligned(tampon.as_ptr().cast::<UNICODE_STRING>());
            let debut = tampon.as_ptr().cast::<u8>() as usize;
            let texte = chaine.Buffer.0 as usize;
            let longueur = chaine.Length as usize;
            if texte >= debut && texte + longueur <= debut + octets as usize {
                let caracteres = std::slice::from_raw_parts(chaine.Buffer.0.cast_const(), longueur / 2);
                Some(String::from_utf16_lossy(caracteres))
            } else {
                None
            }
        }
    } else {
        None
    };
    (image, ligne)
}

/// Ce qu'est devenu un élément confié à la corbeille de Windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Issue {
    /// Dans la corbeille, à cet emplacement (`$R…`).
    Corbeille(PathBuf),
    /// Supprimé sans passer par la corbeille : ne doit jamais arriver.
    Definitif,
    /// Échec (fichier en cours d'utilisation, accès refusé…), code HRESULT.
    Echec(i32),
    /// Refusé au dernier moment par Clean (vérification juste avant le déplacement).
    Refuse,
    /// Pas traité (opération interrompue avant lui).
    NonTraite,
}

#[derive(Clone, Debug)]
pub struct ResultatRecyclage {
    pub chemin: PathBuf,
    pub issue: Issue,
}

/// Vérification refaite par Clean juste avant que Windows ne déplace chaque élément.
pub type Garde = Arc<dyn Fn(&Path) -> bool + Send + Sync>;

struct Com(bool);

impl Com {
    fn initialiser() -> io::Result<Com> {
        // SÛRETÉ : initialisation COM du fil courant, défaite dans `drop` si elle a réussi.
        let resultat = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        if resultat.is_ok() {
            Ok(Com(true))
        } else if resultat == RPC_E_CHANGED_MODE {
            Ok(Com(false))
        } else {
            Err(io::Error::other(format!("COM indisponible : {resultat:?}")))
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SÛRETÉ : appariée à un CoInitializeEx réussi sur ce même fil.
            unsafe { CoUninitialize() };
        }
    }
}

fn chemin_element(element: &IShellItem) -> Option<String> {
    // SÛRETÉ : la chaîne rendue par GetDisplayName est copiée puis libérée par CoTaskMemFree.
    unsafe {
        let texte = element.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let copie = texte.to_string().ok();
        CoTaskMemFree(Some(texte.0.cast::<c_void>().cast_const()));
        copie
    }
}

#[implement(IFileOperationProgressSink)]
struct Puits {
    attendus: HashSet<String>,
    garde: Garde,
    issues: Arc<Mutex<Vec<(String, Issue)>>>,
}

impl Puits {
    fn noter(&self, cle: String, issue: Issue) {
        if let Ok(mut issues) = self.issues.lock() {
            issues.push((cle, issue));
        }
    }
}

impl IFileOperationProgressSink_Impl for Puits_Impl {
    fn StartOperations(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Err(E_ABORT.into())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Err(E_ABORT.into())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Err(E_ABORT.into())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    /// Dernier contrôle avant que Windows ne touche à l'élément : il doit être l'un de ceux
    /// demandés, partir à la corbeille, et passer encore la garde de Clean. Sinon : abandon.
    fn PreDeleteItem(&self, drapeaux: u32, element: Ref<IShellItem>) -> windows::core::Result<()> {
        let chemin = element.as_ref().and_then(chemin_element);
        let accepte = chemin.as_ref().is_some_and(|chemin| {
            let cle = cle_shell(Path::new(chemin));
            self.attendus.contains(&cle)
                && drapeaux & (TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32) != 0
                && (self.garde)(Path::new(chemin))
        });
        if accepte {
            Ok(())
        } else {
            let cle = chemin.map(|c| cle_shell(Path::new(&c))).unwrap_or_default();
            self.noter(cle, Issue::Refuse);
            Err(E_ABORT.into())
        }
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        element: Ref<IShellItem>,
        resultat: HRESULT,
        nouveau: Ref<IShellItem>,
    ) -> windows::core::Result<()> {
        let cle = element.as_ref().and_then(chemin_element).map(|c| cle_shell(Path::new(&c))).unwrap_or_default();
        let issue = if resultat.is_err() {
            Issue::Echec(resultat.0)
        } else {
            match nouveau.as_ref() {
                Some(nouveau) => Issue::Corbeille(chemin_element(nouveau).map(PathBuf::from).unwrap_or_default()),
                None => Issue::Definitif,
            }
        };
        self.noter(cle, issue);
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Err(E_ABORT.into())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> windows::core::Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
}

/// Confie des éléments à la corbeille de Windows (IFileOperation), un résultat par élément,
/// dans l'ordre reçu.
pub(crate) fn recycler(chemins: &[PathBuf], garde: Garde) -> io::Result<Vec<ResultatRecyclage>> {
    let _com = Com::initialiser()?;
    let issues = Arc::new(Mutex::new(Vec::new()));
    let attendus: HashSet<String> = chemins.iter().map(|c| cle_shell(c)).collect();
    let puits: IFileOperationProgressSink = Puits { attendus, garde, issues: Arc::clone(&issues) }.into();
    let mut non_crees = HashSet::new();
    let mut refuses: HashMap<String, i32> = HashMap::new();
    // SÛRETÉ : objets COM créés et utilisés sur ce fil, après CoInitializeEx ; chaque chaîne
    // passée est terminée par zéro et vit pendant son appel.
    unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL).map_err(erreur_io)?;
        operation.SetOperationFlags(FILEOPERATION_FLAGS(DRAPEAUX_CORBEILLE)).map_err(erreur_io)?;
        let jeton = operation.Advise(&puits).map_err(erreur_io)?;
        let mut prevus = 0;
        for chemin in chemins {
            let nom = large(chemin_shell(chemin).as_os_str());
            match SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(nom.as_ptr()), None::<&IBindCtx>) {
                // Un élément que Windows refuse d'inscrire ne retient pas les autres.
                Ok(element) => match operation.DeleteItem(&element, None) {
                    Ok(()) => prevus += 1,
                    Err(e) => {
                        refuses.insert(cle_shell(chemin), e.code().0);
                    }
                },
                Err(_) => {
                    non_crees.insert(cle_shell(chemin));
                }
            }
        }
        if prevus > 0 {
            let _ = operation.PerformOperations();
        }
        let _ = operation.Unadvise(jeton);
    }
    let issues = issues.lock().map_err(|_| io::Error::other("journal des issues inaccessible"))?.clone();
    Ok(chemins
        .iter()
        .map(|chemin| {
            let cle = cle_shell(chemin);
            let issue = if non_crees.contains(&cle) {
                Issue::Echec(0x8007_0002_u32 as i32)
            } else if let Some(code) = refuses.get(&cle) {
                Issue::Echec(*code)
            } else if issues.iter().any(|(c, issue)| *c == cle && *issue == Issue::Refuse) {
                // Un refus de la garde est suivi d'un PostDeleteItem en échec (E_ABORT) :
                // c'est le refus qui compte.
                Issue::Refuse
            } else {
                issues.iter().rev().find(|(c, _)| *c == cle).map(|(_, issue)| issue.clone()).unwrap_or(Issue::NonTraite)
            };
            ResultatRecyclage { chemin: chemin.clone(), issue }
        })
        .collect())
}
