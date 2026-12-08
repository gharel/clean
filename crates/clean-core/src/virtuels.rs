//! Disques virtuels de WSL et de Docker Desktop (spec 008) : les trouver, estimer ce qu'ils
//! rendraient, les **compacter** (aucune donnée retirée) et, pour Docker, retirer ce qui ne sert
//! plus (définitif, ADR 0002).
//!
//! Garde-fous :
//! - l'aide élevée (`--compacter <identifiant>`) ne reçoit jamais de chemin : seulement
//!   `wsl:{GUID}` ou `docker`, et elle relit elle-même le chemin dans le registre ou dans les
//!   réglages de Docker ;
//! - les commandes lancées sont toutes construites dans [`commandes`] ; aucune ne retire un volume
//!   Docker ni une distribution (un test lit ce fichier pour le vérifier) ;
//! - ce module ne décide de rien arrêter : le service n'appelle [`Outils::arreter_wsl`] qu'après
//!   la validation d'un aperçu qui l'annonce.

use std::fs;
use std::io::{self, Read, Write};
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::catalogue::{Emplacement, Environnement, Methode, Source};
use crate::eleve::{self, ErreurRapide};
use crate::win;

/// Ordre de l'aide élevée : `clean-app.exe --compacter <identifiant> --canal <nom>`.
pub const ARG_COMPACTER: &str = "--compacter";
/// Identifiant du disque de Docker Desktop.
pub const DOCKER: &str = "docker";
const PREFIXE_WSL: &str = "wsl:";
const LXSS: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
/// Variable d'un monde d'essai : des distributions factices, jamais lue pour le vrai profil.
pub const VARIABLE_ESSAI_LXSS: &str = "CLEAN_ESSAI_LXSS";

const MSG_COMPACTE: u8 = 4;
const MSG_VIVANT: u8 = 5;
/// Le principal abandonne après ce délai sans nouvelles de l'aide (elle en donne toutes les 2 s).
const SANS_NOUVELLES_MS: u32 = 30_000;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Genre {
    Wsl,
    Docker,
}

/// Un disque virtuel trouvé sur ce PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisqueVirtuel {
    /// `wsl:{GUID}` ou `docker` : ce que la fenêtre et l'aide élevée se transmettent.
    pub id: String,
    pub genre: Genre,
    /// Nom affiché : la distribution, ou « Docker Desktop ».
    pub nom: String,
    /// La distribution WSL à nommer dans les commandes (`wsl -d`).
    pub distribution: Option<String>,
    pub fichier: PathBuf,
}

// ---------------------------------------------------------------------------------------------
// Trouver les disques
// ---------------------------------------------------------------------------------------------

/// Lecture du registre de l'utilisateur (un faux dans les tests).
pub trait Registre {
    fn sous_cles(&self, cle: &str) -> Vec<String>;
    fn texte(&self, cle: &str, valeur: &str) -> Option<String>;
    /// Valeur DWORD (version de WSL d'une distribution) ; aucune par défaut.
    fn nombre(&self, _cle: &str, _valeur: &str) -> Option<u32> {
        None
    }
}

/// Le registre de l'utilisateur courant, en lecture seule.
pub struct RegistreReel;

impl Registre for RegistreReel {
    fn sous_cles(&self, cle: &str) -> Vec<String> {
        win::sous_cles(win::Ruche::Utilisateur, cle)
    }

    fn texte(&self, cle: &str, valeur: &str) -> Option<String> {
        win::texte_registre(win::Ruche::Utilisateur, cle, valeur)
    }

    fn nombre(&self, cle: &str, valeur: &str) -> Option<u32> {
        win::dword_utilisateur(cle, valeur)
    }
}

/// Registre d'un monde d'essai : `guid|nom|base|fichier` séparés par `;`.
struct RegistreEssai(Vec<[String; 4]>);

impl RegistreEssai {
    fn lire(texte: &str) -> RegistreEssai {
        RegistreEssai(
            texte
                .split(';')
                .filter_map(|e| {
                    let mut champs = e.split('|').map(str::to_string);
                    Some([champs.next()?, champs.next()?, champs.next()?, champs.next().unwrap_or_default()])
                })
                .collect(),
        )
    }
}

impl Registre for RegistreEssai {
    fn sous_cles(&self, cle: &str) -> Vec<String> {
        if cle == LXSS { self.0.iter().map(|e| e[0].clone()).collect() } else { Vec::new() }
    }

    fn texte(&self, cle: &str, valeur: &str) -> Option<String> {
        let entree = self.0.iter().find(|e| cle == format!(r"{LXSS}\{}", e[0]))?;
        match valeur {
            "DistributionName" => Some(entree[1].clone()),
            "BasePath" => Some(entree[2].clone()),
            "VhdFileName" => Some(entree[3].clone()).filter(|f| !f.is_empty()),
            _ => None,
        }
    }
}

