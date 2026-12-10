//! Mise à la corbeille : revérification de chaque élément, capacité de la corbeille,
//! fichiers verrouillés sautés et annoncés. Jamais de suppression directe.

use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;

use crate::apercu::{Apercu, autoriser};
use crate::catalogue::Methode;
use crate::chemins::{Interdits, Refus};
use crate::format;
use crate::mesure::mesurer;
use crate::win::{self, IdFichier};

pub use crate::win::{DRAPEAUX_CORBEILLE, Garde, Issue, ResultatRecyclage};

/// Profondeur maximale de descente dans un dossier qui n'a pas pu partir d'un bloc.
const PROFONDEUR_MAX: u32 = 32;

#[derive(Debug, Clone, Serialize)]
pub struct EtatCorbeille {
    /// Racine du volume (« C:\ »).
    pub volume: String,
    /// Taille maximale, en octets.
    pub max: u64,
    /// Déjà occupé, en octets.
    pub occupee: u64,
    /// Corbeille désactivée : Windows supprimerait définitivement.
    pub desactivee: bool,
    /// `max` n'est pas réglé pour ce volume : valeur par défaut de Windows (5 % du disque).
    pub max_par_defaut: bool,
}

/// Une corbeille : celle de Windows, ou une factice dans les tests.
pub trait Corbeille {
    fn etat(&self, volume: &str) -> io::Result<EtatCorbeille>;
    /// Confie les éléments à la corbeille ; un résultat par élément, dans l'ordre reçu.
    /// `garde` est rappelée juste avant chaque déplacement.
    fn recycler(&self, chemins: &[PathBuf], garde: Garde) -> io::Result<Vec<ResultatRecyclage>>;
    /// Vide définitivement la corbeille du volume : le seul geste sans retour, confirmé à part
    /// par l'interface.
    fn vider(&self, volume: &str) -> io::Result<()> {
        let _ = volume;
        Err(io::Error::new(io::ErrorKind::Unsupported, "cette corbeille ne se vide pas"))
    }
    /// Règle la taille maximale de la corbeille du volume (spec 007), après
    /// [`verifier_taille_max`].
    fn regler_max(&self, volume: &str, octets: u64) -> io::Result<()> {
        let _ = (volume, octets);
        Err(io::Error::new(io::ErrorKind::Unsupported, "cette corbeille ne se règle pas"))
    }
}

const GO: u64 = 1024 * 1024 * 1024;
/// Tailles proposées pour la corbeille, en gigaoctets (spec 007).
pub const TAILLES_PROPOSEES: [u32; 3] = [48, 100, 250];
/// Une corbeille ne dépasse jamais cette part du disque (en pour cent).
pub const PART_MAX_DU_DISQUE: u64 = 30;

/// Refuse une taille maximale hors des valeurs proposées, au-delà de 30 % du disque, ou plus
/// petite que ce que la corbeille contient déjà.
pub fn verifier_taille_max(go: u32, total_volume: u64, occupee: u64) -> Result<u64, String> {
    if !TAILLES_PROPOSEES.contains(&go) {
        return Err(format!("{go} Go n’est pas une taille proposée"));
    }
    let octets = u64::from(go) * GO;
    if octets > total_volume / 100 * PART_MAX_DU_DISQUE {
        return Err(format!("{go} Go dépasserait 30 % du disque"));
    }
    if octets < occupee {
        return Err(format!("la corbeille contient déjà plus de {go} Go"));
    }
    Ok(octets)
}

/// La plus petite taille proposée qui permet de garder `besoin` octets, si elle est permise.
pub fn taille_suffisante(besoin: u64, total_volume: u64, occupee: u64) -> Option<u32> {
    TAILLES_PROPOSEES
        .iter()
        .copied()
        .find(|&go| u64::from(go) * GO >= besoin && verifier_taille_max(go, total_volume, occupee).is_ok())
}

/// Place libre et totale d'un volume (« C:\ »), en octets.
pub fn espace_volume(volume: &str) -> io::Result<(u64, u64)> {
    win::espace_volume(volume)
}

/// La corbeille de Windows (IFileOperation).
pub struct CorbeilleWindows;

impl Corbeille for CorbeilleWindows {
    fn etat(&self, volume: &str) -> io::Result<EtatCorbeille> {
        let guid = win::guid_volume(volume)?;
        let cle = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{guid}");
        let desactivee = win::dword_utilisateur(&cle, "NukeOnDelete").unwrap_or(0) != 0;
        let (max, max_par_defaut) = match win::dword_utilisateur(&cle, "MaxCapacity") {
            Some(mo) => (u64::from(mo) * 1024 * 1024, false),
            None => (win::taille_volume(volume)? / 20, true),
        };
        let occupee = win::corbeille_occupee(volume)?;
        Ok(EtatCorbeille { volume: volume.to_string(), max, occupee, desactivee, max_par_defaut })
    }

