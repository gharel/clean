//! Lecture d'une clé du registre en une fois (specs 010 et 011), et les seules écritures que Clean
//! fait hors des réglages : une valeur binaire `StartupApproved` (spec 011, ADR 0007), et le
//! retrait ou la remise d'une valeur `Run` de l'utilisateur dont le programme est introuvable
//! (spec 032, ADR 0013).
//!
//! Aucune fonction de ce module ne supprime une clé. Le retrait d'une valeur est limité aux clés
//! de [`RETRAIT_PERMIS`], sous `HKEY_CURRENT_USER` seulement.

use std::ffi::OsStr;
use std::io;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, FILETIME};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::{
    HKEY, KEY_READ, REG_BINARY, REG_DWORD, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegDeleteKeyValueW,
    RegEnumValueW, RegOpenKeyExW, RegQueryInfoKeyW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::{PCWSTR, PWSTR};

use super::{Ruche, depuis_large, large, ruche};

/// Une valeur lue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Valeur {
    Texte(String),
    Nombre(u32),
    Octets(Vec<u8>),
    Autre,
}

/// Les valeurs d'une clé et la date de sa dernière écriture (FILETIME, en centaines de ns).
#[derive(Debug, Clone, Default)]
pub(crate) struct Cle {
    pub valeurs: Vec<(String, Valeur)>,
    pub modifiee: u64,
}

impl Cle {
    fn valeur(&self, nom: &str) -> Option<&Valeur> {
        self.valeurs.iter().find(|(n, _)| n.eq_ignore_ascii_case(nom)).map(|(_, v)| v)
    }

    /// Valeur texte non vide.
    pub fn texte(&self, nom: &str) -> Option<String> {
        match self.valeur(nom) {
            Some(Valeur::Texte(t)) if !t.trim().is_empty() => Some(t.trim().to_string()),
            _ => None,
        }
    }

    /// Valeur DWORD (ou texte qui contient un nombre, ce que certains installateurs écrivent).
    pub fn nombre(&self, nom: &str) -> Option<u32> {
        match self.valeur(nom) {
            Some(Valeur::Nombre(n)) => Some(*n),
            Some(Valeur::Texte(t)) => t.trim().parse().ok(),
            _ => None,
        }
    }
}

struct CleOuverte(HKEY);

