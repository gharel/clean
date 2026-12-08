//! Copies de travail et branches git (spec 033, ADR 0014).
//!
//! Clean lit l'état des dépôts par l'**exécutable `git`** de l'utilisateur, sans fenêtre, avec des
//! arguments pris dans des listes fermées ([`LECTURES`], [`GESTES`]) : les seules valeurs
//! variables sont des empreintes (SHA) et des noms de branches vérifiés, toujours après
//! `--end-of-options` quand git l'accepte. Chaque appel désactive les crochets du dépôt et le
//! moniteur de fichiers, et n'ouvre jamais d'invite. **Aucun réseau** : l'état distant est celui
//! de la dernière synchronisation de l'utilisateur.
//!
//! Deux gestes seulement, décidés par le service après une relecture : `worktree prune` (après la
//! mise à la corbeille du dossier d'une copie de travail) et `branch -d` (qui refuse de lui-même
//! une branche non fusionnée) ; `branch <nom> <sha>` remet une branche retirée.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::Serialize;

use crate::commande;

/// Options passées à chaque appel : ni crochet, ni moniteur de fichiers, ni verrou facultatif.
const BASE: [&str; 5] = ["-c", "core.fsmonitor=false", "-c", "core.hooksPath=NUL", "--no-optional-locks"];
/// Variables d'environnement de chaque appel : jamais d'invite, ni de mot de passe demandé.
const ENV: [(&str, &str); 3] =
    [("GIT_TERMINAL_PROMPT", "0"), ("GIT_OPTIONAL_LOCKS", "0"), ("GCM_INTERACTIVE", "never")];

/// Les lectures, par leurs arguments constants (les valeurs vérifiées viennent après).
pub const LECTURES: [&[&str]; 9] = [
    &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
    &["show-ref", "--verify", "--quiet"],
    &["worktree", "list", "--porcelain", "-z"],
    &["for-each-ref", FORMAT_REFS, "refs/heads"],
    &["status", "--porcelain=v2", "-z", "--untracked-files=normal"],
    &["merge-base", "--is-ancestor"],
    &["log", "-1", "--format=%ct"],
    // Spec 034 : un fichier est-il suivi, ou ignoré ?
    &["ls-files", "--error-unmatch", "--"],
    &["check-ignore", "-q", "--"],
];
/// Les gestes, par leurs arguments constants.
pub const GESTES: [&[&str]; 3] =
    [&["worktree", "prune"], &["branch", "-d", "--end-of-options"], &["branch", "--end-of-options"]];

const FORMAT_REFS: &str =
    "--format=%(refname:short)%00%(objectname)%00%(upstream:track)%00%(committerdate:unix)%00%(subject)";
/// Une copie de travail touchée depuis moins de ce délai est « En cours ».
pub const EN_COURS_SECONDES: u64 = 7 * 86_400;
const DELAI: Duration = Duration::from_secs(60);

/// Une erreur de git, en clair.
#[derive(Debug, thiserror::Error)]
pub enum ErreurGit {
    #[error("git est introuvable : installez Git for Windows pour cet écran")]
    Introuvable,
    #[error("git n'a pas pu être lancé : {0}")]
    Lancement(#[from] std::io::Error),
    #[error("git a refusé : {0}")]
    Refus(String),
    #[error("valeur refusée par Clean : {0}")]
    Valeur(String),
}

/// L'exécutable git trouvé.
#[derive(Debug, Clone)]
pub struct Git {
    pub exe: PathBuf,
}

impl Git {
    /// git dans le `PATH`, sinon à l'emplacement de Git for Windows.
    pub fn trouver() -> Option<Git> {
        let dans_path = std::env::var_os("PATH")
            .into_iter()
            .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
            .map(|d| d.join("git.exe"));
        let installes = ["ProgramFiles", "ProgramW6432", "LOCALAPPDATA"].into_iter().filter_map(|v| {
            let racine = PathBuf::from(std::env::var_os(v)?);
            Some(if v == "LOCALAPPDATA" {
                racine.join(r"Programs\Git\cmd\git.exe")
            } else {
                racine.join(r"Git\cmd\git.exe")
            })
        });
        dans_path.chain(installes).find(|p| p.is_file()).map(|exe| Git { exe })
    }

