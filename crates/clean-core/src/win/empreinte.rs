//! Empreintes SHA-256 par Windows (CNG, `bcrypt.dll`), et lecture à faible priorité d'entrée-sortie
//! (spec 009). Lecture seule : les fichiers ne sont ouverts qu'en lecture, partagés.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::Security::Cryptography::{
    BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData,
};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END,
};

/// Un calcul SHA-256 en cours.
struct Calcul(BCRYPT_HASH_HANDLE);

impl Calcul {
    fn nouveau() -> io::Result<Calcul> {
        let mut h = BCRYPT_HASH_HANDLE::default();
        // SÛRETÉ : pseudo-poignée d'algorithme fournie par Windows ; `h` reçoit une poignée
        // libérée par `Drop` ; objet de calcul alloué par Windows (pas de tampon fourni).
        let statut = unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &raw mut h, None, None, 0) };
        if statut.is_err() {
            return Err(io::Error::other(format!("SHA-256 indisponible ({:#x})", statut.0)));
        }
        Ok(Calcul(h))
    }

    fn ajouter(&mut self, octets: &[u8]) -> io::Result<()> {
        // SÛRETÉ : poignée valide gardée par `self` ; la tranche vit pendant l'appel.
        let statut = unsafe { BCryptHashData(self.0, octets, 0) };
        if statut.is_err() { Err(io::Error::other(format!("SHA-256 : {:#x}", statut.0))) } else { Ok(()) }
    }

    fn finir(self) -> io::Result<[u8; 32]> {
        let mut sortie = [0u8; 32];
        // SÛRETÉ : poignée valide ; `sortie` fait exactement la taille d'un SHA-256.
        let statut = unsafe { BCryptFinishHash(self.0, &mut sortie, 0) };
        if statut.is_err() { Err(io::Error::other(format!("SHA-256 : {:#x}", statut.0))) } else { Ok(sortie) }
    }
}

impl Drop for Calcul {
    fn drop(&mut self) {
        // SÛRETÉ : poignée rendue par BCryptCreateHash, détruite une seule fois.
        unsafe {
            let _ = BCryptDestroyHash(self.0);
        }
    }
}

/// SHA-256 d'octets en mémoire (tests).
#[cfg(test)]
pub(crate) fn sha256(octets: &[u8]) -> io::Result<[u8; 32]> {
    let mut c = Calcul::nouveau()?;
    c.ajouter(octets)?;
    c.finir()
}

/// Ce fil lit en arrière-plan (priorité d'entrée-sortie basse) tant que la garde vit.
pub(crate) struct ArrierePlan(bool);

impl ArrierePlan {
    pub(crate) fn commencer() -> ArrierePlan {
        // SÛRETÉ : pseudo-poignée du fil courant ; aucun pointeur.
        ArrierePlan(unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) }.is_ok())
    }
}

impl Drop for ArrierePlan {
    fn drop(&mut self) {
        if self.0 {
            // SÛRETÉ : pseudo-poignée du fil courant, qui est bien en mode arrière-plan.
            unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END);
            }
        }
    }
}

const BLOC: usize = 1 << 20;

/// SHA-256 d'un fichier : en entier, ou seulement son premier et son dernier Mo (`bords`).
/// `lus` reçoit les octets lus ; `annule` arrête la lecture (erreur `Interrupted`).
pub(crate) fn sha256_fichier(
    chemin: &Path,
    bords: bool,
    lus: &AtomicU64,
    annule: &dyn Fn() -> bool,
) -> io::Result<[u8; 32]> {
    let mut fichier = File::open(chemin)?;
    let longueur = fichier.metadata()?.len();
    let mut c = Calcul::nouveau()?;
    let mut tampon = vec![0u8; BLOC];
    let mut lire = |fichier: &mut File, mut reste: u64, c: &mut Calcul| -> io::Result<()> {
        while reste > 0 {
            if annule() {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "recherche arrêtée"));
            }
            let n = fichier.read(&mut tampon[..BLOC.min(reste as usize)])?;
            if n == 0 {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "fichier raccourci pendant la lecture"));
            }
            c.ajouter(&tampon[..n])?;
            lus.fetch_add(n as u64, Ordering::Relaxed);
            reste -= n as u64;
        }
        Ok(())
    };
    if bords && longueur > 2 * BLOC as u64 {
        lire(&mut fichier, BLOC as u64, &mut c)?;
        fichier.seek(SeekFrom::End(-(BLOC as i64)))?;
        lire(&mut fichier, BLOC as u64, &mut c)?;
        c.ajouter(&longueur.to_le_bytes())?;
    } else {
        lire(&mut fichier, longueur, &mut c)?;
    }
    c.finir()
}
