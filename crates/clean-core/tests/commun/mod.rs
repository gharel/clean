//! Outils communs des tests : bac à sable, liens, empreintes, corbeille factice.
//!
//! Double sécurité : les corbeilles d'essai refusent (panique) tout chemin hors de leur bac à sable,
//! quoi que demande le code testé.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use clean_core::catalogue::{Emplacement, Methode};
use clean_core::chemins::{self, Interdits};
use clean_core::corbeille::{Corbeille, CorbeilleWindows, EtatCorbeille, Garde, Issue, ResultatRecyclage};

static COMPTEUR: AtomicU64 = AtomicU64::new(0);

/// Dossier temporaire propre à un test, supprimé à la fin (sans suivre les jonctions).
pub struct BacASable {
    pub racine: PathBuf,
}

impl BacASable {
    pub fn nouveau(nom: &str) -> BacASable {
        let n = COMPTEUR.fetch_add(1, Ordering::SeqCst);
        let instant = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let racine =
            std::env::temp_dir().join("clean-essai").join(format!("{nom}-{}-{instant}-{n}", std::process::id()));
        fs::create_dir_all(&racine).unwrap();
        BacASable { racine: fs::canonicalize(&racine).unwrap() }
    }

    pub fn chemin(&self, relatif: &str) -> PathBuf {
        self.racine.join(relatif)
    }

    pub fn dossier(&self, relatif: &str) -> PathBuf {
        let chemin = self.chemin(relatif);
        fs::create_dir_all(&chemin).unwrap();
        chemin
    }

    pub fn fichier(&self, relatif: &str, contenu: &[u8]) -> PathBuf {
        let chemin = self.chemin(relatif);
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(&chemin, contenu).unwrap();
        chemin
    }
}

impl Drop for BacASable {
    fn drop(&mut self) {
        // Les fichiers en lecture seule bloqueraient la suppression du bac.
        retirer_lecture_seule(&self.racine);
        let _ = fs::remove_dir_all(&self.racine);
    }
}

fn retirer_lecture_seule(dossier: &Path) {
    let Ok(entrees) = fs::read_dir(dossier) else { return };
    for entree in entrees.flatten() {
        let Ok(meta) = fs::symlink_metadata(entree.path()) else { continue };
        if meta.file_attributes() & 0x400 != 0 {
            continue;
        }
        if meta.is_dir() {
            retirer_lecture_seule(&entree.path());
        } else if meta.permissions().readonly() {
            let mut permissions = meta.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(false);
            let _ = fs::set_permissions(entree.path(), permissions);
        }
    }
}

/// Crée une jonction (aucun droit particulier nécessaire).
pub fn jonction(lien: &Path, cible: &Path) {
    let lien = chemins_sans_prefixe(lien);
    let cible = chemins_sans_prefixe(cible);
    let sortie = Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&lien).arg(&cible).output().unwrap();
    assert!(sortie.status.success(), "mklink /J a échoué : {}", String::from_utf8_lossy(&sortie.stderr));
}

/// Crée un lien symbolique de dossier ; `false` si Windows le refuse (ni mode développeur ni administrateur).
pub fn lien_symbolique(lien: &Path, cible: &Path) -> bool {
    match std::os::windows::fs::symlink_dir(cible, lien) {
        Ok(()) => true,
        Err(e) => {
            eprintln!(
                "lien symbolique impossible ici ({e}) : partie du test sautée, couverte par l’intégration continue"
            );
            false
        }
    }
}