    /// Lance git dans `dossier` avec `base` (une entrée de [`LECTURES`] ou [`GESTES`]) suivi de
    /// `valeurs` déjà vérifiées. Rend la sortie, ou l'erreur de git en clair.
    fn lancer(&self, dossier: &Path, base: &[&str], valeurs: &[&str]) -> Result<commande::Sortie, ErreurGit> {
        let connu = LECTURES.iter().chain(GESTES.iter()).any(|l| *l == base);
        if !connu {
            return Err(ErreurGit::Valeur("commande git hors de la liste".into()));
        }
        let mut arguments: Vec<String> = BASE.iter().map(|a| (*a).to_string()).collect();
        arguments.push("-C".into());
        // git ne lit pas le préfixe `\\?\` des chemins longs de Windows.
        let texte = dossier.display().to_string();
        arguments.push(texte.strip_prefix(r"\\?\").map_or_else(|| texte.clone(), str::to_string));
        arguments.extend(base.iter().map(|a| (*a).to_string()));
        arguments.extend(valeurs.iter().map(|a| (*a).to_string()));
        Ok(commande::executer_avec(&self.exe, &arguments, &ENV, DELAI, &AtomicBool::new(false))?)
    }

    fn lire(&self, dossier: &Path, base: &[&str], valeurs: &[&str]) -> Result<Vec<u8>, ErreurGit> {
        let s = self.lancer(dossier, base, valeurs)?;
        if s.code == Some(0) { Ok(s.sortie) } else { Err(ErreurGit::Refus(commande::texte(&s.erreur).trim().into())) }
    }

    /// Vrai si la commande réussit (code 0), faux si elle répond non (code 1).
    fn oui(&self, dossier: &Path, base: &[&str], valeurs: &[&str]) -> Result<bool, ErreurGit> {
        let s = self.lancer(dossier, base, valeurs)?;
        match s.code {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(ErreurGit::Refus(commande::texte(&s.erreur).trim().into())),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Valeurs vérifiées
// ---------------------------------------------------------------------------------------------

/// Une empreinte de commit complète (SHA-1 ou SHA-256), en hexadécimal.
pub fn sha_valide(s: &str) -> bool {
    (s.len() == 40 || s.len() == 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Un nom de branche locale que git accepte et qui ne peut pas passer pour une option
/// (règles de `git check-ref-format`, en plus strict).
pub fn nom_branche_valide(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with(['-', '/', '.'])
        && !s.ends_with(['/', '.'])
        && !s.ends_with(".lock")
        && !s.contains("..")
        && !s.contains("@{")
        && !s.contains("//")
        && s != "@"
        && !s.chars().any(|c| c.is_control() || c.is_whitespace() || "~^:?*[\\\"'".contains(c))
}

// ---------------------------------------------------------------------------------------------
// Lecture des sorties (testée sur des sorties enregistrées)
// ---------------------------------------------------------------------------------------------

/// Une copie de travail lue par `worktree list --porcelain -z`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CopieBrute {
    pub chemin: PathBuf,
    pub sha: String,
    /// Nom court de la branche extraite (`None` : tête détachée).
    pub branche: Option<String>,
    pub nue: bool,
    pub verrouillee: bool,
    /// git la dit retirable : son dossier a disparu.
    pub disparue: bool,
}

/// Lit la sortie de `worktree list --porcelain -z` : champs séparés par NUL, copies par un NUL vide.
pub fn lire_copies(octets: &[u8]) -> Vec<CopieBrute> {
    let texte = String::from_utf8_lossy(octets);
    let mut copies = Vec::new();
    let mut courante: Option<CopieBrute> = None;
    for champ in texte.split('\0') {
        if champ.is_empty() {
            copies.extend(courante.take());
            continue;
        }
        let (cle, valeur) = champ.split_once(' ').unwrap_or((champ, ""));
        match cle {
            "worktree" => {
                copies.extend(courante.take());
                courante = Some(CopieBrute { chemin: PathBuf::from(valeur.replace('/', "\\")), ..Default::default() });
            }
            "HEAD" => {
                if let Some(c) = courante.as_mut() {
                    c.sha = valeur.to_string();
                }
            }
            "branch" => {
                if let Some(c) = courante.as_mut() {
                    c.branche = Some(valeur.strip_prefix("refs/heads/").unwrap_or(valeur).to_string());
                }
            }
            "bare" => courante.iter_mut().for_each(|c| c.nue = true),
            "locked" => courante.iter_mut().for_each(|c| c.verrouillee = true),
            "prunable" => courante.iter_mut().for_each(|c| c.disparue = true),
            _ => {}
        }
    }
    copies.extend(courante);
    copies
}

/// Une branche locale lue par `for-each-ref`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrancheBrute {
    pub nom: String,
    pub sha: String,
    /// La branche suivie a disparu du dépôt distant (`[gone]`).
    pub distante_disparue: bool,
    pub date: u64,
    pub sujet: String,
}

/// Lit la sortie de `for-each-ref` au format [`FORMAT_REFS`] (champs séparés par NUL).
pub fn lire_branches(octets: &[u8]) -> Vec<BrancheBrute> {
    String::from_utf8_lossy(octets)
        .lines()
        .filter_map(|l| {
            let mut c = l.split('\0');
            let nom = c.next()?.to_string();
            let sha = c.next()?.to_string();
            let suivi = c.next().unwrap_or_default();
            let date = c.next().and_then(|d| d.trim().parse().ok()).unwrap_or(0);
            let sujet = c.next().unwrap_or_default().to_string();
            (nom_branche_valide(&nom) && sha_valide(&sha)).then(|| BrancheBrute {
                nom,
                sha,
                distante_disparue: suivi.contains("gone"),
                date,
                sujet,
            })
        })
        .collect()
}

/// Le nombre de fichiers modifiés ou non suivis (hors ignorés) d'un `status --porcelain=v2 -z`.
/// Une entrée renommée (`2 …`) porte un second chemin, qui ne compte pas.
pub fn fichiers_modifies(octets: &[u8]) -> usize {
    let mut n = 0;
    let mut sauter = false;
    for champ in String::from_utf8_lossy(octets).split('\0') {
        if sauter {
            sauter = false;
            continue;
        }
        match champ.chars().next() {
            Some('1' | 'u' | '?') => n += 1,
            Some('2') => {
                n += 1;
                sauter = true;
            }
            _ => {}
        }
    }
    n
}

// ---------------------------------------------------------------------------------------------
// État d'un dépôt
// ---------------------------------------------------------------------------------------------

/// L'état d'une copie de travail, du plus sûr au moins sûr.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EtatCopie {
    /// Inscrite mais son dossier a disparu : `worktree prune` seul.
    DossierDisparu,
    /// Fusionnée dans la branche par défaut, rien en cours : proposée, cochée d'office.
    Fusionnee,
    /// Fichiers modifiés ou non suivis : jamais proposée.
    Modifiee,
    /// Des commits qui ne sont pas dans la branche par défaut : jamais proposée.
    NonFusionnee,
    /// Touchée depuis moins de 7 jours : jamais proposée.
    EnCours,
    /// Verrouillée par `git worktree lock` : jamais proposée.
    Verrouillee,
}

impl EtatCopie {
    pub fn proposee(self) -> bool {
        matches!(self, EtatCopie::DossierDisparu | EtatCopie::Fusionnee)
    }
}

/// Une copie de travail, hors la principale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Copie {
    pub chemin: PathBuf,
    pub branche: Option<String>,
    pub sha: String,
    pub etat: EtatCopie,
    pub fichiers_modifies: usize,
    /// Dernier commit ou dernière écriture à la racine, en secondes depuis 1970.
    pub touchee_le: Option<u64>,
    /// Taille sur le disque (0 pour un dossier disparu).
    pub taille: u64,
}

/// L'état d'une branche locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EtatBranche {
    /// Contenue dans la branche par défaut : proposée.
    Fusionnee,
    /// Sa branche distante a disparu, mais elle n'est pas fusionnée : montrée seulement.
    DistanteDisparue,
    NonFusionnee,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Branche {
    pub nom: String,
    pub sha: String,
    pub date: u64,
    pub sujet: String,
    pub etat: EtatBranche,
}

/// Un dépôt, ses copies de travail et ses branches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Depot {
    pub racine: PathBuf,
    /// La branche par défaut (« origin/main », « main »…) ; `None` : rien n'est proposé.
    pub defaut: Option<String>,
    /// Date de la dernière synchronisation (`FETCH_HEAD`), en secondes depuis 1970.
    pub synchronise_le: Option<u64>,
    pub copies: Vec<Copie>,
    pub branches: Vec<Branche>,
    /// Une lecture a échoué : ce qui a été lu est montré, rien d'autre n'est proposé.
    pub erreur: Option<String>,
}

fn secondes(t: std::time::SystemTime) -> Option<u64> {
    t.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs())
}

impl Git {
    /// La branche par défaut : `origin/HEAD`, sinon `main`, sinon `master`.
    pub fn branche_par_defaut(&self, depot: &Path) -> Option<String> {
        if let Ok(o) = self.lire(depot, LECTURES[0], &[]) {
            let r = String::from_utf8_lossy(&o).trim().to_string();
            if let Some(nom) = r.strip_prefix("refs/remotes/") {
                return Some(nom.to_string());
            }
        }
        ["main", "master"]
            .into_iter()
            .find(|n| matches!(self.oui(depot, LECTURES[1], &[&format!("refs/heads/{n}")]), Ok(true)))
            .map(str::to_string)
    }