    fn recycler(&self, chemins: &[PathBuf], garde: Garde) -> io::Result<Vec<ResultatRecyclage>> {
        win::recycler(chemins, garde)
    }

    /// Windows s'arrête au premier élément qu'il ne peut pas supprimer (ouvert par un programme) :
    /// Clean reprend alors élément par élément le dossier de la corbeille de l'utilisateur, pour
    /// vider tout le reste (spec 040).
    fn vider(&self, volume: &str) -> io::Result<()> {
        let Err(erreur) = win::vider_corbeille(volume) else { return Ok(()) };
        let dossier = PathBuf::from(volume).join("$Recycle.Bin").join(win::eleve::sid_utilisateur()?);
        let restes = vider_element_par_element(&dossier);
        if restes.is_empty() {
            return Ok(());
        }
        Err(io::Error::other(format!(
            "{} {} encore dans la corbeille, sans doute ouvert par un programme ({erreur}). Le reste est vidé",
            restes.len(),
            if restes.len() > 1 { "éléments restent" } else { "élément reste" }
        )))
    }

    /// Écrit `MaxCapacity` (en mégaoctets) dans la clé de l'utilisateur (`HKCU`), sans droits
    /// administrateur, puis relit la valeur.
    fn regler_max(&self, volume: &str, octets: u64) -> io::Result<()> {
        let guid = win::guid_volume(volume)?;
        let cle = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{guid}");
        let mo = u32::try_from(octets / (1024 * 1024)).map_err(|_| io::Error::other("taille trop grande"))?;
        win::ecrire_dword_utilisateur(&cle, "MaxCapacity", mo)?;
        if win::dword_utilisateur(&cle, "MaxCapacity") != Some(mo) {
            return Err(io::Error::other("la taille de la corbeille n’a pas été enregistrée"));
        }
        Ok(())
    }
}

/// Vide un dossier de corbeille (`X:\$Recycle.Bin\<SID>`) élément par élément : chaque `$R…`
/// est supprimé définitivement, puis son `$I…` ; un élément qui résiste n'arrête pas les autres.
/// Ne touche qu'aux enfants directs nommés `$R…` et à leur `$I…` ; une jonction ou un lien est
/// supprimé lui-même, jamais traversé. Rend les éléments restés.
pub fn vider_element_par_element(dossier: &Path) -> Vec<PathBuf> {
    let Ok(entrees) = fs::read_dir(dossier) else { return Vec::new() };
    let mut restes = Vec::new();
    for entree in entrees.flatten() {
        let nom = entree.file_name().to_string_lossy().into_owned();
        let Some(suite) = nom.strip_prefix("$R") else { continue };
        let chemin = entree.path();
        let Ok(meta) = fs::symlink_metadata(&chemin) else { continue };
        let lien = meta.file_attributes() & win::ATTR_REPARSE != 0;
        // Un lien ou une jonction : le lien seul est supprimé (dossier ou fichier selon son genre).
        let fait = if lien {
            fs::remove_dir(&chemin).or_else(|_| fs::remove_file(&chemin))
        } else if meta.is_dir() {
            fs::remove_dir_all(&chemin)
        } else {
            fs::remove_file(&chemin)
        };
        match fait {
            Ok(()) => {
                let _ = fs::remove_file(dossier.join(format!("$I{suite}")));
            }
            Err(_) => restes.push(chemin),
        }
    }
    restes
}

/// Racine du volume d'un chemin.
pub fn volume_de(chemin: &Path) -> io::Result<String> {
    win::racine_volume(chemin)
}