/// Vrai si `env` est l'environnement réel de ce processus (le registre lui appartient).
fn profil_reel(env: Environnement<'_>) -> bool {
    match (env("LOCALAPPDATA"), std::env::var("LOCALAPPDATA").ok()) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(&b),
        _ => false,
    }
}

/// `{8-4-4-4-12}` en hexadécimal.
pub fn guid_valide(texte: &str) -> bool {
    let Some(interieur) = texte.strip_prefix('{').and_then(|t| t.strip_suffix('}')) else { return false };
    let parties: Vec<&str> = interieur.split('-').collect();
    parties.len() == 5
        && parties.iter().zip([8, 4, 4, 4, 12]).all(|(p, n)| p.len() == n && p.bytes().all(|c| c.is_ascii_hexdigit()))
}

/// Un identifiant que l'aide élevée accepte : `docker` ou `wsl:{GUID}`.
pub fn id_valide(id: &str) -> bool {
    id == DOCKER || id.strip_prefix(PREFIXE_WSL).is_some_and(guid_valide)
}

/// Un nom de distribution sûr à passer à `wsl -d` (jamais pris pour une option).
fn nom_distribution_valide(nom: &str) -> bool {
    nom.len() <= 64
        && nom.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && nom.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// Le fichier d'une distribution : `BasePath` (sans `\\?\`) et un simple nom en `.vhdx`.
fn chemin_vhdx(base: &str, nom: &str) -> Option<PathBuf> {
    let base = base.strip_prefix(r"\\?\").unwrap_or(base);
    if base.starts_with(r"\\") || nom.contains(['\\', '/', ':']) || nom.starts_with('.') {
        return None;
    }
    if !nom.to_ascii_lowercase().ends_with(".vhdx") {
        return None;
    }
    let base = PathBuf::from(base);
    base.is_absolute().then(|| base.join(nom))
}

/// Un vrai fichier (ni lien ni dossier), en `.vhdx`.
fn fichier_reel(chemin: &Path) -> bool {
    chemin.extension().is_some_and(|e| e.eq_ignore_ascii_case("vhdx"))
        && fs::symlink_metadata(chemin).is_ok_and(|m| m.is_file() && m.file_attributes() & win::ATTR_REPARSE == 0)
}

/// Les disques des distributions WSL de l'utilisateur, lus dans `HKCU\…\Lxss` (sans ceux de
/// Docker Desktop, rangés à part).
pub fn distributions(registre: &dyn Registre) -> Vec<DisqueVirtuel> {
    let mut liste = Vec::new();
    for guid in registre.sous_cles(LXSS) {
        if !guid_valide(&guid) {
            continue;
        }
        let cle = format!(r"{LXSS}\{guid}");
        let Some(nom) = registre.texte(&cle, "DistributionName").filter(|n| nom_distribution_valide(n)) else {
            continue;
        };
        if nom.to_ascii_lowercase().starts_with("docker-desktop") {
            continue;
        }
        let Some(base) = registre.texte(&cle, "BasePath") else { continue };
        let fichier = registre.texte(&cle, "VhdFileName").unwrap_or_else(|| "ext4.vhdx".into());
        let Some(fichier) = chemin_vhdx(&base, &fichier) else { continue };
        if fichier_reel(&fichier) {
            liste.push(DisqueVirtuel {
                id: format!("{PREFIXE_WSL}{guid}"),
                genre: Genre::Wsl,
                nom: nom.clone(),
                distribution: Some(nom),
                fichier,
            });
        }
    }
    liste.sort_by(|a, b| a.nom.cmp(&b.nom));
    liste
}

/// Le dossier choisi dans les réglages de Docker Desktop (`customWslDistroDir`), s'il y en a un.
fn dossier_docker_regle(env: Environnement<'_>) -> Option<PathBuf> {
    let appdata = env("APPDATA")?;
    for nom in ["settings-store.json", "settings.json"] {
        let Ok(texte) = fs::read_to_string(Path::new(&appdata).join("Docker").join(nom)) else { continue };
        let Ok(serde_json::Value::Object(carte)) = serde_json::from_str::<serde_json::Value>(&texte) else {
            continue;
        };
        for (cle, valeur) in carte {
            if cle.eq_ignore_ascii_case("customWslDistroDir")
                && let Some(texte) = valeur.as_str().filter(|t| !t.trim().is_empty())
            {
                let dossier = PathBuf::from(texte.trim().strip_prefix(r"\\?\").unwrap_or(texte.trim()));
                if dossier.is_absolute() && !texte.starts_with(r"\\") {
                    return Some(dossier);
                }
            }
        }
    }
    None
}

/// Où Docker Desktop range son disque, dans l'ordre : le dossier de ses réglages, l'emplacement
/// par défaut (`%LOCALAPPDATA%\Docker\wsl`), l'ancienne distribution `docker-desktop-data`.
fn candidats_docker(env: Environnement<'_>, registre: &dyn Registre) -> Vec<PathBuf> {
    let mut candidats = Vec::new();
    if let Some(dossier) = dossier_docker_regle(env) {
        candidats.push(dossier.join("disk").join("docker_data.vhdx"));
        candidats.push(dossier.join("data").join("ext4.vhdx"));
    }
    if let Some(local) = env("LOCALAPPDATA").filter(|l| Path::new(l).is_absolute()) {
        let wsl = Path::new(&local).join("Docker").join("wsl");
        candidats.push(wsl.join("disk").join("docker_data.vhdx"));
        candidats.push(wsl.join("data").join("ext4.vhdx"));
    }
    for guid in registre.sous_cles(LXSS).into_iter().filter(|g| guid_valide(g)) {
        let cle = format!(r"{LXSS}\{guid}");
        if registre.texte(&cle, "DistributionName").as_deref() == Some("docker-desktop-data")
            && let Some(base) = registre.texte(&cle, "BasePath")
            && let Some(fichier) = chemin_vhdx(&base, "ext4.vhdx")
        {
            candidats.push(fichier);
        }
    }
    candidats
}

/// Le disque de Docker Desktop, s'il existe.
pub fn docker(env: Environnement<'_>, registre: &dyn Registre) -> Option<DisqueVirtuel> {
    let fichier = candidats_docker(env, registre).into_iter().find(|f| fichier_reel(f))?;
    Some(DisqueVirtuel {
        id: DOCKER.into(),
        genre: Genre::Docker,
        nom: "Docker Desktop".into(),
        distribution: None,
        fichier,
    })
}

/// Tous les disques virtuels de ce profil. Le registre n'est lu que pour le vrai profil ; un
/// monde d'essai donne ses distributions par [`VARIABLE_ESSAI_LXSS`].
pub fn disques(env: Environnement<'_>) -> Vec<DisqueVirtuel> {
    avec_registre(env, |registre| {
        let mut liste = distributions(registre);
        liste.extend(docker(env, registre));
        liste
    })
}

fn avec_registre<T>(env: Environnement<'_>, faire: impl FnOnce(&dyn Registre) -> T) -> T {
    if profil_reel(env) {
        faire(&RegistreReel)
    } else {
        faire(&RegistreEssai::lire(&env(VARIABLE_ESSAI_LXSS).unwrap_or_default()))
    }
}

/// Les distributions WSL, en information (règle `wsl-distributions`, spec 035) : leur disque,
/// leur version de WSL, la distribution par défaut, la date de dernière écriture du disque, et
/// les commandes pour la retirer vous-même. Clean ne lance jamais ces commandes.
pub(crate) fn distributions_montrees(env: Environnement<'_>) -> Vec<Emplacement> {
    avec_registre(env, |registre| {
        let defaut = registre.texte(LXSS, "DefaultDistribution").map(|g| g.to_ascii_lowercase());
        distributions(registre)
            .into_iter()
            .filter_map(|d| {
                let guid = d.id.strip_prefix(PREFIXE_WSL)?.to_string();
                let mut details = Vec::new();
                if let Some(v) = registre.nombre(&format!(r"{LXSS}\{guid}"), "Version") {
                    details.push(format!("WSL\u{a0}{v}"));
                }
                if defaut.as_deref() == Some(guid.to_ascii_lowercase().as_str()) {
                    details.push("par défaut".to_string());
                }
                let libelle =
                    if details.is_empty() { d.nom.clone() } else { format!("{} ({})", d.nom, details.join(", ")) };
                let dossier = d.fichier.parent()?.to_path_buf();
                Some(Emplacement {
                    utilise_le: modifie(&d.fichier),
                    commandes: crate::montrees::retirer_distribution(&d.nom),
                    fichiers: vec![d.fichier],
                    libelle: Some(libelle),
                    ..Emplacement::simple(dossier, Methode::Fichiers)
                })
            })
            .collect()
    })
}

/// Les emplacements des règles `wsl` et `docker` du catalogue : un par disque.
pub(crate) fn emplacements(source: Source, env: Environnement<'_>) -> Vec<Emplacement> {
    let genre = if source == Source::Docker { Genre::Docker } else { Genre::Wsl };
    disques(env)
        .into_iter()
        .filter(|d| d.genre == genre)
        .filter_map(|d| {
            let dossier = d.fichier.parent()?.to_path_buf();
            Some(Emplacement {
                fichiers: vec![d.fichier],
                libelle: Some(d.nom),
                virtuel: Some(d.id),
                ..Emplacement::simple(dossier, Methode::Compacter)
            })
        })
        .collect()
}

/// L'aide élevée retrouve le disque d'après son identifiant, dans le vrai registre et les vrais
/// réglages de Docker : jamais d'après un chemin reçu.
pub fn resoudre_id(id: &str) -> Result<DisqueVirtuel, String> {
    if !id_valide(id) {
        return Err(format!("identifiant « {id} » refusé"));
    }
    let env = crate::catalogue::environnement_reel;
    let disque = if id == DOCKER {
        docker(&env, &RegistreReel)
    } else {
        distributions(&RegistreReel).into_iter().find(|d| d.id == id)
    };
    disque.ok_or_else(|| "ce disque virtuel n’existe plus".into())
}

/// Taille occupée par le fichier (un disque creux occupe moins que sa longueur).
pub fn taille(fichier: &Path) -> Option<u64> {
    win::taille_occupee(fichier).ok()
}

/// Date de dernière écriture du fichier, en secondes depuis 1970.
pub fn modifie(fichier: &Path) -> Option<u64> {
    let date = fs::metadata(fichier).ok()?.modified().ok()?;
    date.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs())
}

// ---------------------------------------------------------------------------------------------
// Commandes et lecture de leurs sorties
// ---------------------------------------------------------------------------------------------

/// Toutes les lignes de commande que Clean construit pour WSL et Docker.
pub mod commandes {
    fn v(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).to_string()).collect()
    }

    pub fn wsl_version() -> Vec<String> {
        v(&["--version"])
    }

    pub fn wsl_en_cours() -> Vec<String> {
        v(&["--list", "--running", "--quiet"])
    }

    /// Lancée seulement dans une distribution qui tourne déjà.
    pub fn df(distribution: &str) -> Vec<String> {
        v(&["-d", distribution, "--exec", "df", "-B1", "--output=used", "/"])
    }

    /// Lancée seulement dans une distribution qui tourne déjà.
    pub fn programmes(distribution: &str) -> Vec<String> {
        v(&["-d", distribution, "--exec", "ps", "-eo", "comm="])
    }

    pub fn arreter() -> Vec<String> {
        v(&["--shutdown"])
    }

    /// Le mode creux, sans jamais forcer : si WSL le refuse, Clean passe au compactage classique.
    pub fn creux(distribution: &str) -> Vec<String> {
        v(&["--manage", distribution, "--set-sparse", "true"])
    }

    pub fn fstrim(distribution: &str) -> Vec<String> {
        v(&["-d", distribution, "-u", "root", "--exec", "fstrim", "-av"])
    }

    pub fn docker_df() -> Vec<String> {
        v(&["system", "df", "--format", "{{json .}}"])
    }

    /// Images sans nom, conteneurs arrêtés, réseaux inutilisés : jamais les volumes.
    pub fn docker_prune() -> Vec<String> {
        v(&["system", "prune", "--force"])
    }

    pub fn builder_prune() -> Vec<String> {
        v(&["builder", "prune", "--force"])
    }
}

/// Texte d'une sortie de `wsl.exe` : UTF-16 pour ses propres messages, UTF-8 pour Linux.
pub fn texte_wsl(octets: &[u8]) -> String {
    let utf16 = octets.starts_with(&[0xFF, 0xFE]) || (octets.len() >= 2 && octets[1] == 0 && octets[0] != 0);
    if utf16 && octets.len().is_multiple_of(2) {
        let unites: Vec<u16> = octets.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        String::from_utf16_lossy(&unites).trim_start_matches('\u{feff}').replace('\0', "")
    } else {
        String::from_utf8_lossy(octets).into_owned()
    }
}

/// Version de WSL : le premier numéro `a.b.c` de `wsl --version` (quelle que soit la langue).
pub fn version_wsl(texte: &str) -> Option<(u32, u32, u32)> {
    texte.split(|c: char| c.is_whitespace() || c == ':').find_map(|mot| {
        let mut n = mot.split('.').map(|p| p.parse::<u32>().ok());
        let (a, b, c) = (n.next()??, n.next()??, n.next()??);
        Some((a, b, c))
    })
}

/// Octets utilisés lus dans `df -B1 --output=used /`.
pub fn octets_df(texte: &str) -> Option<u64> {
    texte.lines().rev().find_map(|l| l.trim().parse().ok())
}

/// Une taille écrite par Docker (`1.23GB`, `800MB (66%)`, `0B`), en unités décimales.
pub fn taille_docker(texte: &str) -> Option<u64> {
    let mot = texte.split_whitespace().next()?;
    let fin = mot.find(|c: char| c.is_ascii_alphabetic())?;
    let (nombre, unite) = mot.split_at(fin);
    let nombre: f64 = nombre.parse().ok()?;
    let facteur = match unite.to_ascii_lowercase().as_str() {
        "b" => 1.0,
        "kb" => 1e3,
        "mb" => 1e6,
        "gb" => 1e9,
        "tb" => 1e12,
        "pb" => 1e15,
        _ => return None,
    };
    Some((nombre * facteur).round() as u64)
}

/// Une ligne de `docker system df`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LigneDocker {
    /// `Images`, `Containers`, `Local Volumes`, `Build Cache`.
    pub genre: String,
    pub taille: u64,
    pub recuperable: u64,
}

