//! Réglages (spec 007) : `%LOCALAPPDATA%\Clean\reglages.json`, avec un numéro de format.
//!
//! Un fichier absent, illisible ou d'un format inconnu donne les valeurs par défaut, sans
//! planter. Le fichier n'est réécrit qu'au premier changement ; l'ancien est gardé à côté en
//! `.bak`. Les chemins viennent toujours du sélecteur de dossiers de Windows, jamais de la fenêtre.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::chemins;

pub const FORMAT: u32 = 1;
/// Délais proposés avant qu'un projet soit « dormant », en jours (30 jours, 90 jours, 6 mois, 1 an).
pub const DELAIS: [u32; 4] = [30, 90, 182, 365];
pub const DELAI_PAR_DEFAUT: u32 = 90;
/// Durées proposées pour garder les conversations des IA, en jours ; 0 : toujours (spec 035).
pub const CONSERVATIONS: [u32; 5] = [7, 30, 90, 180, 0];
/// Au plus tant de dossiers par liste.
pub const DOSSIERS_MAX: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    pub format: u32,
    /// Dossiers de projets ajoutés, en plus du profil (toujours cherché).
    pub projets: Vec<String>,
    /// Dossiers jamais analysés (catalogue, « Espace disque », scan rapide).
    pub exclus: Vec<String>,
    pub dormant_jours: u32,
    pub scan_rapide_ouverture: bool,
    /// Rappel quand le disque dépasse 90 % (spec 009) : une tâche planifiée de l'utilisateur.
    pub rappel: bool,
    /// Identifiants winget que Clean ne propose plus de mettre à jour (spec 012). Clean ne touche
    /// pas aux épingles de winget.
    pub ne_plus_proposer: Vec<String>,
    /// Vérifier les mises à jour de Clean à l'ouverture (spec 024, ADR 0012) : `None` tant que
    /// vous n'avez pas répondu à la question du premier lancement. Rien ne part sans `Some(true)`.
    pub verifier_maj_clean: Option<bool>,
    /// Garder les conversations de Claude Code et de Codex tant de jours ; 0 : toujours (spec 035).
    pub conversations_jours: u32,
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages {
            format: FORMAT,
            projets: Vec::new(),
            exclus: Vec::new(),
            dormant_jours: DELAI_PAR_DEFAUT,
            scan_rapide_ouverture: false,
            rappel: false,
            ne_plus_proposer: Vec::new(),
            verifier_maj_clean: None,
            conversations_jours: crate::catalogue::CONSERVATION_PAR_DEFAUT,
        }
    }
}

impl Reglages {
    /// Lit les réglages ; tout défaut de lecture donne les valeurs par défaut. Les entrées
    /// invalides (chemin relatif, délai hors liste) sont écartées une par une.
    pub fn lire(fichier: &Path) -> Reglages {
        let Ok(texte) = fs::read_to_string(fichier) else { return Reglages::default() };
        let Ok(mut r) = serde_json::from_str::<Reglages>(&texte) else { return Reglages::default() };
        if r.format != FORMAT {
            return Reglages::default();
        }
        if !DELAIS.contains(&r.dormant_jours) {
            r.dormant_jours = DELAI_PAR_DEFAUT;
        }
        if !CONSERVATIONS.contains(&r.conversations_jours) {
            r.conversations_jours = crate::catalogue::CONSERVATION_PAR_DEFAUT;
        }
        for liste in [&mut r.projets, &mut r.exclus] {
            liste.retain(|c| Path::new(c).is_absolute());
            let mut vus = Vec::new();
            liste.retain(|c| {
                let cle = chemins::normaliser(Path::new(c));
                let nouveau = !vus.contains(&cle);
                vus.push(cle);
                nouveau
            });
            liste.truncate(DOSSIERS_MAX);
        }
        r.ne_plus_proposer.retain(|id| crate::logiciels::verifier_id(id).is_ok());
        r.ne_plus_proposer.sort();
        r.ne_plus_proposer.dedup();
        r.ne_plus_proposer.truncate(500);
        r
    }

