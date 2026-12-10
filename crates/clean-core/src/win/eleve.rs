//! Aide élevée du scan rapide (spec 006, ADR 0005) côté Windows : le tube nommé réservé à
//! l'utilisateur courant, le lancement par l'invite UAC, le hasard.

use std::ffi::{OsStr, c_void};
use std::io;
use std::path::Path;

use windows::Win32::Foundation::{
    ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree, WAIT_OBJECT_0,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_INBOUND, ReadFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, GetExitCodeProcess, GetProcessId, OpenProcessToken, WaitForMultipleObjects,
    WaitForSingleObject,
};
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
use windows::core::{PCWSTR, PWSTR};

use super::{Com, Poignee, erreur_io, large};

/// Code de Windows quand l'utilisateur refuse l'invite UAC.
pub(crate) const ERREUR_ANNULEE: i32 = 1223;

/// Un processus lancé, dont on garde la poignée.
pub(crate) struct Processus {
    poignee: Poignee,
    pub pid: u32,
}

impl Processus {
    /// Attend sa fin ; vrai s'il s'est terminé dans le délai.
    pub(crate) fn attendre_fin(&self, delai_ms: u32) -> bool {
        // SÛRETÉ : poignée de processus valide, gardée par `self`.
        unsafe { WaitForSingleObject(self.poignee.0, delai_ms) == WAIT_OBJECT_0 }
    }

    /// Code de sortie d'un processus terminé.
    pub(crate) fn code_sortie(&self) -> Option<u32> {
        let mut code = 0u32;
        // SÛRETÉ : poignée de processus valide, gardée par `self` ; `code` vit pendant l'appel.
        unsafe { GetExitCodeProcess(self.poignee.0, &raw mut code) }.ok()?;
        Some(code)
    }
}