    /// Vrai si `sha` est contenu dans `defaut`.
    pub fn fusionne(&self, depot: &Path, sha: &str, defaut: &str) -> Result<bool, ErreurGit> {
        if !sha_valide(sha) || !(nom_branche_valide(defaut)) {
            return Err(ErreurGit::Valeur(format!("{sha} {defaut}")));
        }
        self.oui(depot, LECTURES[5], &[sha, defaut])
    }

    fn date_commit(&self, depot: &Path, sha: &str) -> Option<u64> {
        if !sha_valide(sha) {
            return None;
        }
        let o = self.lire(depot, LECTURES[6], &[sha]).ok()?;
        String::from_utf8_lossy(&o).trim().parse().ok()
    }

    /// L'état d'une copie de travail (hors principale), relu en entier.
    pub fn etat_copie(&self, depot: &Path, brute: &CopieBrute, defaut: Option<&str>, maintenant: u64) -> Copie {
        let mut copie = Copie {
            chemin: brute.chemin.clone(),
            branche: brute.branche.clone(),
            sha: brute.sha.clone(),
            etat: EtatCopie::NonFusionnee,
            fichiers_modifies: 0,
            touchee_le: None,
            taille: 0,
        };
        if brute.disparue || !brute.chemin.is_dir() {
            copie.etat = EtatCopie::DossierDisparu;
            return copie;
        }
        copie.taille = crate::mesure::mesurer(&brute.chemin).taille;
        let racine = std::fs::metadata(&brute.chemin).and_then(|m| m.modified()).ok().and_then(secondes);
        copie.touchee_le = self.date_commit(depot, &brute.sha).into_iter().chain(racine).max();
        if brute.verrouillee {
            copie.etat = EtatCopie::Verrouillee;
            return copie;
        }
        match self.lire(&brute.chemin, LECTURES[4], &[]) {
            Ok(o) => copie.fichiers_modifies = fichiers_modifies(&o),
            Err(_) => return copie,
        }
        if copie.fichiers_modifies > 0 {
            copie.etat = EtatCopie::Modifiee;
            return copie;
        }
        let fusionnee = defaut.is_some_and(|d| matches!(self.fusionne(depot, &brute.sha, d), Ok(true)));
        copie.etat = if !fusionnee {
            EtatCopie::NonFusionnee
        } else if copie.touchee_le.is_some_and(|t| maintenant.saturating_sub(t) < EN_COURS_SECONDES) {
            EtatCopie::EnCours
        } else {
            EtatCopie::Fusionnee
        };
        copie
    }