    /// Écrit les réglages : l'ancien fichier devient `.bak`, puis le nouveau est écrit à côté et
    /// renommé (jamais de fichier à moitié écrit).
    pub fn ecrire(&self, fichier: &Path) -> io::Result<()> {
        if let Some(dossier) = fichier.parent() {
            fs::create_dir_all(dossier)?;
        }
        if fichier.exists() {
            fs::copy(fichier, fichier.with_extension("json.bak"))?;
        }
        let provisoire = fichier.with_extension("json.tmp");
        let texte = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(&provisoire, texte)?;
        fs::rename(&provisoire, fichier)
    }

    pub fn exclus(&self) -> Vec<PathBuf> {
        self.exclus.iter().map(PathBuf::from).collect()
    }
}

/// Ouvre le sélecteur de dossiers de Windows devant la fenêtre `parent` (HWND) ; `None` si
/// l'utilisateur annule.
pub fn choisir_dossier(titre: &str, parent: Option<isize>) -> io::Result<Option<PathBuf>> {
    crate::win::choisir_dossier(titre, parent)
}

/// Vrai si `chemin` est l'un des dossiers exclus ou se trouve dessous.
pub fn est_exclu(chemin: &Path, exclus: &[PathBuf]) -> bool {
    exclus.iter().any(|e| chemins::est_dans(chemin, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join("clean-essai").join(format!("reglages-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn absent_corrompu_ou_inconnu_donne_les_valeurs_par_defaut() {
        let d = dossier("defaut");
        let f = d.join("reglages.json");
        assert_eq!(Reglages::lire(&f), Reglages::default());
        for texte in [
            "",
            "{",
            "{\"format\": 1, \"projets\": [",
            "[1,2]",
            "{\"format\": 99, \"dormant_jours\": 30}",
            "\u{0}\u{1}",
        ] {
            fs::write(&f, texte).unwrap();
            assert_eq!(Reglages::lire(&f), Reglages::default(), "{texte:?}");
        }
        // Un délai hors liste et des chemins relatifs sont écartés, le reste est gardé.
        fs::write(&f, r#"{"format":1,"dormant_jours":12,"projets":["relatif","D:\\Projets","d:\\projets\\"],"exclus":["C:\\Vidéos"],"scan_rapide_ouverture":true}"#).unwrap();
        let r = Reglages::lire(&f);
        assert_eq!(r.dormant_jours, DELAI_PAR_DEFAUT);
        assert_eq!(r.projets, vec![r"D:\Projets".to_string()]);
        assert_eq!(r.exclus, vec![r"C:\Vidéos".to_string()]);
        assert!(r.scan_rapide_ouverture);
        // Un fichier d'avant la spec 024 : la question du premier lancement sera posée.
        assert_eq!(r.verifier_maj_clean, None);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn ecrire_garde_l_ancien_en_bak() {
        let d = dossier("bak");
        let f = d.join("reglages.json");
        let mut r = Reglages::default();
        r.ecrire(&f).unwrap();
        assert!(!d.join("reglages.json.bak").exists(), "rien à garder au premier écrit");
        r.dormant_jours = 30;
        r.ecrire(&f).unwrap();
        assert_eq!(Reglages::lire(&f).dormant_jours, 30);
        assert_eq!(Reglages::lire(&d.join("reglages.json.bak")).dormant_jours, DELAI_PAR_DEFAUT);
        assert!(!d.join("reglages.json.tmp").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn exclusion_par_prefixe_de_dossier() {
        let exclus = vec![PathBuf::from(r"C:\Users\Utilisateur\Vidéos")];
        assert!(est_exclu(Path::new(r"c:\users\utilisateur\vidéos\rushs\a.mp4"), &exclus));
        assert!(est_exclu(Path::new(r"\\?\C:\Users\Utilisateur\Vidéos"), &exclus));
        assert!(!est_exclu(Path::new(r"C:\Users\Utilisateur\Vidéos-2"), &exclus));
        assert!(!est_exclu(Path::new(r"C:\Users\Utilisateur"), &exclus));
    }
}
