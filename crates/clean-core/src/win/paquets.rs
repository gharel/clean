//! Applis du Store (paquets MSIX) de l'utilisateur, par `PackageManager` (spec 010, ADR 0007).
//!
//! La lecture et le retrait passent par l'API WinRT de Windows, pour l'utilisateur courant
//! seulement (SID vide) : aucun droit d'administrateur, aucune autre session touchée.

use std::io;
use std::path::PathBuf;

use windows::ApplicationModel::{Package, PackageSignatureKind};
use windows::Management::Deployment::{PackageManager, PackageTypes};
use windows::core::HSTRING;

/// Un paquet principal installé pour l'utilisateur.
#[derive(Debug, Clone)]
pub(crate) struct Paquet {
    /// Nom complet (`Éditeur.Appli_1.2.3.0_x64__abcdef`), clé du retrait.
    pub nom_complet: String,
    /// Nom de famille (`Éditeur.Appli_abcdef`), nom du dossier de données.
    pub famille: String,
    /// Nom court du paquet (`Éditeur.Appli`).
    pub nom_paquet: String,
    pub nom: String,
    pub editeur: Option<String>,
    pub version: String,
    /// Date d'installation, en FILETIME.
    pub installe_le: Option<u64>,
    /// Paquet signé par Windows lui-même : composant du système.
    pub systeme: bool,
}

fn texte(h: windows::core::Result<HSTRING>) -> Option<String> {
    h.ok().map(|h| h.to_string_lossy().trim().to_string()).filter(|t| !t.is_empty() && !t.starts_with("ms-resource:"))
}

fn paquet(p: &Package) -> windows::core::Result<Option<Paquet>> {
    if p.IsFramework()? || p.IsResourcePackage()? || p.IsBundle()? {
        return Ok(None);
    }
    let id = p.Id()?;
    let nom_paquet = id.Name()?.to_string_lossy();
    let v = id.Version()?;
    let installe_le = p.InstalledDate().ok().and_then(|d| u64::try_from(d.UniversalTime).ok()).filter(|&f| f > 0);
    Ok(Some(Paquet {
        nom_complet: id.FullName()?.to_string_lossy(),
        famille: id.FamilyName()?.to_string_lossy(),
        nom: texte(p.DisplayName()).unwrap_or_else(|| nom_paquet.clone()),
        nom_paquet,
        editeur: texte(p.PublisherDisplayName()),
        version: format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision),
        installe_le,
        systeme: p.SignatureKind()? == PackageSignatureKind::System,
    }))
}

/// Les paquets principaux de l'utilisateur courant (lecture seule).
pub(crate) fn lister() -> io::Result<Vec<Paquet>> {
    let gestionnaire = PackageManager::new().map_err(|e| io::Error::other(e.message()))?;
    let paquets = gestionnaire
        .FindPackagesByUserSecurityIdWithPackageTypes(&HSTRING::new(), PackageTypes::Main)
        .map_err(|e| io::Error::other(e.message()))?;
    let mut liste = Vec::new();
    for p in paquets {
        // Un paquet illisible (en cours de mise à jour) est sauté, jamais une erreur pour toute la liste.
        if let Ok(Some(p)) = paquet(&p) {
            liste.push(p);
        }
    }
    Ok(liste)
}

/// Vrai si le paquet est encore installé pour l'utilisateur.
pub(crate) fn installe(nom_complet: &str) -> bool {
    lister().is_ok_and(|l| l.iter().any(|p| p.nom_complet == nom_complet))
}

/// Retire le paquet pour l'utilisateur courant et attend la fin. Jamais lancé par les tests sur
/// un vrai PC.
pub(crate) fn retirer(nom_complet: &str) -> io::Result<()> {
    let gestionnaire = PackageManager::new().map_err(|e| io::Error::other(e.message()))?;
    let operation =
        gestionnaire.RemovePackageAsync(&HSTRING::from(nom_complet)).map_err(|e| io::Error::other(e.message()))?;
    let resultat = operation.join().map_err(|e| io::Error::other(e.message()))?;
    let code = resultat.ExtendedErrorCode().map(|c| c.0).unwrap_or(0);
    if code != 0 {
        let texte = resultat.ErrorText().map(|t| t.to_string_lossy()).unwrap_or_default();
        return Err(io::Error::other(if texte.trim().is_empty() { format!("code {code:#010x}") } else { texte }));
    }
    Ok(())
}

/// Le dossier de données d'un paquet : `%LOCALAPPDATA%\Packages\<famille>`.
pub(crate) fn dossier_donnees(famille: &str) -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Packages").join(famille))
}