pub fn chemins_sans_prefixe(chemin: &Path) -> PathBuf {
    let texte = chemin.display().to_string();
    PathBuf::from(texte.strip_prefix(r"\\?\").unwrap_or(&texte))
}

/// Contenu complet d'un dossier : chemin relatif → octets. Les liens sont notés, jamais suivis.
pub fn empreinte(dossier: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut carte = BTreeMap::new();
    remplir(dossier, dossier, &mut carte);
    carte
}

fn remplir(racine: &Path, dossier: &Path, carte: &mut BTreeMap<String, Vec<u8>>) {
    let Ok(entrees) = fs::read_dir(dossier) else { return };
    for entree in entrees.flatten() {
        let chemin = entree.path();
        let relatif = chemin.strip_prefix(racine).unwrap().display().to_string();
        let meta = fs::symlink_metadata(&chemin).unwrap();
        if meta.file_attributes() & 0x400 != 0 {
            carte.insert(relatif, b"<lien>".to_vec());
        } else if meta.is_dir() {
            carte.insert(format!("{relatif}\\"), Vec::new());
            remplir(racine, &chemin, carte);
        } else {
            carte.insert(relatif, fs::read(&chemin).unwrap());
        }
    }
}

pub fn interdits() -> Arc<Interdits> {
    Arc::new(Interdits::du_systeme())
}

pub fn contenu(chemin: &Path) -> Emplacement {
    Emplacement::simple(chemin.to_path_buf(), Methode::Contenu)
}

pub fn dossier_entier(chemin: &Path) -> Emplacement {
    Emplacement::simple(chemin.to_path_buf(), Methode::Dossier)
}

fn verifier_dans_le_bac(bac: &Path, chemins: &[PathBuf]) {
    for chemin in chemins {
        assert!(
            chemins::est_strictement_dans(chemin, bac),
            "BANC D’ESSAI : déplacement hors du bac à sable demandé ({}), refusé",
            chemin.display()
        );
    }
}

/// Corbeille factice : déplace dans un dossier du bac à sable, comme Windows le fait sur le
/// même volume (un renommage), en rappelant la garde avant chaque élément.
pub struct CorbeilleFactice {
    pub bac: PathBuf,
    pub dossier: PathBuf,
    pub max: u64,
    pub desactivee: bool,
    /// Comme Windows avec `FOF_NO_UI` : après le premier échec d'un lot, le reste du lot n'est
    /// pas traité (`Issue::NonTraite`).
    pub interrompre: bool,
    pub appels: Mutex<Vec<PathBuf>>,
    compteur: AtomicU64,
}

impl CorbeilleFactice {
    pub fn nouvelle(bac: &BacASable) -> CorbeilleFactice {
        CorbeilleFactice {
            bac: bac.racine.clone(),
            dossier: bac.dossier("$corbeille"),
            max: u64::MAX,
            desactivee: false,
            interrompre: false,
            appels: Mutex::new(Vec::new()),
            compteur: AtomicU64::new(0),
        }
    }

    pub fn nombre_appels(&self) -> usize {
        self.appels.lock().unwrap().len()
    }
}

impl Corbeille for CorbeilleFactice {
    fn etat(&self, volume: &str) -> io::Result<EtatCorbeille> {
        Ok(EtatCorbeille {
            volume: volume.to_string(),
            max: self.max,
            occupee: 0,
            desactivee: self.desactivee,
            max_par_defaut: false,
        })
    }

    fn recycler(&self, chemins: &[PathBuf], garde: Garde) -> io::Result<Vec<ResultatRecyclage>> {
        verifier_dans_le_bac(&self.bac, chemins);
        self.appels.lock().unwrap().extend(chemins.iter().cloned());
        let mut interrompu = false;
        Ok(chemins
            .iter()
            .map(|chemin| {
                let issue = if interrompu {
                    Issue::NonTraite
                } else if !garde(chemin) {
                    Issue::Refuse
                } else {
                    let n = self.compteur.fetch_add(1, Ordering::SeqCst);
                    let destination = self.dossier.join(format!("$R{n:06}"));
                    match fs::rename(chemin, &destination) {
                        Ok(()) => Issue::Corbeille(destination),
                        Err(e) => Issue::Echec((0x8007_0000_u32 | e.raw_os_error().unwrap_or(0) as u32) as i32),
                    }
                };
                if self.interrompre && matches!(issue, Issue::Echec(_)) {
                    interrompu = true;
                }
                ResultatRecyclage { chemin: chemin.clone(), issue }
            })
            .collect())
    }
}

/// La vraie corbeille de Windows, bridée au bac à sable.
pub struct CorbeilleSurveillee {
    pub bac: PathBuf,
}

impl Corbeille for CorbeilleSurveillee {
    fn etat(&self, volume: &str) -> io::Result<EtatCorbeille> {
        CorbeilleWindows.etat(volume)
    }

    fn recycler(&self, chemins: &[PathBuf], garde: Garde) -> io::Result<Vec<ResultatRecyclage>> {
        verifier_dans_le_bac(&self.bac, chemins);
        CorbeilleWindows.recycler(chemins, garde)
    }
}

/// Remet un élément de la corbeille de Windows à sa place (`$R…` renommé, `$I…` retiré).
pub fn restaurer(dans_corbeille: &Path, origine: &Path) {
    fs::rename(dans_corbeille, origine).unwrap();
    let nom = dans_corbeille.file_name().unwrap().to_string_lossy().replacen("$R", "$I", 1);
    let _ = fs::remove_file(dans_corbeille.with_file_name(nom));
}