pub fn lire_docker_df(texte: &str) -> Vec<LigneDocker> {
    texte
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l.trim()).ok())
        .filter_map(|v| {
            Some(LigneDocker {
                genre: v["Type"].as_str()?.to_string(),
                taille: v["Size"].as_str().and_then(taille_docker).unwrap_or(0),
                recuperable: v["Reclaimable"].as_str().and_then(taille_docker).unwrap_or(0),
            })
        })
        .collect()
}

/// Ce que `docker system prune` et `docker builder prune` disent avoir retiré.
pub fn recupere_docker(texte: &str) -> u64 {
    texte
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            l.strip_prefix("Total reclaimed space:").or_else(|| l.strip_prefix("Total:")).and_then(taille_docker)
        })
        .sum()
}

/// Programmes Linux en cours, sans ceux de WSL lui-même.
pub fn lire_programmes(texte: &str) -> Vec<String> {
    const DE_WSL: &[&str] = &["ps", "init", "plan9", "login", "sh", "bash", "zsh", "fish", "dbus-daemon", "agetty"];
    let mut noms: Vec<String> = Vec::new();
    for nom in texte.lines().map(str::trim).filter(|n| !n.is_empty()) {
        let interne = DE_WSL.contains(&nom)
            || nom.starts_with("systemd")
            || nom.starts_with('(')
            || nom.starts_with("Relay")
            || nom.starts_with("SessionLeader")
            || nom.starts_with("kworker");
        if !interne && !noms.iter().any(|n| n == nom) {
            noms.push(nom.to_string());
        }
    }
    noms.truncate(20);
    noms
}