/// Lance l'assistant d'un éditeur, **visible**, sans verbe : si son manifeste demande des droits,
/// c'est Windows qui ouvre l'invite UAC. Clean ne demande jamais l'élévation lui-même ici.
pub(crate) fn lancer_visible(exe: &Path, parametres: &str) -> io::Result<Processus> {
    let _com = Com::initialiser();
    let fichier = large(exe.as_os_str());
    let arguments = large(OsStr::new(parametres));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpFile: PCWSTR(fichier.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SÛRETÉ : `info` et les chaînes UTF-16 terminées par zéro qu'il désigne vivent pendant
    // l'appel, qui ne rend la main qu'une fois le processus lancé (`SEE_MASK_NOASYNC`).
    unsafe { ShellExecuteExW(&raw mut info) }.map_err(erreur_io)?;
    if info.hProcess.is_invalid() {
        return Err(io::Error::other("assistant introuvable"));
    }
    let poignee = Poignee(info.hProcess);
    // SÛRETÉ : poignée de processus valide, rendue par ShellExecuteExW et gardée par `poignee`.
    let pid = unsafe { GetProcessId(poignee.0) };
    Ok(Processus { poignee, pid })
}

/// Lance `exe` avec `parametres`, par l'invite UAC si `eleve` (verbe `runas`). Rend une erreur
/// de code [`ERREUR_ANNULEE`] si l'utilisateur refuse.
pub(crate) fn lancer(exe: &Path, parametres: &str, eleve: bool) -> io::Result<Processus> {
    let _com = Com::initialiser();
    let fichier = large(exe.as_os_str());
    let arguments = large(OsStr::new(parametres));
    let verbe = large(OsStr::new("runas"));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: if eleve { PCWSTR(verbe.as_ptr()) } else { PCWSTR::null() },
        lpFile: PCWSTR(fichier.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SÛRETÉ : `info` et les chaînes UTF-16 terminées par zéro qu'il désigne vivent pendant
    // l'appel, qui ne rend la main qu'une fois le processus lancé (`SEE_MASK_NOASYNC`).
    unsafe { ShellExecuteExW(&raw mut info) }.map_err(erreur_io)?;
    if info.hProcess.is_invalid() {
        return Err(io::Error::other("processus d’aide introuvable"));
    }
    let poignee = Poignee(info.hProcess);
    // SÛRETÉ : poignée de processus valide, rendue par ShellExecuteExW et gardée par `poignee`.
    let pid = unsafe { GetProcessId(poignee.0) };
    Ok(Processus { poignee, pid })
}

/// Lit une information du jeton de ce processus dans un tampon aligné.
fn info_jeton(classe: windows::Win32::Security::TOKEN_INFORMATION_CLASS) -> io::Result<Vec<u64>> {
    let mut jeton = HANDLE::default();
    // SÛRETÉ : pseudo-poignée du processus courant ; `jeton` reçoit une poignée fermée par `Poignee`.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut jeton) }.map_err(erreur_io)?;
    let jeton = Poignee(jeton);
    let mut taille = 0u32;
    // SÛRETÉ : premier appel sans tampon pour connaître la taille ; l'erreur attendue est ignorée.
    let _ = unsafe { GetTokenInformation(jeton.0, classe, None, 0, &raw mut taille) };
    let mut tampon = vec![0u64; (taille as usize).div_ceil(8).max(1)];
    // SÛRETÉ : `tampon` aligné sur 8 octets, d'au moins `taille` octets, possédé ici.
    unsafe {
        GetTokenInformation(
            jeton.0,
            classe,
            Some(tampon.as_mut_ptr().cast::<c_void>()),
            (tampon.len() * 8) as u32,
            &raw mut taille,
        )
    }
    .map_err(erreur_io)?;
    Ok(tampon)
}

/// Identifiant de sécurité (SID) de l'utilisateur courant, en texte (« S-1-5-21-… »).
pub(crate) fn sid_utilisateur() -> io::Result<String> {
    let tampon = info_jeton(TokenUser)?;
    // SÛRETÉ : le tampon, aligné et assez grand, contient un TOKEN_USER rempli par Windows, dont
    // le SID pointe dans ce même tampon, vivant pendant la conversion.
    let utilisateur = unsafe { &*tampon.as_ptr().cast::<TOKEN_USER>() };
    let mut texte = PWSTR::null();
    // SÛRETÉ : SID valide (ci-dessus) ; `texte` reçoit une chaîne libérée par LocalFree ci-dessous.
    unsafe { ConvertSidToStringSidW(utilisateur.User.Sid, &raw mut texte) }.map_err(erreur_io)?;
    // SÛRETÉ : `texte` est une chaîne terminée par zéro allouée par Windows, lue puis libérée une fois.
    let sid = unsafe { texte.to_string() }.map_err(|_| io::Error::other("SID illisible"));
    // SÛRETÉ : mémoire allouée par ConvertSidToStringSidW, libérée une seule fois.
    unsafe {
        LocalFree(Some(HLOCAL(texte.0.cast())));
    }
    sid
}

/// Octets tirés au hasard par le générateur du système.
pub(crate) fn hasard(tampon: &mut [u8]) -> io::Result<()> {
    // SÛRETÉ : `tampon` possédé par l'appelant, sa longueur est passée par la tranche.
    let statut = unsafe { BCryptGenRandom(None, tampon, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if statut.is_ok() { Ok(()) } else { Err(io::Error::other(format!("hasard indisponible ({:#x})", statut.0))) }
}

/// Serveur d'un tube nommé en lecture, réservé à l'utilisateur courant, un seul client, pas de
/// client distant.
pub(crate) struct Tube {
    poignee: Poignee,
    evenement: Poignee,
}

// SÛRETÉ : les poignées Windows peuvent être utilisées depuis n'importe quel fil ; le tube n'est
// lu que par un fil à la fois (`&mut self`).
unsafe impl Send for Tube {}

impl Tube {
    pub(crate) fn creer(nom: &str) -> io::Result<Tube> {
        let sddl = format!("D:P(A;;GA;;;{})", sid_utilisateur()?);
        let sddl = large(OsStr::new(&sddl));
        let mut descripteur = PSECURITY_DESCRIPTOR::default();
        // SÛRETÉ : `sddl` terminé par zéro ; `descripteur` reçoit une mémoire libérée par LocalFree.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl.as_ptr()),
                SDDL_REVISION_1,
                &raw mut descripteur,
                None,
            )
        }
        .map_err(erreur_io)?;
        let attributs = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descripteur.0,
            bInheritHandle: false.into(),
        };
        let chemin = large(OsStr::new(&format!(r"\\.\pipe\{nom}")));
        // SÛRETÉ : `chemin` terminé par zéro ; `attributs` et le descripteur vivent pendant l'appel.
        let poignee = unsafe {
            CreateNamedPipeW(
                PCWSTR(chemin.as_ptr()),
                PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                0,
                1 << 20,
                0,
                Some(&raw const attributs),
            )
        };
        let erreur = io::Error::last_os_error();
        // SÛRETÉ : mémoire allouée par la conversion SDDL, libérée une seule fois, après usage.
        unsafe {
            LocalFree(Some(HLOCAL(descripteur.0)));
        }
        if poignee.is_invalid() {
            return Err(erreur);
        }
        let poignee = Poignee(poignee);
        // SÛRETÉ : événement anonyme à réinitialisation manuelle, fermé par `Poignee`.
        let evenement = Poignee(unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.map_err(erreur_io)?);
        Ok(Tube { poignee, evenement })
    }

    fn chevauchement(&self) -> OVERLAPPED {
        OVERLAPPED { hEvent: self.evenement.0, ..Default::default() }
    }

    /// Attend que `processus` se connecte, au plus `delai_ms`. Un client dont l'identifiant de
    /// processus n'est pas celui attendu est rejeté.
    pub(crate) fn attendre_client(&self, pid: u32, processus: Option<&Processus>, delai_ms: u32) -> io::Result<()> {
        let mut ov = self.chevauchement();
        // SÛRETÉ : `ov` vit jusqu'à la fin de l'opération : on attend son achèvement (ou on
        // l'annule et on attend) avant de rendre la main.
        let connexion = unsafe { ConnectNamedPipe(self.poignee.0, Some(&raw mut ov)) };
        match connexion {
            Ok(()) => {}
            Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => {}
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
                let mut attentes = vec![self.evenement.0];
                if let Some(p) = processus {
                    attentes.push(p.poignee.0);
                }
                // SÛRETÉ : poignées valides, gardées par `self` et `processus`.
                let issue = unsafe { WaitForMultipleObjects(&attentes, false, delai_ms) };
                if issue != WAIT_OBJECT_0 {
                    // SÛRETÉ : annule l'attente en cours sur ce tube, puis attend sa fin pour `ov`.
                    unsafe {
                        let _ = CancelIoEx(self.poignee.0, Some(&raw const ov));
                        let mut n = 0u32;
                        let _ = GetOverlappedResult(self.poignee.0, &raw const ov, &raw mut n, true);
                    }
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "l’aide ne s’est pas connectée"));
                }
                let mut n = 0u32;
                // SÛRETÉ : l'opération est terminée ; `ov` est encore vivant.
                unsafe { GetOverlappedResult(self.poignee.0, &raw const ov, &raw mut n, false) }.map_err(erreur_io)?;
            }
            Err(e) => return Err(erreur_io(e)),
        }
        let mut client = 0u32;
        // SÛRETÉ : tube connecté ; `client` vit pendant l'appel.
        unsafe { GetNamedPipeClientProcessId(self.poignee.0, &raw mut client) }.map_err(erreur_io)?;
        if client != pid {
            // SÛRETÉ : déconnecte le client inattendu de ce tube.
            unsafe {
                let _ = DisconnectNamedPipe(self.poignee.0);
            }
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("client inattendu sur le tube (processus {client}, attendu {pid})"),
            ));
        }
        Ok(())
    }

    /// Lit ce qui arrive, au plus `delai_ms` d'attente ; `Ok(0)` quand l'aide a fermé le tube.
    pub(crate) fn lire(&mut self, tampon: &mut [u8], delai_ms: u32) -> io::Result<usize> {
        let mut ov = self.chevauchement();
        let mut lus = 0u32;
        // SÛRETÉ : `tampon` et `ov` vivent jusqu'à la fin de l'opération : on attend son
        // achèvement (ou on l'annule et on attend) avant de rendre la main.
        let lecture = unsafe { ReadFile(self.poignee.0, Some(tampon), None, Some(&raw mut ov)) };
        match lecture {
            Ok(()) => {}
            Err(e) if e.code() == ERROR_BROKEN_PIPE.to_hresult() => return Ok(0),
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
                // SÛRETÉ : événement valide, gardé par `self`.
                if unsafe { WaitForSingleObject(self.evenement.0, delai_ms) } != WAIT_OBJECT_0 {
                    // SÛRETÉ : annule la lecture en cours, puis attend sa fin pour libérer `ov` et `tampon`.
                    unsafe {
                        let _ = CancelIoEx(self.poignee.0, Some(&raw const ov));
                        let _ = GetOverlappedResult(self.poignee.0, &raw const ov, &raw mut lus, true);
                    }
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "l’aide ne répond plus"));
                }
            }
            Err(e) => return Err(erreur_io(e)),
        }
        // SÛRETÉ : l'opération est terminée ; `ov` est encore vivant.
        match unsafe { GetOverlappedResult(self.poignee.0, &raw const ov, &raw mut lus, false) } {
            Ok(()) => Ok(lus as usize),
            Err(e) if e.code() == ERROR_BROKEN_PIPE.to_hresult() => Ok(0),
            Err(e) => Err(erreur_io(e)),
        }
    }
}
