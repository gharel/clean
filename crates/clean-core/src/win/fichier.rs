//! Ce que Windows sait d'un exécutable ou d'un raccourci (spec 011) : l'éditeur déclaré dans les
//! informations de version, et la cible d'un raccourci `.lnk`. Lecture seule.

use std::ffi::{OsStr, c_void};
use std::path::{Path, PathBuf};

use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
use windows::core::{Interface, PCWSTR};

use super::{Com, depuis_large, large};

fn texte_version(bloc: &[u8], chemin: &str) -> Option<String> {
    let chemin = large(OsStr::new(chemin));
    let mut valeur: *mut c_void = std::ptr::null_mut();
    let mut longueur = 0u32;
    // SÛRETÉ : `bloc` est le bloc rendu par GetFileVersionInfoW, vivant pendant l'appel ; le
    // pointeur rendu pointe dans ce bloc et `longueur` caractères y sont lisibles.
    unsafe {
        if !VerQueryValueW(bloc.as_ptr().cast(), PCWSTR(chemin.as_ptr()), &raw mut valeur, &raw mut longueur).as_bool()
            || valeur.is_null()
            || longueur == 0
        {
            return None;
        }
        let tranche = std::slice::from_raw_parts(valeur.cast::<u16>(), longueur as usize);
        let t = depuis_large(tranche).to_string_lossy().trim().to_string();
        (!t.is_empty()).then_some(t)
    }
}

/// L'éditeur (`CompanyName`) d'un exécutable, dans la première langue déclarée.
pub(crate) fn editeur(exe: &Path) -> Option<String> {
    let nom = large(exe.as_os_str());
    // SÛRETÉ : chaîne terminée par zéro ; la taille rendue sert à allouer le tampon passé ensuite.
    let taille = unsafe { GetFileVersionInfoSizeW(PCWSTR(nom.as_ptr()), None) };
    if taille == 0 || taille > 4 << 20 {
        return None;
    }
    let mut bloc = vec![0u8; taille as usize];
    // SÛRETÉ : `bloc` possédé ici, de `taille` octets.
    unsafe { GetFileVersionInfoW(PCWSTR(nom.as_ptr()), None, taille, bloc.as_mut_ptr().cast()) }.ok()?;

    let mut traduction: *mut c_void = std::ptr::null_mut();
    let mut longueur = 0u32;
    let chemin = large(OsStr::new(r"\VarFileInfo\Translation"));
    // SÛRETÉ : comme dans `texte_version` ; la table contient des paires de u16.
    let langues: Vec<(u16, u16)> = unsafe {
        if VerQueryValueW(bloc.as_ptr().cast(), PCWSTR(chemin.as_ptr()), &raw mut traduction, &raw mut longueur)
            .as_bool()
            && !traduction.is_null()
        {
            std::slice::from_raw_parts(traduction.cast::<u16>(), longueur as usize / 2)
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[langue, page]| (langue, page))
                .collect()
        } else {
            Vec::new()
        }
    };
    langues.iter().chain([(0x0409, 0x04B0), (0x0409, 0x04E4), (0x040C, 0x04B0)].iter()).find_map(|(langue, page)| {
        texte_version(&bloc, &format!(r"\StringFileInfo\{langue:04x}{page:04x}\CompanyName"))
    })
}

/// La cible et les arguments d'un raccourci `.lnk` (variables d'environnement développées).
pub(crate) fn raccourci(lnk: &Path) -> Option<(PathBuf, String)> {
    let _com = Com::initialiser().ok()?;
    let nom = large(lnk.as_os_str());
    // SÛRETÉ : objets COM créés et utilisés sur ce fil, après l'initialisation de COM ; les
    // tampons sont possédés ici et leur taille est passée.
    unsafe {
        let lien: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let fichier: IPersistFile = lien.cast().ok()?;
        fichier.Load(PCWSTR(nom.as_ptr()), STGM_READ).ok()?;
        let mut cible = vec![0u16; 32_768];
        lien.GetPath(&mut cible, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        let mut arguments = vec![0u16; 32_768];
        let _ = lien.GetArguments(&mut arguments);
        let cible = depuis_large(&cible).to_string_lossy().into_owned();
        if cible.is_empty() {
            return None;
        }
        let cible = super::registre::developper(&cible);
        Some((PathBuf::from(cible), depuis_large(&arguments).to_string_lossy().into_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editeur_d_un_outil_de_windows() {
        let exe = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\notepad.exe");
        let e = editeur(&exe).unwrap_or_default();
        assert!(e.contains("Microsoft"), "{e}");
        assert_eq!(editeur(Path::new(r"C:\fichier-qui-n-existe-pas.exe")), None);
    }

    #[test]
    fn raccourci_absent() {
        assert_eq!(raccourci(Path::new(r"C:\raccourci-qui-n-existe-pas.lnk")), None);
    }
}
