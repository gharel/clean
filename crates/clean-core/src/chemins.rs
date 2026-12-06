//! Chemins canoniques et liste d'interdits : ce que Clean ne déplace jamais.

use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::win;

/// Pourquoi un chemin est refusé.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refus {
    #[error("introuvable")]
    Absent,
    #[error("lien (jonction ou lien symbolique) : laissé en place, sa cible n’est jamais touchée")]
    Lien,
    #[error("volume refusé : {0}")]
    Volume(String),
    #[error("protégé : {0}")]
    Interdit(String),
    #[error("hors de l’emplacement prévu")]
    HorsEmplacement,
    #[error("remplacé depuis l’aperçu")]
    Remplace,
    #[error("nom terminé par un point ou une espace, que la corbeille de Windows ne sait pas traiter")]
    NomIncompatible,
    #[error("illisible : {0}")]
    Illisible(String),
    #[error("chemin relatif refusé")]
    Relatif,
    #[error("disque virtuel : il se compacte, il ne part jamais à la corbeille")]
    Compacter,
}

/// Forme de comparaison d'un chemin : sans préfixe `\\?\`, barres inverses, minuscules,
/// sans barre finale. « C:\ » devient « c: ».
pub fn normaliser(chemin: &Path) -> String {
    let texte = chemin.as_os_str().to_string_lossy().replace('/', "\\");
    let texte = texte
        .strip_prefix(r"\\?\UNC\")
        .map(|reste| format!(r"\\{reste}"))
        .or_else(|| texte.strip_prefix(r"\\?\").map(str::to_string))
        .unwrap_or(texte);
    texte.to_lowercase().trim_end_matches('\\').to_string()
}

/// `enfant` est `parent` ou se trouve dessous (comparaison sur la forme normalisée).
pub fn est_dans(enfant: &Path, parent: &Path) -> bool {
    dans(&normaliser(enfant), &normaliser(parent))
}

/// `enfant` se trouve strictement sous `parent`.
pub fn est_strictement_dans(enfant: &Path, parent: &Path) -> bool {
    let (e, p) = (normaliser(enfant), normaliser(parent));
    e != p && dans(&e, &p)
}

fn dans(enfant: &str, parent: &str) -> bool {
    enfant == parent
        || (enfant.len() > parent.len() && enfant.starts_with(parent) && enfant.as_bytes()[parent.len()] == b'\\')
}

/// Forme canonique d'un chemin qui existe peut-être : canonique s'il existe, sinon absolu
/// et normalisé (`..` résolus) sans toucher au disque.
pub fn canonique_ou_absolu(chemin: &Path) -> PathBuf {
    fs::canonicalize(chemin).or_else(|_| std::path::absolute(chemin)).unwrap_or_else(|_| chemin.to_path_buf())
}

#[derive(Debug, Clone)]
struct Protege {
    cle: String,
    affiche: String,
}

/// Liste d'interdits, codée en dur et vérifiée juste avant chaque déplacement.
///
/// - **exacts** : ni eux ni aucun de leurs parents ne sont déplacés (profil, Documents…) ;
///   ce qu'ils contiennent peut l'être.
/// - **arbres** : rien dedans, rien au-dessus (Windows, Program Files, synchronisation…).
#[derive(Debug, Clone, Default)]
pub struct Interdits {
    exacts: Vec<Protege>,
    arbres: Vec<Protege>,
}

impl Interdits {
    /// Les interdits de ce PC : dossiers système, profil, dossiers connus, synchronisation.
    pub fn du_systeme() -> Interdits {
        use windows::Win32::UI::Shell as s;
        let mut interdits = Interdits::default();
        let variable = |nom: &str| std::env::var_os(nom).map(PathBuf::from);

        let exacts = win::dossiers_connus(&[
            s::FOLDERID_Profile,
            s::FOLDERID_UserProfiles,
            s::FOLDERID_Public,
            s::FOLDERID_Desktop,
            s::FOLDERID_Documents,
            s::FOLDERID_Downloads,
            s::FOLDERID_Pictures,
            s::FOLDERID_Music,
            s::FOLDERID_Videos,
            s::FOLDERID_RoamingAppData,
            s::FOLDERID_LocalAppData,
            s::FOLDERID_LocalAppDataLow,
            s::FOLDERID_SavedGames,
            s::FOLDERID_Favorites,
            s::FOLDERID_Contacts,
            s::FOLDERID_Links,
            s::FOLDERID_SavedSearches,
            s::FOLDERID_Templates,
            s::FOLDERID_StartMenu,
            s::FOLDERID_Programs,
            s::FOLDERID_Startup,
        ]);
        for chemin in exacts.into_iter().chain(
            ["USERPROFILE", "PUBLIC", "LOCALAPPDATA", "APPDATA", "TEMP", "TMP"].iter().filter_map(|n| variable(n)),
        ) {
            interdits.ajouter_exact(&chemin);
        }

        let arbres = win::dossiers_connus(&[
            s::FOLDERID_Windows,
            s::FOLDERID_ProgramFiles,
            s::FOLDERID_ProgramFilesX86,
            s::FOLDERID_ProgramData,
            s::FOLDERID_SkyDrive,
        ]);
        for chemin in arbres.into_iter().chain(
            [
                "SystemRoot",
                "windir",
                "ProgramFiles",
                "ProgramFiles(x86)",
                "ProgramW6432",
                "ProgramData",
                "OneDrive",
                "OneDriveConsumer",
                "OneDriveCommercial",
            ]
            .iter()
            .filter_map(|n| variable(n)),
        ) {
            interdits.ajouter_arbre(&chemin);
        }
        if let Some(local) = variable("LOCALAPPDATA") {
            for sous in [r"Google\DriveFS", "Dropbox", r"Microsoft\OneDrive", "Clean"] {
                interdits.ajouter_arbre(&local.join(sous));
            }
            // Les installations par utilisateur (spec 010) : le dossier lui-même ne part jamais.
            interdits.ajouter_exact(&local.join("Programs"));
        }
        if let Some(profil) = variable("USERPROFILE") {
            // Les clés (SSH, GnuPG, signature des mises à jour de Tauri) ne partent jamais (spec 028).
            for sous in ["Dropbox", "iCloudDrive", "Google Drive", "OneDrive", ".ssh", ".gnupg", ".tauri"] {
                interdits.ajouter_arbre(&profil.join(sous));
            }
            // Les dossiers connus peuvent être redirigés (OneDrive…) : les dossiers locaux
            // du même nom restent protégés.
            for sous in [
                "Desktop",
                "Documents",
                "Downloads",
                "Pictures",
                "Music",
                "Videos",
                "Favorites",
                "Contacts",
                "Links",
                "Saved Games",
                "Searches",
                "3D Objects",
                "AppData",
                r"AppData\Local",
                r"AppData\LocalLow",
                r"AppData\Roaming",
            ] {
                interdits.ajouter_exact(&profil.join(sous));
            }
        }
        for lettre in b'A'..=b'Z' {
            let racine = PathBuf::from(format!("{}:\\", lettre as char));
            for sous in [
                "$Recycle.Bin",
                "System Volume Information",
                "Recovery",
                "pagefile.sys",
                "hiberfil.sys",
                "swapfile.sys",
                "Config.Msi",
            ] {
                interdits.ajouter_arbre_textuel(&racine.join(sous));
            }
        }
        interdits
    }

    /// Ajoute un dossier dont ni lui ni ses parents ne doivent être déplacés.
    pub fn ajouter_exact(&mut self, chemin: &Path) {
        self.exacts.push(protege(&canonique_ou_absolu(chemin)));
    }

    /// Ajoute un dossier dont rien ne doit être déplacé, ni lui, ni dedans, ni au-dessus.
    pub fn ajouter_arbre(&mut self, chemin: &Path) {
        self.arbres.push(protege(&canonique_ou_absolu(chemin)));
    }

    fn ajouter_arbre_textuel(&mut self, chemin: &Path) {
        self.arbres.push(protege(chemin));
    }

    /// Refuse un emplacement que Clean viderait de son contenu : il ne doit être ni dans un
    /// arbre protégé ni en contenir un, ni contenir un dossier connu. Il peut en être un
    /// lui-même (Temp) : il n'est jamais déplacé, seul son contenu l'est.
    pub fn verifier_emplacement(&self, chemin: &Path) -> Result<(), Refus> {
        let cle = normaliser(chemin);
        racine_refusee(&cle, chemin)?;
        for exact in &self.exacts {
            if exact.cle != cle && dans(&exact.cle, &cle) {
                return Err(Refus::Interdit(exact.affiche.clone()));
            }
        }
        for arbre in &self.arbres {
            if dans(&cle, &arbre.cle) || dans(&arbre.cle, &cle) {
                return Err(Refus::Interdit(arbre.affiche.clone()));
            }
        }
        Ok(())
    }

    /// Refuse le dossier d'un emplacement « fichiers » (vidages mémoire à la racine de
    /// LocalAppData) : il ne doit être ni une racine ni dans un arbre protégé. Il peut contenir
    /// des dossiers protégés : seuls des fichiers de premier niveau, vérifiés un par un, partent.
    pub fn verifier_hors_arbres(&self, chemin: &Path) -> Result<(), Refus> {
        let cle = normaliser(chemin);
        racine_refusee(&cle, chemin)?;
        for arbre in &self.arbres {
            if dans(&cle, &arbre.cle) {
                return Err(Refus::Interdit(arbre.affiche.clone()));
            }
        }
        Ok(())
    }

    /// Vrai si un dossier est trop large pour représenter un seul programme (spec 010) : racine
    /// d'un disque, dossier protégé lui-même, ou dossier qui en contient un (`Program Files`,
    /// `AppData\Local`, le profil…). Un dossier *dans* `Program Files` n'est pas trop large.
    pub fn trop_large(&self, chemin: &Path) -> bool {
        let cle = normaliser(chemin);
        racine_refusee(&cle, chemin).is_err() || self.exacts.iter().chain(&self.arbres).any(|p| dans(&p.cle, &cle))
    }

    /// Refuse un chemin (canonique) protégé. Les racines de disque sont toujours refusées.
    pub fn verifier(&self, chemin: &Path) -> Result<(), Refus> {
        let cle = normaliser(chemin);
        racine_refusee(&cle, chemin)?;
        for exact in &self.exacts {
            if dans(&exact.cle, &cle) {
                return Err(Refus::Interdit(exact.affiche.clone()));
            }
        }
        for arbre in &self.arbres {
            if dans(&cle, &arbre.cle) || dans(&arbre.cle, &cle) {
                return Err(Refus::Interdit(arbre.affiche.clone()));
            }
        }
        Ok(())
    }
}

fn racine_refusee(cle: &str, chemin: &Path) -> Result<(), Refus> {
    let reseau = cle.starts_with(r"\\") && cle.matches('\\').count() <= 3;
    if !cle.contains('\\') || reseau {
        return Err(Refus::Interdit(format!("racine de {}", chemin.display())));
    }
    Ok(())
}

fn protege(chemin: &Path) -> Protege {
    let affiche = win::chemin_shell(chemin).display().to_string();
    Protege { cle: normaliser(chemin), affiche }
}

fn est_lien(attributs: u32) -> bool {
    attributs & win::ATTR_REPARSE != 0
}

/// Vérifie qu'un chemin peut partir à la corbeille et rend sa forme canonique :
/// il existe, n'est pas un lien, est sur un disque fixe NTFS ou ReFS, n'est pas protégé.
pub fn verifier_cible(chemin: &Path, interdits: &Interdits) -> Result<PathBuf, Refus> {
    // « C: » ou « dossier\x » dépendent du dossier courant : jamais.
    if !chemin.is_absolute() {
        return Err(Refus::Relatif);
    }
    let meta = fs::symlink_metadata(chemin).map_err(refus_io)?;
    if est_lien(meta.file_attributes()) {
        return Err(Refus::Lien);
    }
    let canonique = fs::canonicalize(chemin).map_err(refus_io)?;
    // Le chemin a pu être remplacé par un lien entre les deux appels : on revérifie la forme
    // canonique elle-même, sans suivre.
    let meta = fs::symlink_metadata(&canonique).map_err(refus_io)?;
    if est_lien(meta.file_attributes()) {
        return Err(Refus::Lien);
    }
    if normaliser(&canonique).starts_with(r"\\") {
        return Err(Refus::Volume("lecteur réseau".into()));
    }
    let racine = win::racine_volume(&canonique).map_err(|e| Refus::Volume(e.to_string()))?;
    win::volume_local_avec_corbeille(&racine).map_err(Refus::Volume)?;
    interdits.verifier(&canonique)?;
    if nom_incompatible(&canonique) {
        return Err(Refus::NomIncompatible);
    }
    Ok(canonique)
}

/// Un nom terminé par un point ou une espace est tronqué par le Shell : il viserait un autre fichier.
pub fn nom_incompatible(chemin: &Path) -> bool {
    chemin
        .file_name()
        .map(|nom| {
            let nom = nom.to_string_lossy();
            nom.ends_with('.') || nom.ends_with(' ')
        })
        .unwrap_or(true)
}

fn refus_io(erreur: io::Error) -> Refus {
    if erreur.kind() == io::ErrorKind::NotFound { Refus::Absent } else { Refus::Illisible(erreur.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalise_les_formes_d_un_meme_chemin() {
        for forme in [r"C:\Windows", r"c:\windows\", "C:/Windows", r"\\?\C:\Windows", r"C:\WINDOWS\\"] {
            assert_eq!(normaliser(Path::new(forme)), r"c:\windows", "{forme}");
        }
        assert_eq!(normaliser(Path::new(r"C:\")), "c:");
        assert_eq!(normaliser(Path::new(r"\\?\UNC\serveur\partage")), r"\\serveur\partage");
    }

    #[test]
    fn est_dans_ne_confond_pas_les_prefixes() {
        assert!(est_dans(Path::new(r"C:\Windows\System32"), Path::new(r"C:\Windows")));
        assert!(est_dans(Path::new(r"C:\Windows"), Path::new(r"c:\windows\")));
        assert!(!est_dans(Path::new(r"C:\WindowsApps"), Path::new(r"C:\Windows")));
        assert!(!est_strictement_dans(Path::new(r"C:\Windows"), Path::new(r"C:\Windows")));
    }

    #[test]
    fn racines_toujours_refusees() {
        let interdits = Interdits::default();
        for racine in [r"C:\", "C:", r"\\?\C:\", r"D:\", r"\\serveur\partage", r"\\serveur\partage\"] {
            assert!(interdits.verifier(Path::new(racine)).is_err(), "{racine}");
        }
    }

    #[test]
    fn exacts_et_arbres() {
        let mut interdits = Interdits::default();
        interdits.ajouter_exact(Path::new(r"X:\Utilisateurs\moi"));
        interdits.ajouter_arbre(Path::new(r"X:\Systeme"));
        let refuse = |c: &str| interdits.verifier(Path::new(c)).is_err();
        assert!(refuse(r"X:\Utilisateurs\moi"));
        assert!(refuse(r"X:\Utilisateurs"));
        assert!(!refuse(r"X:\Utilisateurs\moi\cache"));
        assert!(refuse(r"X:\Systeme"));
        assert!(refuse(r"X:\Systeme\dedans\loin"));
        assert!(!refuse(r"X:\Systemes"));
    }

    #[test]
    fn noms_incompatibles() {
        assert!(nom_incompatible(Path::new(r"C:\a\nom.")));
        assert!(nom_incompatible(Path::new(r"C:\a\nom ")));
        assert!(!nom_incompatible(Path::new(r"C:\a\nom.txt")));
    }
}