// ---------------------------------------------------------------------------------------------
// Lancer les commandes
// ---------------------------------------------------------------------------------------------

/// Sortie d'une commande.
#[derive(Debug, Clone, Default)]
pub struct Sortie {
    pub reussi: bool,
    pub texte: String,
    pub erreur: String,
}

fn wsl_exe() -> PathBuf {
    let systeme = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    systeme.join("System32").join("wsl.exe")
}

fn docker_exe() -> PathBuf {
    let installe = std::env::var_os("ProgramFiles")
        .map(|p| PathBuf::from(p).join(r"Docker\Docker\resources\bin\docker.exe"))
        .filter(|p| p.is_file());
    installe.unwrap_or_else(|| PathBuf::from("docker.exe"))
}

/// Lance une commande sans fenêtre, et l'arrête au-delà du délai.
fn executer(programme: &Path, arguments: &[String], delai: Duration) -> io::Result<Sortie> {
    let mut enfant = Command::new(programme)
        .args(arguments)
        .env("WSL_UTF8", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    let lire = |flux: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut octets = Vec::new();
            if let Some(mut f) = flux {
                let _ = f.read_to_end(&mut octets);
            }
            octets
        })
    };
    let sortie = lire(enfant.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let erreur = lire(enfant.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let debut = Instant::now();
    let statut = loop {
        if let Some(statut) = enfant.try_wait()? {
            break statut;
        }
        if debut.elapsed() > delai {
            let _ = enfant.kill();
            let _ = enfant.wait();
            return Err(io::Error::new(io::ErrorKind::TimedOut, "la commande ne répond pas"));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    Ok(Sortie {
        reussi: statut.success(),
        texte: texte_wsl(&sortie.join().unwrap_or_default()),
        erreur: texte_wsl(&erreur.join().unwrap_or_default()),
    })
}

/// Ce que le service demande à WSL et Docker (un faux dans les tests).
pub trait Outils: Send + Sync {
    fn wsl_version(&self) -> Option<(u32, u32, u32)>;
    /// Les distributions qui tournent (n'en démarre aucune).
    fn en_cours(&self) -> Vec<String>;
    /// Espace utilisé dans une distribution **qui tourne déjà**.
    fn utilise(&self, distribution: &str) -> Option<u64>;
    fn programmes_linux(&self, distribution: &str) -> Vec<String>;
    fn docker_desktop_tourne(&self) -> bool;
    /// `docker system df`, si Docker répond.
    fn docker_df(&self) -> Option<Vec<LigneDocker>>;
    fn arreter_wsl(&self) -> Result<(), String>;
    fn rendre_creux(&self, distribution: &str) -> Result<(), String>;
    fn fstrim(&self, distribution: &str) -> Result<(), String>;
    /// Compactage classique par l'aide élevée (invite UAC).
    fn compacter_par_aide(&self, id: &str) -> Result<(), String>;
    /// `docker system prune` puis `docker builder prune` : octets retirés.
    fn nettoyer_docker(&self) -> Result<u64, String>;
}

/// WSL et Docker pour de vrai ; `exe` est Clean lui-même (pour l'aide élevée).
pub struct OutilsReels {
    pub exe: PathBuf,
}

const COURT: Duration = Duration::from_secs(15);
const LONG: Duration = Duration::from_secs(30 * 60);

fn reussir(sortie: io::Result<Sortie>) -> Result<Sortie, String> {
    match sortie {
        Ok(s) if s.reussi => Ok(s),
        Ok(s) => {
            let texte = if s.erreur.trim().is_empty() { s.texte } else { s.erreur };
            Err(texte.lines().find(|l| !l.trim().is_empty()).unwrap_or("échec sans message").trim().to_string())
        }
        Err(e) => Err(e.to_string()),
    }
}

impl Outils for OutilsReels {
    fn wsl_version(&self) -> Option<(u32, u32, u32)> {
        let s = executer(&wsl_exe(), &commandes::wsl_version(), COURT).ok()?;
        version_wsl(&s.texte)
    }

    fn en_cours(&self) -> Vec<String> {
        let Ok(s) = executer(&wsl_exe(), &commandes::wsl_en_cours(), COURT) else { return Vec::new() };
        if !s.reussi {
            return Vec::new();
        }
        s.texte.lines().map(str::trim).filter(|l| nom_distribution_valide(l)).map(str::to_string).collect()
    }

    fn utilise(&self, distribution: &str) -> Option<u64> {
        if !self.en_cours().iter().any(|d| d == distribution) {
            return None;
        }
        let s = executer(&wsl_exe(), &commandes::df(distribution), COURT).ok().filter(|s| s.reussi)?;
        octets_df(&s.texte)
    }

    fn programmes_linux(&self, distribution: &str) -> Vec<String> {
        if !self.en_cours().iter().any(|d| d == distribution) {
            return Vec::new();
        }
        executer(&wsl_exe(), &commandes::programmes(distribution), COURT)
            .ok()
            .filter(|s| s.reussi)
            .map(|s| lire_programmes(&s.texte))
            .unwrap_or_default()
    }

    fn docker_desktop_tourne(&self) -> bool {
        win::processus().is_ok_and(|p| p.iter().any(|n| n == "docker desktop.exe"))
    }

    fn docker_df(&self) -> Option<Vec<LigneDocker>> {
        if !self.docker_desktop_tourne() {
            return None;
        }
        let s = executer(&docker_exe(), &commandes::docker_df(), Duration::from_secs(60)).ok().filter(|s| s.reussi)?;
        Some(lire_docker_df(&s.texte))
    }

    fn arreter_wsl(&self) -> Result<(), String> {
        reussir(executer(&wsl_exe(), &commandes::arreter(), Duration::from_secs(120))).map(|_| ())
    }

    fn rendre_creux(&self, distribution: &str) -> Result<(), String> {
        reussir(executer(&wsl_exe(), &commandes::creux(distribution), Duration::from_secs(120))).map(|_| ())
    }

    fn fstrim(&self, distribution: &str) -> Result<(), String> {
        reussir(executer(&wsl_exe(), &commandes::fstrim(distribution), LONG)).map(|_| ())
    }

    fn compacter_par_aide(&self, id: &str) -> Result<(), String> {
        match compacter_par_aide(&self.exe, id, true) {
            Ok(_) => Ok(()),
            Err(ErreurRapide::Refusee) => Err("Autorisation refusée : rien n’a été compacté.".into()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn nettoyer_docker(&self) -> Result<u64, String> {
        let systeme = reussir(executer(&docker_exe(), &commandes::docker_prune(), LONG))?;
        let construction = reussir(executer(&docker_exe(), &commandes::builder_prune(), LONG))?;
        Ok(recupere_docker(&systeme.texte) + recupere_docker(&construction.texte))
    }
}

// ---------------------------------------------------------------------------------------------
// L'aide élevée : compacter un disque
// ---------------------------------------------------------------------------------------------

/// Analyse les arguments de l'aide (sans le nom de l'exécutable) : exactement
/// `--compacter <wsl:{GUID}|docker> --canal clean-mft-<32 hex>`. Jamais de chemin.
pub fn analyser_arguments(arguments: &[String]) -> Result<String, String> {
    let [ordre, id, canal_arg, canal] = arguments else {
        return Err("arguments attendus : --compacter <identifiant> --canal <nom>".into());
    };
    if ordre != ARG_COMPACTER || canal_arg != eleve::ARG_CANAL || !eleve::canal_valide(canal) {
        return Err("arguments attendus : --compacter <identifiant> --canal <nom>".into());
    }
    if !id_valide(id) {
        return Err(format!("identifiant « {id} » refusé : wsl:{{GUID}} ou docker seulement"));
    }
    Ok(id.clone())
}

/// Compacte un VHDX après avoir vérifié que personne ne le tient : rend la taille occupée avant
/// et après. Ne retire aucune donnée : seul l'espace libre du disque est rendu à Windows.
pub fn compacter_fichier(fichier: &Path) -> Result<(u64, u64), String> {
    if !fichier_reel(fichier) {
        return Err("ce n’est pas un fichier .vhdx".into());
    }
    let nom = fichier.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Err(e) = win::vhd::essayer_seul(fichier) {
        if matches!(e.raw_os_error(), Some(32 | 33)) {
            let qui = win::vhd::qui_utilise(fichier);
            return Err(if qui.is_empty() {
                format!("{nom} est utilisé par un autre programme : rien n’a été compacté.")
            } else {
                format!(
                    "{nom} est utilisé par {} : quittez-le, puis recommencez. Rien n’a été compacté.",
                    qui.join(", ")
                )
            });
        }
        return Err(format!("{nom} : {e}"));
    }
    let avant = taille(fichier).ok_or("taille illisible")?;
    win::vhd::compacter(fichier).map_err(|e| format!("Le compactage a échoué ({e}). Le disque n’a pas changé."))?;
    let apres = taille(fichier).ok_or("taille illisible")?;
    Ok((avant, apres))
}

/// Point d'entrée de l'aide (`clean-app.exe --compacter … --canal …`) : rend le code de sortie.
/// Une fois commencé, le compactage va jusqu'au bout, même si le principal s'en va.
pub fn servir_compactage(arguments: &[String]) -> i32 {
    let Some(canal) = arguments.get(3).filter(|c| eleve::canal_valide(c)) else { return 2 };
    let Ok(tube) = eleve::ouvrir_tube_client(canal) else { return 3 };
    let tube = Arc::new(Mutex::new(tube));
    let fini = Arc::new(AtomicBool::new(false));
    let battement = {
        let (tube, fini) = (Arc::clone(&tube), Arc::clone(&fini));
        std::thread::spawn(move || {
            while !fini.load(Ordering::SeqCst) {
                let ecrit = {
                    let mut t = tube.lock().unwrap_or_else(|e| e.into_inner());
                    t.write_all(&[MSG_VIVANT]).and_then(|()| t.flush())
                };
                if ecrit.is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        })
    };
    let resultat =
        analyser_arguments(arguments).and_then(|id| resoudre_id(&id)).and_then(|d| compacter_fichier(&d.fichier));
    fini.store(true, Ordering::SeqCst);
    let _ = battement.join();
    let mut t = tube.lock().unwrap_or_else(|e| e.into_inner());
    let envoi = match &resultat {
        Ok((avant, apres)) => {
            let mut m = [0u8; 17];
            m[0] = MSG_COMPACTE;
            m[1..9].copy_from_slice(&avant.to_le_bytes());
            m[9..17].copy_from_slice(&apres.to_le_bytes());
            t.write_all(&m).and_then(|()| t.flush())
        }
        Err(e) => eleve::ecrire_erreur(&mut *t, e),
    };
    match (resultat, envoi) {
        (Ok(_), Ok(())) => 0,
        (Err(_), _) => 6,
        (_, Err(_)) => 5,
    }
}

struct LecteurTube(win::eleve::Tube);

impl Read for LecteurTube {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.0.lire(b, SANS_NOUVELLES_MS)
    }
}

/// Côté principal : lance l'aide (par l'invite UAC si `eleve`), attend sa réponse et rend la
/// taille occupée avant et après.
pub fn compacter_par_aide(exe: &Path, id: &str, eleve: bool) -> Result<(u64, u64), ErreurRapide> {
    if !id_valide(id) {
        return Err(ErreurRapide::Aide(format!("identifiant « {id} » refusé")));
    }
    let canal = eleve::nom_de_canal()?;
    let tube = win::eleve::Tube::creer(&canal)?;
    let processus = match win::eleve::lancer(exe, &format!("{ARG_COMPACTER} {id} {} {canal}", eleve::ARG_CANAL), eleve)
    {
        Ok(p) => p,
        Err(e) if e.raw_os_error() == Some(win::eleve::ERREUR_ANNULEE) => return Err(ErreurRapide::Refusee),
        Err(e) => return Err(e.into()),
    };
    tube.attendre_client(processus.pid, Some(&processus), 60_000)?;
    let mut lecteur = LecteurTube(tube);
    loop {
        let mut genre = [0u8; 1];
        match lecteur.read_exact(&mut genre) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
                return Err(ErreurRapide::Aide("l’aide s’est arrêtée sans répondre".into()));
            }
            Err(e) => return Err(e.into()),
        }
        match genre[0] {
            MSG_VIVANT => {}
            MSG_COMPACTE => {
                let mut m = [0u8; 16];
                lecteur.read_exact(&mut m)?;
                processus.attendre_fin(5_000);
                let mut a = [0u8; 8];
                let mut b = [0u8; 8];
                a.copy_from_slice(&m[..8]);
                b.copy_from_slice(&m[8..]);
                return Ok((u64::from_le_bytes(a), u64::from_le_bytes(b)));
            }
            _ => {
                return match eleve::lire_message_apres(genre[0], &mut lecteur)? {
                    eleve::Message::Erreur(texte) => Err(ErreurRapide::Aide(texte)),
                    _ => Err(ErreurRapide::Aide("réponse inattendue de l’aide".into())),
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiants() {
        assert!(id_valide("docker"));
        assert!(id_valide("wsl:{12345678-9abc-def0-1234-56789abcdef0}"));
        for refuse in [
            "",
            "Docker",
            "wsl:",
            "wsl:{12345678-9abc-def0-1234-56789abcdef}",
            "wsl:12345678-9abc-def0-1234-56789abcdef0",
            r"C:\Users\x\ext4.vhdx",
            "wsl:{12345678-9abc-def0-1234-56789abcdefg}",
            "docker --volumes",
        ] {
            assert!(!id_valide(refuse), "{refuse}");
        }
    }

    #[test]
    fn chemins_des_distributions() {
        assert_eq!(chemin_vhdx(r"\\?\D:\WSL\Ubuntu", "ext4.vhdx"), Some(PathBuf::from(r"D:\WSL\Ubuntu\ext4.vhdx")));
        assert_eq!(chemin_vhdx(r"D:\WSL", r"..\..\Windows\x.vhdx"), None);
        assert_eq!(chemin_vhdx(r"D:\WSL", "ext4.vhd"), None);
        assert_eq!(chemin_vhdx(r"\\serveur\partage", "ext4.vhdx"), None);
        assert_eq!(chemin_vhdx("WSL", "ext4.vhdx"), None);
        assert!(nom_distribution_valide("Ubuntu-24.04"));
        assert!(!nom_distribution_valide("--shutdown"));
        assert!(!nom_distribution_valide("a b"));
    }

    #[test]
    fn sorties_lues() {
        let utf16: Vec<u8> = "Version WSL : 2.3.26.0\r\nVersion du noyau : 5.15.167.4-1\r\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(version_wsl(&texte_wsl(&utf16)), Some((2, 3, 26)));
        assert_eq!(version_wsl("WSL version: 1.2.5.0"), Some((1, 2, 5)));
        assert_eq!(version_wsl("Commande inconnue"), None);
        assert_eq!(octets_df("     Used\n12345678\n"), Some(12_345_678));
        assert_eq!(taille_docker("1.234GB"), Some(1_234_000_000));
        assert_eq!(taille_docker("800MB (66%)"), Some(800_000_000));
        assert_eq!(taille_docker("0B"), Some(0));
        assert_eq!(taille_docker("12.5kB"), Some(12_500));
        let df = r#"{"Active":"2","Reclaimable":"1.2GB (60%)","Size":"2GB","TotalCount":"5","Type":"Images"}
{"Active":"0","Reclaimable":"10MB (100%)","Size":"10MB","TotalCount":"3","Type":"Containers"}
{"Active":"1","Reclaimable":"0B (0%)","Size":"3GB","TotalCount":"2","Type":"Local Volumes"}"#;
        let lignes = lire_docker_df(df);
        assert_eq!(lignes.len(), 3);
        assert_eq!(
            lignes[0],
            LigneDocker { genre: "Images".into(), taille: 2_000_000_000, recuperable: 1_200_000_000 }
        );
        assert_eq!(recupere_docker("Deleted Images:\n…\nTotal reclaimed space: 1.5GB\n"), 1_500_000_000);
        assert_eq!(recupere_docker("ID\tRECLAIMABLE\nTotal:\t200MB\n"), 200_000_000);
        assert_eq!(lire_programmes("init\nplan9\nbash\npython3\nnode\npython3\nps\n"), vec!["python3", "node"]);
    }

    #[test]
    fn arguments_de_l_aide() {
        let a = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        let canal = "clean-mft-0123456789abcdef0123456789abcdef";
        assert_eq!(analyser_arguments(&a(&["--compacter", "docker", "--canal", canal])), Ok("docker".into()));
        assert!(analyser_arguments(&a(&["--compacter", r"C:\x.vhdx", "--canal", canal])).is_err());
        assert!(analyser_arguments(&a(&["--compacter", "docker", "--canal", "clean-mft-x"])).is_err());
        assert!(analyser_arguments(&a(&["--mft", "docker", "--canal", canal])).is_err());
        assert!(analyser_arguments(&a(&["--compacter", "docker", "--canal", canal, "--force"])).is_err());
    }
}
