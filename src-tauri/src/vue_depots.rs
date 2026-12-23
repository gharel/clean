//! Écran « Dépôts git » (spec 033, ADR 0014) côté service : les copies de travail et les branches
//! locales des dépôts trouvés dans vos dossiers de projets, chacune avec son état lu par git.
//!
//! La fenêtre ne reçoit et ne renvoie que des clés opaques. Avant chaque geste, l'état est relu :
//! ce qui a changé depuis la liste est laissé de côté et dit. Une copie de travail part à la
//! corbeille (mêmes garde-fous que le nettoyage), puis `git worktree prune` ; une branche est
//! notée au journal avec son SHA, puis retirée par `git branch -d`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use clean_core::apercu;
use clean_core::catalogue::{Emplacement, Methode};
use clean_core::corbeille::{self, EtatCorbeille};
use clean_core::git::{Depot, EtatBranche, EtatCopie, Git, chercher_depots};

use crate::service::{Service, affichable};

/// La « règle » du journal pour les copies de travail mises à la corbeille.
pub const REGLE: &str = "depots";
pub const NOM: &str = "Dépôts git";
/// Profondeur de recherche des dépôts sous chaque dossier de projets.
const PROFONDEUR: usize = 4;

/// Ce qu'une clé désigne, gardé par le service : la fenêtre ne voit jamais de chemin à renvoyer.
#[derive(Debug, Clone)]
pub enum Element {
    Copie { depot: PathBuf, chemin: PathBuf },
    Branche { depot: PathBuf, nom: String, sha: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct CopieVue {
    pub cle: String,
    pub chemin: String,
    pub branche: Option<String>,
    pub etat: EtatCopie,
    pub fichiers_modifies: usize,
    pub touchee_le: Option<u64>,
    pub taille: u64,
    pub proposee: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BrancheVue {
    pub cle: String,
    pub nom: String,
    /// Les 8 premiers caractères du SHA.
    pub sha: String,
    pub date: u64,
    pub sujet: String,
    pub etat: EtatBranche,
    pub proposee: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DepotVue {
    pub nom: String,
    pub chemin: String,
    pub defaut: Option<String>,
    pub synchronise_le: Option<u64>,
    pub copies: Vec<CopieVue>,
    pub branches: Vec<BrancheVue>,
    pub erreur: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DepotsVue {
    /// git est introuvable : rien n'est lu ni proposé.
    pub git_absent: bool,
    /// Où Clean a cherché.
    pub racines: Vec<String>,
    pub depots: Vec<DepotVue>,
    /// Place des copies de travail fusionnées, rien en cours.
    pub place_proposee: u64,
    pub copies_proposees: usize,
    pub branches_proposees: usize,
    /// Branches retirées par Clean et pas encore remises.
    pub retirees: Vec<BrancheRetiree>,
    /// La corbeille de chaque disque qui porte une copie proposée ; un disque dont la corbeille ne
    /// se lit pas manque ici, et l'aperçu le dit (spec 042).
    pub corbeilles: Vec<EtatCorbeille>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BrancheRetiree {
    pub cle: String,
    pub depot: String,
    pub nom: String,
    pub sha: String,
    pub horodatage: u64,
}

/// Le résultat d'un geste, une ligne par élément.
#[derive(Debug, Clone, Serialize)]
pub struct LigneResultat {
    pub nom: String,
    pub fait: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultatDepots {
    pub lignes: Vec<LigneResultat>,
    pub libere: u64,
}

fn maintenant() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn nom_de(chemin: &Path) -> String {
    chemin.file_name().map_or_else(|| affichable(chemin), |n| n.to_string_lossy().into_owned())
}

impl Service {
    /// Où chercher : les dossiers de projets des Réglages, sinon le profil.
    fn racines_depots(&self) -> Vec<PathBuf> {
        let projets: Vec<PathBuf> = self
            .reglages
            .lock()
            .map(|r| r.projets.iter().map(PathBuf::from).filter(|p| p.is_absolute()).collect())
            .unwrap_or_default();
        if !projets.is_empty() {
            return projets;
        }
        (self.env)("USERPROFILE").map(PathBuf::from).into_iter().collect()
    }

    /// Les branches retirées par Clean, d'après le journal, pas encore remises.
    fn branches_retirees(&self) -> Vec<BrancheRetiree> {
        let mut liste: Vec<BrancheRetiree> = Vec::new();
        for l in self.journal.lire().unwrap_or_default() {
            let (Some(depot), Some(nom)) = (l["depot"].as_str(), l["branche"].as_str()) else { continue };
            let cle = format!("{depot}|{nom}");
            match l["action"].as_str() {
                Some("branche-retiree") => {
                    liste.retain(|r| r.cle != cle);
                    liste.push(BrancheRetiree {
                        cle,
                        depot: depot.to_string(),
                        nom: nom.to_string(),
                        sha: l["sha"].as_str().unwrap_or_default().to_string(),
                        horodatage: l["horodatage"].as_u64().unwrap_or(0),
                    });
                }
                Some("branche-remise" | "branche-non-retiree") => liste.retain(|r| r.cle != cle),
                _ => {}
            }
        }
        liste
    }

    /// Lit les dépôts de vos dossiers de projets (lecture seule, quelques secondes).
    pub fn depots(&self) -> DepotsVue {
        let racines = self.racines_depots();
        let racines_vue = racines.iter().map(|r| affichable(r)).collect();
        let Some(git) = Git::trouver() else {
            return DepotsVue {
                git_absent: true,
                racines: racines_vue,
                depots: Vec::new(),
                place_proposee: 0,
                copies_proposees: 0,
                branches_proposees: 0,
                retirees: self.branches_retirees(),
                corbeilles: Vec::new(),
            };
        };
        let instant = maintenant();
        let lus: Vec<Depot> =
            chercher_depots(&racines, PROFONDEUR).iter().map(|d| git.lire_depot(d, instant)).collect();
        let mut elements = Vec::new();
        let mut depots = Vec::new();
        for (i, d) in lus.into_iter().enumerate() {
            let copies = d
                .copies
                .iter()
                .enumerate()
                .map(|(j, c)| {
                    let cle = format!("c{i}-{j}");
                    elements.push((cle.clone(), Element::Copie { depot: d.racine.clone(), chemin: c.chemin.clone() }));
                    CopieVue {
                        cle,
                        chemin: affichable(&c.chemin),
                        branche: c.branche.clone(),
                        etat: c.etat,
                        fichiers_modifies: c.fichiers_modifies,
                        touchee_le: c.touchee_le,
                        taille: c.taille,
                        proposee: c.etat.proposee() && d.defaut.is_some(),
                    }
                })
                .collect();
            let branches = d
                .branches
                .iter()
                .enumerate()
                .map(|(j, b)| {
                    let cle = format!("b{i}-{j}");
                    elements.push((
                        cle.clone(),
                        Element::Branche { depot: d.racine.clone(), nom: b.nom.clone(), sha: b.sha.clone() },
                    ));
                    BrancheVue {
                        cle,
                        nom: b.nom.clone(),
                        sha: b.sha.chars().take(8).collect(),
                        date: b.date,
                        sujet: b.sujet.clone(),
                        etat: b.etat,
                        proposee: b.etat == EtatBranche::Fusionnee,
                    }
                })
                .collect();
            depots.push(DepotVue {
                nom: nom_de(&d.racine),
                chemin: affichable(&d.racine),
                defaut: d.defaut,
                synchronise_le: d.synchronise_le,
                copies,
                branches,
                erreur: d.erreur,
            });
        }
        let proposees = || depots.iter().flat_map(|d: &DepotVue| d.copies.iter()).filter(|c| c.proposee);
        let place_proposee = proposees().map(|c| c.taille).sum();
        let copies_proposees = proposees().count();
        let volumes: BTreeSet<String> =
            proposees().filter_map(|c| corbeille::volume_de(Path::new(&c.chemin)).ok()).collect();
        let corbeilles = volumes.iter().filter_map(|v| self.corbeille.etat(v).ok()).collect();
        let branches_proposees = depots.iter().flat_map(|d| d.branches.iter()).filter(|b| b.proposee).count();
        if let Ok(mut garde) = self.entretien.depots.lock() {
            *garde = elements;
        }
        if let Ok(mut garde) = self.entretien.resume_depots.lock() {
            *garde = Some((place_proposee, copies_proposees, instant));
        }
        DepotsVue {
            git_absent: false,
            racines: racines_vue,
            depots,
            place_proposee,
            copies_proposees,
            branches_proposees,
            retirees: self.branches_retirees(),
            corbeilles,
        }
    }

    /// Retire les copies de travail et les branches cochées, après une relecture de chacune.
    pub fn nettoyer_depots(&self, cles: &[String]) -> Result<ResultatDepots, String> {
        if cles.is_empty() {
            return Err("Rien n’est coché.".into());
        }
        let git = Git::trouver().ok_or("git est introuvable.")?;
        let elements = self.entretien.depots.lock().map(|e| e.clone()).unwrap_or_default();
        let mut choisis = Vec::new();
        let mut inconnus = 0usize;
        for cle in cles {
            // Un élément inconnu (liste relue entre-temps) est laissé de côté ; le reste part (spec 040).
            match elements.iter().find(|(c, _)| c == cle) {
                Some((_, e)) => choisis.push(e.clone()),
                None => inconnus += 1,
            }
        }
        if choisis.is_empty() {
            return Err("Élément inconnu : relancez la lecture.".into());
        }
        let en_cours = self.systeme.executables_en_cours();
        let mut resultat = ResultatDepots { lignes: Vec::new(), libere: 0 };
        if inconnus > 0 {
            resultat.lignes.push(LigneResultat {
                nom: format!("{inconnus} élément(s)"),
                fait: false,
                message: "Laissé(s) de côté : la liste a changé depuis la lecture. Relisez les dépôts.".into(),
            });
        }
        let instant = maintenant();
        for e in choisis {
            let ligne = match e {
                Element::Copie { depot, chemin } => {
                    self.retirer_copie(&git, &depot, &chemin, &en_cours, instant, &mut resultat.libere)
                }
                Element::Branche { depot, nom, sha } => self.retirer_branche_git(&git, &depot, &nom, &sha, instant),
            };
            resultat.lignes.push(ligne);
        }
        Ok(resultat)
    }

    fn retirer_copie(
        &self,
        git: &Git,
        depot: &Path,
        chemin: &Path,
        en_cours: &[PathBuf],
        instant: u64,
        libere: &mut u64,
    ) -> LigneResultat {
        let nom = nom_de(chemin);
        let refus = |message: String| LigneResultat { nom: nom.clone(), fait: false, message };
        // Relue juste avant le geste : elle doit être encore proposée.
        let relu = git.lire_depot(depot, instant);
        let Some(copie) = relu.copies.iter().find(|c| c.chemin == chemin) else {
            return refus("Laissée de côté : elle n’est plus inscrite dans le dépôt.".into());
        };
        if !copie.etat.proposee() || relu.defaut.is_none() {
            return refus(format!(
                "Laissée de côté : son état a changé ({}).",
                texte_etat(copie.etat, copie.fichiers_modifies)
            ));
        }
        if copie.etat == EtatCopie::Fusionnee {
            if en_cours.iter().any(|p| clean_core::chemins::est_dans(p, chemin)) {
                return refus("Laissée de côté : un programme lancé depuis ce dossier tourne encore.".into());
            }
            if self.interdits.verifier(chemin).is_err() || self.interdits.trop_large(chemin) {
                return refus(format!("Clean ne déplace pas {}.", affichable(chemin)));
            }
            let emplacement = Emplacement {
                libelle: Some(nom.clone()),
                ..Emplacement::simple(chemin.to_path_buf(), Methode::Dossier)
            };
            let a = match apercu::preparer(&emplacement, &[], &self.interdits) {
                Ok(a) => a,
                Err(r) => return refus(format!("Laissée de côté : {r}.")),
            };
            let rapport = match corbeille::executer(&a, &self.interdits, self.corbeille.as_ref()) {
                Ok(r) => r,
                Err(err) => return refus(format!("Rien n’est parti : {err}.")),
            };
            let _ = self.journal.ecrire(REGLE, chemin, &rapport);
            *libere += rapport.total_deplace;
            if !rapport.sautes.is_empty() {
                return refus(format!(
                    "{} fichiers laissés en place (en cours d’utilisation) : la copie reste inscrite.",
                    rapport.sautes.len()
                ));
            }
        }
        match git.elaguer(depot) {
            Ok(()) => LigneResultat {
                nom,
                fait: true,
                message: if copie.etat == EtatCopie::DossierDisparu {
                    "Inscription retirée du dépôt (git worktree prune).".into()
                } else {
                    "Dossier à la corbeille, inscription retirée du dépôt.".into()
                },
            },
            Err(err) => refus(format!("Dossier à la corbeille ; git worktree prune a échoué : {err}.")),
        }
    }

    fn retirer_branche_git(&self, git: &Git, depot: &Path, nom: &str, sha: &str, instant: u64) -> LigneResultat {
        let refus = |message: String| LigneResultat { nom: nom.to_string(), fait: false, message };
        let relu = git.lire_depot(depot, instant);
        let Some(b) = relu.branches.iter().find(|b| b.nom == nom) else {
            return refus("Laissée de côté : la branche n’existe plus ou est extraite.".into());
        };
        if b.sha != sha || b.etat != EtatBranche::Fusionnee {
            return refus("Laissée de côté : la branche a changé depuis la lecture.".into());
        }
        let depot_texte = affichable(depot);
        if let Err(err) = self.journal.ecrire_branche(&depot_texte, nom, sha, "branche-retiree") {
            return refus(format!("Le journal n’a pas pu être écrit, rien n’est retiré : {err}."));
        }
        match git.retirer_branche(depot, nom) {
            Ok(()) => LigneResultat {
                nom: nom.to_string(),
                fait: true,
                message: format!(
                    "Branche retirée ; son dernier commit {} est noté au journal.",
                    &sha[..8.min(sha.len())]
                ),
            },
            Err(err) => {
                let _ = self.journal.ecrire_branche(&depot_texte, nom, sha, "branche-non-retiree");
                refus(format!("git a refusé : {err}"))
            }
        }
    }

    /// Remet une branche retirée par Clean, à son dernier commit noté au journal.
    pub fn remettre_branche(&self, cle: &str) -> Result<String, String> {
        let r = self
            .branches_retirees()
            .into_iter()
            .find(|r| r.cle == cle)
            .ok_or("Cette branche n’a pas été retirée par Clean, ou elle est déjà remise.")?;
        let git = Git::trouver().ok_or("git est introuvable.")?;
        let depot = PathBuf::from(&r.depot);
        git.remettre_branche(&depot, &r.nom, &r.sha).map_err(|e| format!("La branche n’a pas été remise : {e}"))?;
        let _ = self.journal.ecrire_branche(&r.depot, &r.nom, &r.sha, "branche-remise");
        Ok(format!("La branche {} est remise à son dernier commit.", r.nom))
    }

    /// Pour le Bilan : la place des copies fusionnées de la dernière lecture de la session.
    pub fn resume_depots(&self) -> Option<(u64, usize, u64)> {
        self.entretien.resume_depots.lock().ok().and_then(|g| *g)
    }
}

/// L'état d'une copie, en clair.
pub fn texte_etat(etat: EtatCopie, fichiers: usize) -> String {
    match etat {
        EtatCopie::DossierDisparu => "dossier disparu".into(),
        EtatCopie::Fusionnee => "fusionnée, rien en cours".into(),
        EtatCopie::Modifiee => format!("{fichiers} fichier(s) modifié(s)"),
        EtatCopie::NonFusionnee => "commits pas dans la branche par défaut".into(),
        EtatCopie::EnCours => "touchée depuis moins de 7 jours".into(),
        EtatCopie::Verrouillee => "verrouillée".into(),
    }
}