    /// Lit un dépôt : sa branche par défaut, ses copies de travail et ses branches locales.
    pub fn lire_depot(&self, racine: &Path, maintenant: u64) -> Depot {
        let mut depot = Depot {
            racine: racine.to_path_buf(),
            defaut: self.branche_par_defaut(racine),
            synchronise_le: std::fs::metadata(racine.join(r".git\FETCH_HEAD"))
                .and_then(|m| m.modified())
                .ok()
                .and_then(secondes),
            copies: Vec::new(),
            branches: Vec::new(),
            erreur: None,
        };
        let brutes = match self.lire(racine, LECTURES[2], &[]) {
            Ok(o) => lire_copies(&o),
            Err(e) => {
                depot.erreur = Some(e.to_string());
                return depot;
            }
        };
        let defaut = depot.defaut.clone();
        // La première est la copie principale : jamais touchée.
        let extraites: Vec<String> = brutes.iter().filter_map(|c| c.branche.clone()).collect();
        depot.copies = brutes
            .iter()
            .skip(1)
            .filter(|c| !c.nue)
            .map(|c| self.etat_copie(racine, c, defaut.as_deref(), maintenant))
            .collect();
        let branches = match self.lire(racine, LECTURES[3], &[]) {
            Ok(o) => lire_branches(&o),
            Err(e) => {
                depot.erreur = Some(e.to_string());
                return depot;
            }
        };
        let nom_defaut = defaut.as_deref().map(|d| d.rsplit_once('/').map_or(d, |(_, n)| n).to_string());
        depot.branches = branches
            .into_iter()
            .filter(|b| Some(&b.nom) != nom_defaut.as_ref() && !extraites.contains(&b.nom))
            .map(|b| {
                let fusionnee = defaut.as_deref().is_some_and(|d| matches!(self.fusionne(racine, &b.sha, d), Ok(true)));
                let etat = if fusionnee {
                    EtatBranche::Fusionnee
                } else if b.distante_disparue {
                    EtatBranche::DistanteDisparue
                } else {
                    EtatBranche::NonFusionnee
                };
                Branche { nom: b.nom, sha: b.sha, date: b.date, sujet: b.sujet, etat }
            })
            .collect();
        depot
    }