impl Drop for CleOuverte {
    fn drop(&mut self) {
        // SÛRETÉ : la clé a été ouverte par RegOpenKeyExW et n'est refermée qu'ici.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn ouvrir(r: Ruche, chemin: &str, acces: windows::Win32::System::Registry::REG_SAM_FLAGS) -> io::Result<CleOuverte> {
    let chemin = large(OsStr::new(chemin));
    let mut cle = HKEY::default();
    // SÛRETÉ : chaîne terminée par zéro ; `cle` reçoit la clé ouverte, refermée par `CleOuverte`.
    let resultat = unsafe { RegOpenKeyExW(ruche(r), PCWSTR(chemin.as_ptr()), None, acces, &raw mut cle) };
    if resultat == ERROR_SUCCESS { Ok(CleOuverte(cle)) } else { Err(io::Error::from_raw_os_error(resultat.0 as i32)) }
}

pub(crate) fn developper(texte: &str) -> String {
    let source = large(OsStr::new(texte));
    let mut tampon = vec![0u16; 4096];
    // SÛRETÉ : chaîne terminée par zéro ; `tampon` possédé ici, sa taille en caractères est passée.
    let n = unsafe { ExpandEnvironmentStringsW(PCWSTR(source.as_ptr()), Some(&mut tampon)) } as usize;
    if n == 0 || n > tampon.len() {
        return texte.to_string();
    }
    depuis_large(&tampon[..n]).to_string_lossy().into_owned()
}

fn decoder(genre: REG_VALUE_TYPE, donnees: &[u8]) -> Valeur {
    let texte = || {
        let unites: Vec<u16> = donnees.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        depuis_large(&unites).to_string_lossy().into_owned()
    };
    match genre {
        REG_SZ => Valeur::Texte(texte()),
        REG_EXPAND_SZ => Valeur::Texte(developper(&texte())),
        REG_DWORD if donnees.len() >= 4 => {
            Valeur::Nombre(u32::from_le_bytes([donnees[0], donnees[1], donnees[2], donnees[3]]))
        }
        REG_BINARY => Valeur::Octets(donnees.to_vec()),
        _ => Valeur::Autre,
    }
}

/// Lit toutes les valeurs d'une clé (lecture seule) ; `None` si elle n'existe pas.
pub(crate) fn lire_cle(r: Ruche, chemin: &str) -> Option<Cle> {
    let cle = ouvrir(r, chemin, KEY_READ).ok()?;
    let mut modifiee = FILETIME::default();
    let mut nom_max = 0u32;
    let mut donnees_max = 0u32;
    // SÛRETÉ : clé ouverte ; seules les sorties demandées sont passées, possédées ici.
    unsafe {
        let _ = RegQueryInfoKeyW(
            cle.0,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(&raw mut nom_max),
            Some(&raw mut donnees_max),
            None,
            Some(&raw mut modifiee),
        );
    }
    let mut resultat = Cle {
        valeurs: Vec::new(),
        modifiee: (u64::from(modifiee.dwHighDateTime) << 32) | u64::from(modifiee.dwLowDateTime),
    };
    let mut index = 0u32;
    let mut nom = vec![0u16; nom_max as usize + 2];
    let mut donnees = vec![0u8; donnees_max as usize + 2];
    loop {
        let mut longueur_nom = nom.len() as u32;
        let mut longueur_donnees = donnees.len() as u32;
        let mut genre = 0u32;
        // SÛRETÉ : `nom` et `donnees` possédés ici, leurs tailles (caractères, octets) sont passées.
        let r = unsafe {
            RegEnumValueW(
                cle.0,
                index,
                Some(PWSTR(nom.as_mut_ptr())),
                &raw mut longueur_nom,
                None,
                Some(&raw mut genre),
                Some(donnees.as_mut_ptr()),
                Some(&raw mut longueur_donnees),
            )
        };
        if r == ERROR_NO_MORE_ITEMS {
            break;
        }
        if r == ERROR_MORE_DATA {
            // Une valeur a grossi entre les deux appels : on agrandit et on relit la même.
            nom.resize(nom.len() * 2, 0);
            donnees.resize(donnees.len() * 2 + 1024, 0);
            continue;
        }
        if r != ERROR_SUCCESS {
            break;
        }
        let n = depuis_large(&nom[..longueur_nom as usize]).to_string_lossy().into_owned();
        let v = decoder(REG_VALUE_TYPE(genre), &donnees[..longueur_donnees as usize]);
        resultat.valeurs.push((n, v));
        index += 1;
    }
    Some(resultat)
}

/// Écrit une valeur binaire (seul usage : l'état `StartupApproved` d'une entrée de démarrage).
pub(crate) fn ecrire_octets(r: Ruche, chemin: &str, nom: &str, octets: &[u8]) -> io::Result<()> {
    use windows::Win32::System::Registry::{KEY_WRITE, REG_OPTION_NON_VOLATILE, RegCreateKeyExW};
    let chemin_large = large(OsStr::new(chemin));
    let nom = large(OsStr::new(nom));
    let mut cle = HKEY::default();
    // SÛRETÉ : chaînes terminées par zéro ; la clé (créée si `StartupApproved\…` n'existe pas
    // encore, comme le fait le Gestionnaire des tâches) est refermée par `CleOuverte`.
    let resultat = unsafe {
        RegCreateKeyExW(
            ruche(r),
            PCWSTR(chemin_large.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &raw mut cle,
            None,
        )
    };
    if resultat != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(resultat.0 as i32));
    }
    let cle = CleOuverte(cle);
    // SÛRETÉ : clé ouverte en écriture ; `octets` est une tranche vivante.
    let resultat = unsafe { RegSetValueExW(cle.0, PCWSTR(nom.as_ptr()), None, REG_BINARY, Some(octets)) };
    if resultat == ERROR_SUCCESS { Ok(()) } else { Err(io::Error::from_raw_os_error(resultat.0 as i32)) }
}

/// Les seules clés où Clean retire une valeur (ADR 0013), sous `HKEY_CURRENT_USER` seulement :
/// la clé `Run` de l'utilisateur et l'état `StartupApproved` qui l'accompagne.
pub(crate) const RETRAIT_PERMIS: [&str; 2] = [
    r"Software\Microsoft\Windows\CurrentVersion\Run",
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
];

/// Une valeur lue telle quelle : son type (`REG_SZ` = 1, `REG_EXPAND_SZ` = 2…) et ses octets,
/// sans développer les variables.
pub(crate) fn lire_brute(r: Ruche, chemin: &str, nom: &str) -> Option<(u32, Vec<u8>)> {
    let cle = ouvrir(r, chemin, KEY_READ).ok()?;
    let nom = large(OsStr::new(nom));
    let mut taille = 0u32;
    let mut genre = REG_VALUE_TYPE(0);
    // SÛRETÉ : clé ouverte, nom terminé par zéro ; premier appel pour la taille seulement.
    let r = unsafe {
        RegQueryValueExW(cle.0, PCWSTR(nom.as_ptr()), None, Some(&raw mut genre), None, Some(&raw mut taille))
    };
    if r != ERROR_SUCCESS {
        return None;
    }
    let mut donnees = vec![0u8; taille as usize];
    // SÛRETÉ : `donnees` possédé ici, de la taille annoncée par l'appel précédent.
    let r = unsafe {
        RegQueryValueExW(
            cle.0,
            PCWSTR(nom.as_ptr()),
            None,
            Some(&raw mut genre),
            Some(donnees.as_mut_ptr()),
            Some(&raw mut taille),
        )
    };
    if r != ERROR_SUCCESS {
        return None;
    }
    donnees.truncate(taille as usize);
    Some((genre.0, donnees))
}