#[derive(Debug, Clone, Serialize)]
pub struct Deplace {
    pub chemin: PathBuf,
    pub taille: u64,
    /// Où il se trouve dans la corbeille (`$R…`), pour le restaurer.
    pub corbeille: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
pub struct Saute {
    pub chemin: PathBuf,
    pub taille: u64,
    pub raison: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Rapport {
    pub deplaces: Vec<Deplace>,
    pub sautes: Vec<Saute>,
    /// Éléments que Windows a supprimés sans passer par la corbeille. Doit rester vide :
    /// sinon Clean s'arrête aussitôt et le signale.
    pub definitifs: Vec<PathBuf>,
    pub total_deplace: u64,
    pub total_saute: u64,
    /// Déjà partis avant d'être déplacés (supprimés par leur programme entre l'aperçu et le
    /// clic, spec 025) : ni déplacés, ni comptés comme refusés.
    pub disparus: Vec<PathBuf>,
}

impl Rapport {
    fn sauter(&mut self, chemin: PathBuf, taille: u64, raison: String) {
        self.total_saute += taille;
        self.sautes.push(Saute { chemin, taille, raison });
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ErreurNettoyage {
    #[error(
        "la corbeille de {0} est désactivée : les fichiers seraient supprimés définitivement. Rien n’a été touché."
    )]
    CorbeilleDesactivee(String),
    #[error(
        "la corbeille de {volume} garde {max} au plus et il faudrait {total} : rien n’a été touché. Agrandissez-la ou videz moins à la fois."
    )]
    CorbeilleTropPetite { volume: String, total: String, max: String },
    #[error("corbeille inaccessible : {0}")]
    Corbeille(#[from] io::Error),
}

struct Tache {
    chemin: PathBuf,
    taille: u64,
    dossier: bool,
    id: Option<IdFichier>,
    profondeur: u32,
}

/// Met à la corbeille ce que l'aperçu liste, et rien d'autre.
///
/// Avant d'agir : la corbeille doit être active et assez grande pour tout l'aperçu.
/// Pour chaque élément, juste avant de le confier à Windows : mêmes garde-fous qu'à l'aperçu,
/// même identité (pas remplacé), toujours dans l'emplacement. Un dossier qui ne part pas d'un
/// bloc (fichier verrouillé) est repris élément par élément ; ce qui reste est annoncé.
pub fn executer(
    apercu: &Apercu,
    interdits: &Arc<Interdits>,
    corbeille: &dyn Corbeille,
) -> Result<Rapport, ErreurNettoyage> {
    let mut rapport = Rapport::default();
    if apercu.elements.is_empty() {
        return Ok(rapport);
    }
    let volume = win::racine_volume(&apercu.emplacement)?;
    let etat = corbeille.etat(&volume)?;
    if etat.desactivee {
        return Err(ErreurNettoyage::CorbeilleDesactivee(volume));
    }
    if apercu.taille > etat.max {
        return Err(ErreurNettoyage::CorbeilleTropPetite {
            volume,
            total: format::taille(apercu.taille),
            max: format::taille(etat.max),
        });
    }

    let emplacement = apercu.emplacement.clone();
    let methode = apercu.methode;
    let garde: Garde = {
        let interdits = Arc::clone(interdits);
        let emplacement = emplacement.clone();
        Arc::new(move |chemin: &Path| autoriser(chemin, &emplacement, methode, &interdits).is_ok())
    };

    let mut file: Vec<Tache> = apercu
        .elements
        .iter()
        .map(|e| Tache {
            chemin: e.chemin.clone(),
            taille: e.mesure.taille,
            dossier: e.dossier,
            id: Some(e.id),
            profondeur: 0,
        })
        .collect();

    while !file.is_empty() {
        let mut lot = Vec::new();
        for tache in file.drain(..) {
            match revalider(&tache, &emplacement, methode, interdits) {
                Ok(canonique) => lot.push(Tache { chemin: canonique, ..tache }),
                Err(Refus::Absent) => rapport.disparus.push(tache.chemin),
                Err(refus) => rapport.sauter(tache.chemin, tache.taille, refus.to_string()),
            }
        }
        if lot.is_empty() {
            break;
        }
        let chemins: Vec<PathBuf> = lot.iter().map(|t| t.chemin.clone()).collect();
        let resultats = match corbeille.recycler(&chemins, Arc::clone(&garde)) {
            Ok(r) if r.len() == lot.len() => r,
            Ok(_) | Err(_) if rapport_entame(&rapport) => {
                // Des éléments sont déjà partis : le rapport doit les garder (journal, bilan).
                let raison = "non traité : la corbeille de Windows a cessé de répondre".to_string();
                for tache in lot {
                    rapport.sauter(tache.chemin, tache.taille, raison.clone());
                }
                break;
            }
            Ok(_) => return Err(io::Error::other("la corbeille n’a pas rendu un résultat par élément").into()),
            Err(e) => return Err(e.into()),
        };
        // Windows, sans fenêtre, abandonne le reste d'un lot au premier échec : ce qui n'a pas
        // été traité repart au lot suivant, tant que chaque lot avance (au moins un élément traité).
        let avance = resultats.iter().any(|r| r.issue != Issue::NonTraite);
        let mut suivant = Vec::new();
        for (tache, resultat) in lot.into_iter().zip(resultats) {
            match resultat.issue {
                Issue::NonTraite if avance => suivant.push(tache),
                Issue::Corbeille(dans) => {
                    rapport.total_deplace += tache.taille;
                    rapport.deplaces.push(Deplace { chemin: tache.chemin, taille: tache.taille, corbeille: dans });
                }
                Issue::Definitif => rapport.definitifs.push(tache.chemin),
                Issue::Echec(code) if matches!(code as u32, 0x8007_0002 | 0x8007_0003) => {
                    rapport.disparus.push(tache.chemin);
                }
                Issue::Echec(_) | Issue::NonTraite if tache.dossier && tache.profondeur < PROFONDEUR_MAX => {
                    descendre(tache, &mut suivant, &mut rapport);
                }
                issue => rapport.sauter(tache.chemin, tache.taille, raison(&issue)),
            }
        }
        if !rapport.definitifs.is_empty() {
            // Alarme : Windows a supprimé sans corbeille. On s'arrête net.
            for tache in suivant {
                rapport.sauter(
                    tache.chemin,
                    tache.taille,
                    "non traité : arrêt après une suppression définitive".into(),
                );
            }
            break;
        }
        file = suivant;
    }
    Ok(rapport)
}

fn rapport_entame(r: &Rapport) -> bool {
    !r.deplaces.is_empty() || !r.sautes.is_empty() || !r.disparus.is_empty()
}

fn revalider(tache: &Tache, emplacement: &Path, methode: Methode, interdits: &Interdits) -> Result<PathBuf, Refus> {
    let canonique = autoriser(&tache.chemin, emplacement, methode, interdits)?;
    if let Some(attendu) = tache.id {
        let actuel = win::id_fichier(&canonique).map_err(|e| Refus::Illisible(e.to_string()))?;
        if actuel != attendu {
            return Err(Refus::Remplace);
        }
    }
    Ok(canonique)
}

fn descendre(tache: Tache, suivant: &mut Vec<Tache>, rapport: &mut Rapport) {
    let entrees = match fs::read_dir(&tache.chemin) {
        Ok(entrees) => entrees,
        Err(e) => {
            rapport.sauter(tache.chemin, tache.taille, format!("illisible : {e}"));
            return;
        }
    };
    for entree in entrees.flatten() {
        let chemin = entree.path();
        let Ok(meta) = fs::symlink_metadata(&chemin) else { continue };
        if meta.file_attributes() & win::ATTR_REPARSE != 0 {
            rapport.sauter(chemin, 0, Refus::Lien.to_string());
            continue;
        }
        let taille = mesurer(&chemin).taille;
        suivant.push(Tache { chemin, taille, dossier: meta.is_dir(), id: None, profondeur: tache.profondeur + 1 });
    }
}

/// Raison d'un fichier ouvert par un programme : il partira une fois ce programme fermé.
pub const RAISON_UTILISE: &str = "fichier en cours d’utilisation";

fn raison(issue: &Issue) -> String {
    match issue {
        Issue::Echec(code) => match *code as u32 {
            // Partage refusé : ouvert par un programme (IFileOperation rend 0x80270027 et 0x80270028).
            0x8007_0020 | 0x8007_0021 | 0x8027_0027 | 0x8027_0028 => RAISON_UTILISE.into(),
            0x8007_0005 => "accès refusé".into(),
            0x8007_0002 | 0x8007_0003 => "disparu entre-temps".into(),
            0x8007_00CE | 0x8007_006F => "chemin trop long pour la corbeille".into(),
            autre => format!("refusé par Windows (0x{autre:08X})"),
        },
        Issue::Refuse => "refusé au dernier moment par les garde-fous".into(),
        Issue::NonTraite => "non traité (opération interrompue)".into(),
        Issue::Definitif => "supprimé définitivement".into(),
        Issue::Corbeille(_) => String::new(),
    }
}

#[cfg(test)]
mod tests_taille {
    use super::*;

    #[test]
    fn fichier_ouvert_dit_en_clair() {
        for code in [0x8027_0027u32, 0x8027_0028, 0x8007_0020] {
            assert_eq!(raison(&Issue::Echec(code as i32)), RAISON_UTILISE, "{code:08X}");
        }
    }

    #[test]
    fn tailles_bornees() {
        let disque = 1000 * GO;
        assert_eq!(verifier_taille_max(48, disque, 0), Ok(48 * GO));
        assert!(verifier_taille_max(47, disque, 0).is_err(), "hors des valeurs proposées");
        assert!(verifier_taille_max(250, 500 * GO, 0).is_err(), "plus de 30 % du disque");
        assert!(verifier_taille_max(48, disque, 60 * GO).is_err(), "plus petite que ce qu'elle contient");
        assert_eq!(taille_suffisante(30 * GO, disque, 0), Some(48));
        assert_eq!(taille_suffisante(60 * GO, disque, 0), Some(100));
        assert_eq!(taille_suffisante(200 * GO, 500 * GO, 0), None, "250 Go dépasserait 30 %");
        assert_eq!(taille_suffisante(30 * GO, disque, 70 * GO), Some(100));
    }
}