    // -----------------------------------------------------------------------------------------
    // Gestes (au clic, après relecture par le service)
    // -----------------------------------------------------------------------------------------

    /// `git worktree prune` : retire du dépôt l'inscription des copies dont le dossier a disparu.
    pub fn elaguer(&self, depot: &Path) -> Result<(), ErreurGit> {
        self.lire(depot, GESTES[0], &[]).map(|_| ())
    }

    /// `git branch -d` : git refuse de lui-même une branche non fusionnée.
    pub fn retirer_branche(&self, depot: &Path, nom: &str) -> Result<(), ErreurGit> {
        if !nom_branche_valide(nom) {
            return Err(ErreurGit::Valeur(nom.into()));
        }
        self.lire(depot, GESTES[1], &[nom]).map(|_| ())
    }

    /// `git branch <nom> <sha>` : remet une branche retirée par Clean (git refuse si le nom est pris).
    pub fn remettre_branche(&self, depot: &Path, nom: &str, sha: &str) -> Result<(), ErreurGit> {
        if !nom_branche_valide(nom) || !sha_valide(sha) {
            return Err(ErreurGit::Valeur(format!("{nom} {sha}")));
        }
        self.lire(depot, GESTES[2], &[nom, sha]).map(|_| ())
    }
}

// ---------------------------------------------------------------------------------------------
// Où chercher
// ---------------------------------------------------------------------------------------------

/// Dossiers jamais parcourus : synchronisation, dépendances, builds, données d'applications.
const IGNORES: [&str; 14] = [
    "appdata",
    "node_modules",
    "target",
    "vendor",
    ".venv",
    "venv",
    "onedrive",
    "dropbox",
    "google drive",
    "iclouddrive",
    "$recycle.bin",
    "windows",
    "program files",
    "program files (x86)",
];

/// Les dépôts (dossiers qui contiennent un dossier `.git`) sous `racines`, jusqu'à `profondeur`
/// niveaux, sans traverser de jonction ni de lien, sans entrer dans un dépôt trouvé.
/// Ce que git dit d'un fichier d'un dépôt (spec 034).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuiviFichier {
    Suivi,
    Ignore,
    NonSuivi,
}

impl Git {
    /// Suivi, ignoré, ou ni l'un ni l'autre ; `relatif` est le chemin dans le dépôt.
    pub fn suivi(&self, depot: &Path, relatif: &str) -> Result<SuiviFichier, ErreurGit> {
        let relatif = relatif.replace('\\', "/");
        if relatif.is_empty() || relatif.chars().any(char::is_control) {
            return Err(ErreurGit::Valeur("chemin vide".into()));
        }
        if self.oui(depot, LECTURES[7], &[&relatif])? {
            return Ok(SuiviFichier::Suivi);
        }
        Ok(if self.oui(depot, LECTURES[8], &[&relatif])? { SuiviFichier::Ignore } else { SuiviFichier::NonSuivi })
    }
}

/// Le dépôt git qui contient `fichier` (le dossier qui porte `.git`), s'il y en a un.
pub fn depot_de(fichier: &Path) -> Option<PathBuf> {
    fichier.ancestors().skip(1).find(|d| d.join(".git").exists()).map(Path::to_path_buf)
}

pub fn chercher_depots(racines: &[PathBuf], profondeur: usize) -> Vec<PathBuf> {
    let mut trouves = Vec::new();
    let mut pile: Vec<(PathBuf, usize)> = racines.iter().map(|r| (r.clone(), 0)).collect();
    while let Some((dossier, niveau)) = pile.pop() {
        if dossier.join(".git").is_dir() {
            if !trouves.contains(&dossier) {
                trouves.push(dossier);
            }
            continue;
        }
        if niveau >= profondeur {
            continue;
        }
        let Ok(lecture) = std::fs::read_dir(&dossier) else { continue };
        for e in lecture.flatten() {
            let Ok(t) = e.file_type() else { continue };
            // Une jonction ou un lien symbolique est un lien pour Rust : jamais suivi.
            if !t.is_dir() || t.is_symlink() {
                continue;
            }
            let nom = e.file_name().to_string_lossy().to_lowercase();
            if nom.starts_with('.') || nom.starts_with("onedrive") || IGNORES.contains(&nom.as_str()) {
                continue;
            }
            pile.push((e.path(), niveau + 1));
        }
    }
    trouves.sort();
    trouves
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA_A: &str = "1111111111111111111111111111111111111111";
    const SHA_B: &str = "2222222222222222222222222222222222222222";

    #[test]
    fn copies_lues_depuis_la_sortie_de_git() {
        let sortie = format!(
            "worktree C:/www/site\0HEAD {SHA_A}\0branch refs/heads/main\0\0\
             worktree C:/www/site/.claude/worktrees/tache-a\0HEAD {SHA_B}\0branch refs/heads/claude/tache-a\0\0\
             worktree C:/www/site/.claude/worktrees/tache-b\0HEAD {SHA_B}\0detached\0prunable gitdir file points to non-existent location\0\0\
             worktree C:/www/site/.claude/worktrees/tache-c\0HEAD {SHA_B}\0branch refs/heads/c\0locked\0\0"
        );
        let c = lire_copies(sortie.as_bytes());
        assert_eq!(c.len(), 4);
        assert_eq!(c[0].chemin, PathBuf::from(r"C:\www\site"));
        assert_eq!(c[1].branche.as_deref(), Some("claude/tache-a"));
        assert_eq!(c[1].sha, SHA_B);
        assert!(c[2].disparue && c[2].branche.is_none());
        assert!(c[3].verrouillee);
    }

    #[test]
    fn branches_lues_depuis_la_sortie_de_git() {
        let sortie = format!(
            "main\0{SHA_A}\0\01733600000\0Premier\nclaude/tache-a\0{SHA_B}\0[gone]\01733000000\0Tâche : a\n-pas-valide\0{SHA_B}\0\00\0x\n"
        );
        let b = lire_branches(sortie.as_bytes());
        assert_eq!(b.len(), 2);
        assert_eq!(b[1].nom, "claude/tache-a");
        assert!(b[1].distante_disparue);
        assert_eq!(b[1].date, 1_733_000_000);
        assert_eq!(b[1].sujet, "Tâche : a");
    }

    #[test]
    fn fichiers_modifies_comptes() {
        assert_eq!(fichiers_modifies(b""), 0);
        let s = b"1 .M N... 100644 100644 100644 a a a.txt\0? nouveau.txt\x002 R. N... 100644 100644 100644 a a R100 b.txt\0a.txt\0";
        assert_eq!(fichiers_modifies(s), 3);
    }

    #[test]
    fn valeurs_verifiees() {
        assert!(sha_valide(SHA_A));
        assert!(!sha_valide("123"));
        assert!(!sha_valide(&"g".repeat(40)));
        for bon in ["main", "claude/tache-a", "codex/x_1", "fix-é"] {
            assert!(nom_branche_valide(bon), "{bon}");
        }
        for mauvais in ["", "-D", "--force", "a..b", "a b", "a~1", "x.lock", "a/", "@", "a@{1}", "a\"b", "a\\b", ".x"] {
            assert!(!nom_branche_valide(mauvais), "{mauvais}");
        }
    }

    /// Jamais de réseau, jamais de geste destructif : le module ne nomme aucun de ces verbes.
    #[test]
    fn ni_reseau_ni_force() {
        let source = include_str!("git.rs");
        let source = source.split("#[cfg(test)]").next().unwrap_or_default();
        for interdit in [
            "\"fetch\"",
            "\"pull\"",
            "\"push\"",
            "\"ls-remote\"",
            "\"reset\"",
            "\"clean\"",
            "\"gc\"",
            "\"-D\"",
            "\"--force\"",
            "\"-f\"",
            "\"remove\"",
            "\"checkout\"",
            "\"switch\"",
            "\"rebase\"",
            "\"merge\"",
        ] {
            assert!(!source.contains(interdit), "« {interdit} » trouvé");
        }
        for l in LECTURES.iter().chain(GESTES.iter()) {
            assert!(!l.iter().any(|a| a.contains("force") || *a == "-D"));
        }
    }
}