/// Retire **une** valeur d'une clé de [`RETRAIT_PERMIS`], sous `HKEY_CURRENT_USER` (ADR 0013).
/// Toute autre clé ou ruche est refusée. Une valeur déjà absente n'est pas une erreur.
pub(crate) fn retirer_valeur(r: Ruche, chemin: &str, nom: &str) -> io::Result<()> {
    if !matches!(r, Ruche::Utilisateur) || !RETRAIT_PERMIS.iter().any(|p| p.eq_ignore_ascii_case(chemin)) {
        return Err(io::Error::other("Clean ne retire une valeur que de la clé Run de votre compte"));
    }
    if nom.is_empty() {
        return Err(io::Error::other("la valeur par défaut n'est jamais retirée"));
    }
    let chemin = large(OsStr::new(chemin));
    let nom = large(OsStr::new(nom));
    // SÛRETÉ : chaînes terminées par zéro, vivantes pendant l'appel ; une seule valeur est visée.
    let r = unsafe { RegDeleteKeyValueW(ruche(r), PCWSTR(chemin.as_ptr()), PCWSTR(nom.as_ptr())) };
    if r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(io::Error::from_raw_os_error(r.0 as i32)) }
}

/// Réécrit une valeur texte retirée par Clean (`REG_SZ` ou `REG_EXPAND_SZ`), à l'identique.
/// Refusé si une valeur du même nom existe déjà : rien n'est écrasé.
pub(crate) fn remettre_texte(r: Ruche, chemin: &str, nom: &str, genre: u32, donnees: &[u8]) -> io::Result<()> {
    if !matches!(r, Ruche::Utilisateur) || !RETRAIT_PERMIS[0].eq_ignore_ascii_case(chemin) {
        return Err(io::Error::other("Clean ne remet une valeur que dans la clé Run de votre compte"));
    }
    if genre != REG_SZ.0 && genre != REG_EXPAND_SZ.0 {
        return Err(io::Error::other("seule une valeur texte se remet"));
    }
    if lire_brute(r, chemin, nom).is_some() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "une valeur du même nom existe déjà"));
    }
    use windows::Win32::System::Registry::KEY_SET_VALUE;
    let cle = ouvrir(r, chemin, KEY_SET_VALUE)?;
    let nom = large(OsStr::new(nom));
    // SÛRETÉ : clé ouverte en écriture ; `donnees` est une tranche vivante.
    let resultat = unsafe { RegSetValueExW(cle.0, PCWSTR(nom.as_ptr()), None, REG_VALUE_TYPE(genre), Some(donnees)) };
    if resultat == ERROR_SUCCESS { Ok(()) } else { Err(io::Error::from_raw_os_error(resultat.0 as i32)) }
}

/// Décodage d'une donnée brute, pour les tests.
#[cfg(test)]
fn decoder_pour_essai(genre: u32, donnees: &[u8]) -> Valeur {
    decoder(REG_VALUE_TYPE(genre), donnees)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodage() {
        let texte: Vec<u8> = "Éditeur\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(decoder_pour_essai(REG_SZ.0, &texte), Valeur::Texte("Éditeur".into()));
        assert_eq!(decoder_pour_essai(REG_DWORD.0, &[1, 0, 0, 0]), Valeur::Nombre(1));
        assert_eq!(decoder_pour_essai(REG_DWORD.0, &[1]), Valeur::Autre);
        assert_eq!(decoder_pour_essai(REG_BINARY.0, &[3, 0]), Valeur::Octets(vec![3, 0]));
    }

    #[test]
    fn lecture_reelle_en_lecture_seule() {
        // Une clé que tout Windows 11 possède.
        let cle = lire_cle(Ruche::Machine, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").expect("clé de Windows");
        assert!(cle.texte("ProductName").is_some());
        assert!(cle.modifiee > 0);
        assert!(lire_cle(Ruche::Utilisateur, r"Software\Clean-cle-qui-n-existe-pas").is_none());
        assert!(lire_brute(Ruche::Machine, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "ProductName").is_some());
    }

    /// Le retrait d'une valeur est refusé hors de la clé Run de l'utilisateur, sans rien toucher.
    #[test]
    fn retrait_limite_a_la_cle_run_de_l_utilisateur() {
        assert!(retirer_valeur(Ruche::Machine, RETRAIT_PERMIS[0], "x").is_err());
        assert!(retirer_valeur(Ruche::Utilisateur, r"Software\Microsoft\Windows\CurrentVersion\RunOnce", "x").is_err());
        assert!(retirer_valeur(Ruche::Utilisateur, r"Software\Classes", "x").is_err());
        assert!(retirer_valeur(Ruche::Utilisateur, RETRAIT_PERMIS[0], "").is_err());
        assert!(remettre_texte(Ruche::Utilisateur, RETRAIT_PERMIS[0], "x", REG_BINARY.0, &[]).is_err());
        assert!(remettre_texte(Ruche::Machine, RETRAIT_PERMIS[0], "x", REG_SZ.0, &[]).is_err());
    }
}
