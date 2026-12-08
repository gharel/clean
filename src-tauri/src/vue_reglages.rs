//! Réglages (spec 007) côté application. Comme ailleurs, la fenêtre ne donne jamais de chemin ni
//! de valeur libre : une liste nommée (« projets » ou « exclus »), un numéro d'élément, un délai ou
//! une taille pris dans une liste fermée. Les dossiers viennent du sélecteur de Windows, ouvert ici.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use serde::{Deserialize, Serialize};

use clean_core::chemins;
use clean_core::corbeille::{self, TAILLES_PROPOSEES};
use clean_core::reglages::{CONSERVATIONS, DELAIS, DOSSIERS_MAX, Reglages};

use crate::service::Service;

/// Les deux listes de dossiers.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Liste {
    Projets,
    Exclus,
}

/// Une taille proposée pour la corbeille, et pourquoi elle ne l'est pas quand elle est refusée.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChoixTaille {
    pub go: u32,
    pub refus: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CorbeilleReglee {
    pub volume: String,
    pub max: u64,
    pub occupee: u64,
    /// Valeur par défaut de Windows (5 % du disque) : jamais réglée.
    pub par_defaut: bool,
    pub desactivee: bool,
    pub total: u64,
    pub choix: Vec<ChoixTaille>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReglagesVue {
    /// Le profil, toujours cherché (non retirable).
    pub profil: String,
    pub projets: Vec<String>,
    pub exclus: Vec<String>,
    pub dormant_jours: u32,
    pub delais: Vec<u32>,
    /// Garder les conversations des IA (spec 035) : jours, 0 pour toujours, et les choix proposés.
    pub conversations_jours: u32,
    pub conservations: Vec<u32>,
    pub scan_rapide_ouverture: bool,
    /// Rappel quand le disque dépasse 90 % (spec 009).
    pub rappel: bool,
    /// Identifiants winget que Clean ne propose plus (spec 012).
    pub ne_plus_proposer: Vec<String>,
    /// `None` si l'état de la corbeille n'a pas pu être lu.
    pub corbeille: Option<CorbeilleReglee>,
    pub version: String,
    /// Mises à jour de Clean (spec 024) : `None` tant que la question n'a pas eu de réponse.
    pub verifier_maj_clean: Option<bool>,
    /// `false` pour la version portable, qui ne s'installe pas elle-même.
    pub installe: bool,
}

fn affichable(chemin: &Path) -> String {
    let texte = chemin.display().to_string();
    texte.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(texte)
}

impl Service {
    fn lire_reglages(&self) -> Reglages {
        self.reglages.lock().map(|r| r.clone()).unwrap_or_default()
    }

    /// Applique `changer` aux réglages et les écrit ; en cas d'échec d'écriture, rien ne change.
    pub(crate) fn changer_reglages(
        &self,
        changer: impl FnOnce(&mut Reglages) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut garde = self.reglages.lock().map_err(|_| "Réglages indisponibles.".to_string())?;
        let mut nouveaux = garde.clone();
        changer(&mut nouveaux)?;
        if nouveaux == *garde {
            return Ok(());
        }
        nouveaux
            .ecrire(&self.fichier_reglages)
            .map_err(|e| format!("Les réglages n’ont pas pu être enregistrés : {e}."))?;
        self.dormant_jours.store(nouveaux.dormant_jours, Ordering::SeqCst);
        *garde = nouveaux;
        Ok(())
    }

    fn corbeille_reglee(&self) -> Option<CorbeilleReglee> {
        let etat = self.corbeille.etat(&self.volume).ok()?;
        let total = corbeille::espace_volume(&self.volume).map(|(_, t)| t).unwrap_or(0);
        let choix = TAILLES_PROPOSEES
            .iter()
            .map(|&go| ChoixTaille { go, refus: corbeille::verifier_taille_max(go, total, etat.occupee).err() })
            .collect();
        Some(CorbeilleReglee {
            volume: etat.volume,
            max: etat.max,
            occupee: etat.occupee,
            par_defaut: etat.max_par_defaut,
            desactivee: etat.desactivee,
            total,
            choix,
        })
    }

    pub fn reglages(&self) -> ReglagesVue {
        let r = self.lire_reglages();
        ReglagesVue {
            profil: (self.env)("USERPROFILE").unwrap_or_default(),
            projets: r.projets,
            exclus: r.exclus,
            dormant_jours: r.dormant_jours,
            delais: DELAIS.to_vec(),
            conversations_jours: r.conversations_jours,
            conservations: CONSERVATIONS.to_vec(),
            scan_rapide_ouverture: r.scan_rapide_ouverture,
            rappel: r.rappel,
            ne_plus_proposer: r.ne_plus_proposer,
            corbeille: self.corbeille_reglee(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            verifier_maj_clean: r.verifier_maj_clean,
            installe: crate::mise_a_jour::installe(),
        }
    }

    /// Ouvre le sélecteur de dossiers de Windows devant `fenetre` et ajoute le dossier choisi à la
    /// liste. `Ok(false)` si l'utilisateur annule ou si le dossier y est déjà.
    pub fn ajouter_dossier(&self, liste: Liste, fenetre: Option<isize>) -> Result<bool, String> {
        let titre = match liste {
            Liste::Projets => "Ajouter un dossier de projets",
            Liste::Exclus => "Choisir un dossier à ne jamais analyser",
        };
        let Some(dossier) = (self.selecteur)(titre, fenetre)
            .map_err(|e| format!("Le sélecteur de dossiers n’a pas pu s’ouvrir : {e}."))?
        else {
            return Ok(false);
        };
        self.ajouter_chemin(liste, &dossier)
    }

    fn ajouter_chemin(&self, liste: Liste, dossier: &Path) -> Result<bool, String> {
        if !dossier.is_absolute() {
            return Err("Ce dossier n’a pas un chemin complet.".into());
        }
        let dossier = std::fs::canonicalize(dossier).unwrap_or_else(|_| dossier.to_path_buf());
        if liste == Liste::Projets
            && let Err(refus) = self.interdits.verifier(&dossier)
        {
            return Err(format!(
                "{} ne peut pas servir de dossier de projets ({refus}). Vous pouvez en revanche l’exclure.",
                affichable(&dossier)
            ));
        }
        let texte = affichable(&dossier);
        let mut ajoute = false;
        self.changer_reglages(|r| {
            let cible = match liste {
                Liste::Projets => &mut r.projets,
                Liste::Exclus => &mut r.exclus,
            };
            let cle = chemins::normaliser(&dossier);
            if cible.iter().any(|c| chemins::normaliser(Path::new(c)) == cle) {
                return Ok(());
            }
            if cible.len() >= DOSSIERS_MAX {
                return Err(format!("Au plus {DOSSIERS_MAX} dossiers par liste."));
            }
            cible.push(texte);
            ajoute = true;
            Ok(())
        })?;
        Ok(ajoute)
    }

    pub fn retirer_dossier(&self, liste: Liste, index: u32) -> Result<(), String> {
        self.changer_reglages(|r| {
            let cible = match liste {
                Liste::Projets => &mut r.projets,
                Liste::Exclus => &mut r.exclus,
            };
            if index as usize >= cible.len() {
                return Err("Ce dossier n’est plus dans la liste.".into());
            }
            cible.remove(index as usize);
            Ok(())
        })
    }

    pub fn regler_delai(&self, jours: u32) -> Result<(), String> {
        if !DELAIS.contains(&jours) {
            return Err(format!("{jours} jours n’est pas un délai proposé."));
        }
        self.changer_reglages(|r| {
            r.dormant_jours = jours;
            Ok(())
        })
    }

    /// Combien de jours garder les conversations de Claude Code et de Codex (spec 035).
    pub fn regler_conservation(&self, jours: u32) -> Result<(), String> {
        if !CONSERVATIONS.contains(&jours) {
            return Err(format!("{jours} jours n’est pas une durée proposée."));
        }
        self.changer_reglages(|r| {
            r.conversations_jours = jours;
            Ok(())
        })
    }

    /// Votre réponse à « Vérifier les mises à jour de Clean à chaque ouverture ? » (spec 024).
    pub fn regler_verif_maj_clean(&self, actif: bool) -> Result<(), String> {
        self.changer_reglages(|r| {
            r.verifier_maj_clean = Some(actif);
            Ok(())
        })
    }

    /// Garde-fou de l'ADR 0012 : à l'ouverture, Clean ne contacte GitHub qu'avec votre accord.
    pub fn verification_permise_a_l_ouverture(&self) -> bool {
        self.lire_reglages().verifier_maj_clean == Some(true)
    }

    pub fn regler_scan_ouverture(&self, actif: bool) -> Result<(), String> {
        self.changer_reglages(|r| {
            r.scan_rapide_ouverture = actif;
            Ok(())
        })
    }

    /// Règle la taille maximale de la corbeille du volume du catalogue, bornée ici : une valeur
    /// proposée, au plus 30 % du disque, jamais moins que ce qu'elle contient.
    pub fn agrandir_corbeille(&self, go: u32) -> Result<CorbeilleReglee, String> {
        let etat = self.corbeille.etat(&self.volume).map_err(|e| e.to_string())?;
        let total = corbeille::espace_volume(&self.volume).map(|(_, t)| t).map_err(|e| e.to_string())?;
        let octets = corbeille::verifier_taille_max(go, total, etat.occupee).map_err(|e| format!("Refusé : {e}."))?;
        self.corbeille
            .regler_max(&self.volume, octets)
            .map_err(|e| format!("La taille de la corbeille n’a pas pu être réglée : {e}."))?;
        self.corbeille_reglee().ok_or_else(|| "L’état de la corbeille n’a pas pu être relu.".into())
    }

    /// Dossiers exclus, pour les parcours du disque.
    pub fn exclus(&self) -> Vec<PathBuf> {
        self.lire_reglages().exclus()
    }
}
