//! Lecture brute d'un volume NTFS pour le scan rapide (spec 006). **Lecture seule** : le volume
//! n'est ouvert qu'avec le droit de lire, et ce module ne contient aucun appel d'écriture ; un
//! test lit ce fichier pour le vérifier.

use std::ffi::OsStr;
use std::io;

use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    ReadFile,
};
use windows::Win32::System::IO::{DeviceIoControl, OVERLAPPED};
use windows::Win32::System::Ioctl::{FSCTL_GET_NTFS_VOLUME_DATA, NTFS_VOLUME_DATA_BUFFER};
use windows::core::PCWSTR;

use super::{Poignee, erreur_io, large};

/// Un volume ouvert en lecture seule.
pub(crate) struct Volume(Poignee);

/// Ce qu'il faut savoir de NTFS pour lire la MFT.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Geometrie {
    pub octets_par_secteur: u64,
    pub octets_par_cluster: u64,
    pub octets_par_enregistrement: u64,
    pub debut_mft: u64,
    pub taille_valide_mft: u64,
}

/// Ouvre `\\.\X:` avec le seul droit de lire (refusé sans droits administrateur).
pub(crate) fn ouvrir(lettre: char) -> io::Result<Volume> {
    if !lettre.is_ascii_alphabetic() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "lettre de volume invalide"));
    }
    let nom = large(OsStr::new(&format!(r"\\.\{}:", lettre.to_ascii_uppercase())));
    // SÛRETÉ : `nom` est une chaîne UTF-16 terminée par zéro, vivante pendant l'appel ; seul le
    // droit de lecture est demandé.
    let poignee = unsafe {
        CreateFileW(
            PCWSTR(nom.as_ptr()),
            GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .map_err(erreur_io)?;
    Ok(Volume(Poignee(poignee)))
}

/// Géométrie NTFS du volume (`FSCTL_GET_NTFS_VOLUME_DATA`, une simple question au pilote).
pub(crate) fn geometrie(v: &Volume) -> io::Result<Geometrie> {
    let mut donnees = NTFS_VOLUME_DATA_BUFFER::default();
    let mut rendus = 0u32;
    // SÛRETÉ : `donnees` est possédé ici et sa taille exacte est passée ; aucun tampon d'entrée.
    unsafe {
        DeviceIoControl(
            v.0.0,
            FSCTL_GET_NTFS_VOLUME_DATA,
            None,
            0,
            Some((&raw mut donnees).cast()),
            std::mem::size_of::<NTFS_VOLUME_DATA_BUFFER>() as u32,
            Some(&raw mut rendus),
            None,
        )
    }
    .map_err(erreur_io)?;
    Ok(Geometrie {
        octets_par_secteur: u64::from(donnees.BytesPerSector),
        octets_par_cluster: u64::from(donnees.BytesPerCluster),
        octets_par_enregistrement: u64::from(donnees.BytesPerFileRecordSegment),
        debut_mft: u64::try_from(donnees.MftStartLcn).unwrap_or(0),
        taille_valide_mft: u64::try_from(donnees.MftValidDataLength).unwrap_or(0),
    })
}

/// Lit `tampon.len()` octets à partir de l'octet `decalage` du volume (multiples du secteur).
pub(crate) fn lire(v: &Volume, decalage: u64, tampon: &mut [u8]) -> io::Result<usize> {
    let mut position = OVERLAPPED::default();
    position.Anonymous.Anonymous.Offset = decalage as u32;
    position.Anonymous.Anonymous.OffsetHigh = (decalage >> 32) as u32;
    let mut lus = 0u32;
    // SÛRETÉ : poignée synchrone, `tampon`, `lus` et `position` vivent jusqu'à la fin de l'appel,
    // qui ne rend la main qu'une fois la lecture finie.
    unsafe { ReadFile(v.0.0, Some(tampon), Some(&raw mut lus), Some(&raw mut position)) }.map_err(erreur_io)?;
    Ok(lus as usize)
}
