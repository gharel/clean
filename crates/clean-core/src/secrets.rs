//! Secrets laissés en clair (spec 034, ADR 0015) : clés privées sans phrase de passe, jetons
//! d'API, mots de passe dans des fichiers de configuration.
//!
//! La recherche lit une **liste fermée** d'emplacements (`catalogue/securite/emplacements.toml`)
//! et, dans les dossiers de projets, quelques noms de fichiers seulement. Elle reconnaît les secrets
//! par des motifs simples écrits en données (`catalogue/securite/secrets.toml`), sans dépendance.
//!
//! **Aucune valeur ne sort de ce module** : [`analyser`] rend le genre du secret, sa première ligne
//! et le nombre de fois où il revient ; jamais un extrait. Rien n'est écrit, rien n'est gardé : le
//! texte lu est oublié aussitôt analysé. Un fichier « disponible en ligne seulement » n'est jamais
//! ouvert (cela le téléchargerait), ni un fichier de plus de 20 Mo, ni un fichier binaire.

use std::collections::HashSet;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::catalogue::{Environnement, developper};
use crate::git::{Git, SuiviFichier, depot_de};
use crate::{doublons, montrees, win};

const MOTIFS: &str = include_str!("../../../catalogue/securite/secrets.toml");
const EMPLACEMENTS: &str = include_str!("../../../catalogue/securite/emplacements.toml");

/// Un fichier plus gros n'est pas lu.
pub const TAILLE_MAX: u64 = 20 << 20;
/// Un NUL dans ces premiers octets : fichier binaire, pas lu.
const DEBUT_BINAIRE: usize = 8000;

// Attributs de fichier de Windows : point d'analyse, et fichiers en ligne seulement.
const ATTRIBUT_POINT_ANALYSE: u32 = 0x400;
const ATTRIBUTS_EN_LIGNE: u32 = 0x1000 | 0x4_0000 | 0x40_0000;

// ---------------------------------------------------------------------------------------------
// Règles en données
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
enum Alphabet {
    #[serde(rename = "alnum")]
    Alnum,
    #[serde(rename = "alnum_")]
    AlnumSouligne,
    #[serde(rename = "base64url")]
    Base64Url,
    #[serde(rename = "majuscules")]
    Majuscules,
    #[serde(rename = "slack")]
    Slack,
}

impl Alphabet {
    fn contient(self, c: char) -> bool {
        match self {
            Alphabet::Alnum => c.is_ascii_alphanumeric(),
            Alphabet::AlnumSouligne => c.is_ascii_alphanumeric() || c == '_',
            Alphabet::Base64Url => c.is_ascii_alphanumeric() || c == '_' || c == '-',
            Alphabet::Majuscules => c.is_ascii_uppercase() || c.is_ascii_digit(),
            Alphabet::Slack => c.is_ascii_alphanumeric() || c == '-',
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct Jeton {
    id: String,
    nom: String,
    prefixes: Vec<String>,
    alphabet: Alphabet,
    min: usize,
    max: usize,
    fournisseur: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Valeur {
    nom: String,
    noms: Vec<String>,
    exemples: Vec<String>,
    min: usize,
}

#[derive(Debug, Deserialize)]
struct FichierMotifs {
    jeton: Vec<Jeton>,
    valeur: Valeur,
}

/// La sorte d'emplacement d'un fichier lu.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Sorte {
    /// Fichier d'identifiants d'un outil (attendu s'il est réservé à votre compte).
    Identifiants,
    /// Dossier des clés SSH.
    Cles,
    /// Historique des commandes.
    Historique,
    /// Conversation d'un outil d'IA.
    Conversation,
    /// Fichier d'un dossier de projets.
    Projet,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum GenreEmplacement {
    Fichier,
    Dossier,
}

#[derive(Debug, Clone, Deserialize)]
struct Emplacement {
    chemin: String,
    genre: GenreEmplacement,
    #[serde(default)]
    profondeur: usize,
    #[serde(default)]
    extensions: Vec<String>,
    sorte: Sorte,
    #[serde(default)]
    regle: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Projets {
    profondeur: usize,
    noms: Vec<String>,
    prefixes: Vec<String>,
    extensions: Vec<String>,
    exclus: Vec<String>,
    dossiers_ignores: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct FichierEmplacements {
    emplacement: Vec<Emplacement>,
    projets: Projets,
}

/// Les motifs et les emplacements, lus dans le catalogue.
#[derive(Debug, Clone)]
pub struct Regles {
    jetons: Vec<Jeton>,
    valeur: Valeur,
    emplacements: Vec<Emplacement>,
    projets: Projets,
}

impl Regles {
    pub fn charger() -> Result<Regles, String> {
        let m: FichierMotifs = toml::from_str(MOTIFS).map_err(|e| format!("secrets.toml : {e}"))?;
        let e: FichierEmplacements = toml::from_str(EMPLACEMENTS).map_err(|e| format!("emplacements.toml : {e}"))?;
        for j in &m.jeton {
            if j.prefixes.is_empty() || j.min == 0 || j.min > j.max {
                return Err(format!("secrets.toml : motif {} invalide", j.id));
            }
        }
        let mut valeur = m.valeur;
        valeur.noms.iter_mut().for_each(|n| *n = n.to_lowercase());
        valeur.exemples.iter_mut().for_each(|n| *n = n.to_lowercase());
        Ok(Regles { jetons: m.jeton, valeur, emplacements: e.emplacement, projets: e.projets })
    }

    /// Le nom affiché d'un motif.
    pub fn nom(&self, id: &str) -> String {
        match id {
            ID_CLE => "Clé privée sans phrase de passe".into(),
            ID_VALEUR => self.valeur.nom.clone(),
            _ => self.jetons.iter().find(|j| j.id == id).map_or_else(|| id.to_string(), |j| j.nom.clone()),
        }
    }

    fn fournisseur(&self, id: &str) -> Option<String> {
        self.jetons.iter().find(|j| j.id == id).map(|j| j.fournisseur.clone())
    }
}

// ---------------------------------------------------------------------------------------------
// Reconnaître (jamais rendre la valeur)
// ---------------------------------------------------------------------------------------------

pub const ID_CLE: &str = "cle-privee";
pub const ID_VALEUR: &str = "valeur";

/// Un secret trouvé dans un texte : son motif, sa première ligne (à partir de 1), et le nombre de
/// fois où ce motif revient. **Jamais la valeur.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    pub id: String,
    pub ligne: usize,
    pub occurrences: usize,
}

fn mot(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// Vrai si la ligne contient un jeton de ce motif.
fn jetons_dans(ligne: &str, j: &Jeton) -> usize {
    let mut n = 0;
    for prefixe in &j.prefixes {
        for (debut, _) in ligne.match_indices(prefixe.as_str()) {
            if ligne[..debut].chars().next_back().is_some_and(mot) {
                continue;
            }
            let longueur = ligne[debut + prefixe.len()..].chars().take_while(|&c| j.alphabet.contient(c)).count();
            if (j.min..=j.max).contains(&longueur) {
                n += 1;
            }
        }
    }
    n
}

fn sans_guillemets(t: &str) -> &str {
    let t = t.trim().trim_end_matches([',', ';']).trim();
    for q in ['"', '\''] {
        if t.len() >= 2 && t.starts_with(q) && t.ends_with(q) {
            return &t[1..t.len() - 1];
        }
    }
    t
}

/// Vrai si la ligne donne une valeur à un nom connu (`DB_PASSWORD=…`, `"password": "…"`,
/// `password …` d'un `.netrc`), et que cette valeur n'est ni vide, ni courte, ni un exemple.
fn valeur_dans(ligne: &str, v: &Valeur) -> bool {
    let ligne = ligne.trim();
    if ligne.starts_with('#') || (ligne.starts_with("//") && !ligne.contains(":_")) {
        return false;
    }
    let ligne = ligne.strip_prefix("export ").unwrap_or(ligne);
    let (nom, valeur) = match ligne.find('=').or_else(|| ligne.find(':')) {
        Some(i) => (&ligne[..i], &ligne[i + 1..]),
        None => {
            // .netrc : « machine x login y password z », mots séparés.
            let mots: Vec<&str> = ligne.split_whitespace().collect();
            match mots.windows(2).find(|m| matches!(m[0].to_lowercase().as_str(), "password" | "passwd")) {
                Some(m) => (m[0], m[1]),
                None => return false,
            }
        }
    };
    let nom = sans_guillemets(nom).to_lowercase();
    if nom.is_empty() || nom.contains(char::is_whitespace) || !v.noms.iter().any(|n| nom.ends_with(n.as_str())) {
        return false;
    }
    let valeur = sans_guillemets(valeur);
    let bas = valeur.to_lowercase();
    if valeur.chars().count() < v.min || valeur.contains(char::is_whitespace) {
        return false;
    }
    let variable = ["${", "{{", "$env:", "%", "process.env", "os.environ", "<"].iter().any(|m| bas.contains(m));
    !variable && !v.exemples.iter().any(|e| bas.starts_with(e.as_str()))
}

/// Décode du base64 (alphabet standard, sans espaces), ou `None`.
fn base64(texte: &str) -> Option<Vec<u8>> {
    let mut sortie = Vec::with_capacity(texte.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in texte.bytes().filter(|&c| c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            sortie.push((acc >> bits) as u8);
        }
    }
    Some(sortie)
}

/// Une clé OpenSSH (`openssh-key-v1`) : vrai si elle est chiffrée (`ciphername` autre que `none`).
/// `None` si le contenu n'est pas lisible.
fn openssh_protegee(corps: &str) -> Option<bool> {
    let octets = base64(corps)?;
    let reste = octets.strip_prefix(b"openssh-key-v1\0")?;
    let longueur = u32::from_be_bytes(reste.get(..4)?.try_into().ok()?) as usize;
    let nom = reste.get(4..4 + longueur)?;
    Some(nom != b"none")
}

/// Les clés privées sans phrase de passe d'un texte : la ligne de chaque en-tête.
fn cles_sans_phrase(lignes: &[&str]) -> Vec<usize> {
    let mut trouvees = Vec::new();
    let mut i = 0;
    while i < lignes.len() {
        let l = lignes[i].trim();
        if l.starts_with("PuTTY-User-Key-File-") {
            let chiffree =
                lignes[i + 1..].iter().take(3).any(|x| x.trim().starts_with("Encryption:") && !x.contains("none"));
            if !chiffree {
                trouvees.push(i + 1);
            }
        } else if l.starts_with("-----BEGIN ") && l.ends_with("PRIVATE KEY-----") {
            let genre = &l["-----BEGIN ".len()..l.len() - "PRIVATE KEY-----".len()];
            let fin = lignes[i + 1..]
                .iter()
                .position(|x| x.trim().starts_with("-----END "))
                .map_or(lignes.len(), |p| i + 1 + p);
            let corps = &lignes[i + 1..fin];
            let protegee = match genre.trim() {
                "ENCRYPTED" => Some(true),
                "OPENSSH" => openssh_protegee(&corps.iter().map(|x| x.trim()).collect::<String>()),
                "" => Some(false),
                _ => Some(corps.iter().any(|x| x.contains("Proc-Type:") && x.contains("ENCRYPTED"))),
            };
            if protegee == Some(false) {
                trouvees.push(i + 1);
            }
            i = fin;
        }
        i += 1;
    }
    trouvees
}

/// Ce que contient un texte. `valeurs` : chercher aussi `nom = valeur` (fichiers de configuration).
/// Ne rend jamais la valeur : seulement le motif, la première ligne et le compte.
pub fn analyser(texte: &str, regles: &Regles, valeurs: bool) -> Vec<Detection> {
    let lignes: Vec<&str> = texte.lines().collect();
    let mut trouvees: Vec<Detection> = Vec::new();
    let mut noter = |id: &str, ligne: usize, n: usize| match trouvees.iter_mut().find(|d| d.id == id) {
        Some(d) => d.occurrences += n,
        None => trouvees.push(Detection { id: id.to_string(), ligne, occurrences: n }),
    };
    for ligne in cles_sans_phrase(&lignes) {
        noter(ID_CLE, ligne, 1);
    }
    for (i, ligne) in lignes.iter().enumerate() {
        let mut jeton = false;
        for j in &regles.jetons {
            let n = jetons_dans(ligne, j);
            if n > 0 {
                noter(&j.id, i + 1, n);
                jeton = true;
            }
        }
        if valeurs && !jeton && valeur_dans(ligne, &regles.valeur) {
            noter(ID_VALEUR, i + 1, 1);
        }
    }
    trouvees
}

// ---------------------------------------------------------------------------------------------
// Où chercher
// ---------------------------------------------------------------------------------------------

/// Un fichier à lire, et d'où il vient.
#[derive(Debug, Clone)]
pub struct Candidat {
    pub chemin: PathBuf,
    pub sorte: Sorte,
    pub regle: Option<String>,
}

fn attributs(chemin: &Path) -> Option<(u32, u64)> {
    fs::symlink_metadata(chemin).ok().map(|m| (m.file_attributes(), m.len()))
}

/// Les fichiers d'un dossier, sur `profondeur` niveaux, sans traverser de point d'analyse.
fn parcourir(
    racine: &Path,
    profondeur: usize,
    garder: &dyn Fn(&Path, &str) -> bool,
    ignorer: &dyn Fn(&str) -> bool,
    sortie: &mut Vec<PathBuf>,
    annule: &AtomicBool,
) {
    let mut pile = vec![(racine.to_path_buf(), 0usize)];
    while let Some((dossier, niveau)) = pile.pop() {
        if annule.load(Ordering::Relaxed) {
            return;
        }
        let Ok(entrees) = fs::read_dir(&dossier) else { continue };
        for e in entrees.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.file_attributes() & ATTRIBUT_POINT_ANALYSE != 0 || m.file_type().is_symlink() {
                continue;
            }
            let nom = e.file_name().to_string_lossy().into_owned();
            if m.is_dir() {
                if niveau + 1 < profondeur && !ignorer(&nom) {
                    pile.push((e.path(), niveau + 1));
                }
            } else if garder(&e.path(), &nom) {
                sortie.push(e.path());
            }
        }
    }
}

fn extension(nom: &str) -> String {
    Path::new(nom).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn candidats(regles: &Regles, projets: &[PathBuf], env: Environnement<'_>, annule: &AtomicBool) -> Vec<Candidat> {
    let mut sortie = Vec::new();
    for e in &regles.emplacements {
        let Some(chemin) = developper(&e.chemin, env) else { continue };
        let mut fichiers = Vec::new();
        match e.genre {
            GenreEmplacement::Fichier => {
                if attributs(&chemin).is_some_and(|(a, _)| a & 0x10 == 0) {
                    fichiers.push(chemin);
                }
            }
            GenreEmplacement::Dossier => {
                let garder = |_: &Path, nom: &str| {
                    let bas = nom.to_lowercase();
                    if e.sorte == Sorte::Cles
                        && (bas.ends_with(".pub") || bas.starts_with("known_hosts") || bas == "config")
                    {
                        return false;
                    }
                    e.extensions.is_empty() || e.extensions.contains(&extension(nom))
                };
                parcourir(&chemin, e.profondeur.max(1), &garder, &|_| false, &mut fichiers, annule);
            }
        }
        sortie.extend(fichiers.into_iter().map(|chemin| Candidat { chemin, sorte: e.sorte, regle: e.regle.clone() }));
    }
    let p = &regles.projets;
    let garder = |_: &Path, nom: &str| {
        let bas = nom.to_lowercase();
        if p.exclus.contains(&bas) {
            return false;
        }
        p.noms.contains(&bas)
            || p.prefixes.iter().any(|x| bas.starts_with(x.as_str()))
            || p.extensions.contains(&extension(&bas))
    };
    let ignorer = |nom: &str| nom.starts_with('.') || p.dossiers_ignores.iter().any(|x| x.eq_ignore_ascii_case(nom));
    for racine in projets {
        let mut fichiers = Vec::new();
        parcourir(racine, p.profondeur, &garder, &ignorer, &mut fichiers, annule);
        sortie.extend(fichiers.into_iter().map(|chemin| Candidat { chemin, sorte: Sorte::Projet, regle: None }));
    }
    let mut vus = HashSet::new();
    sortie.retain(|c| vus.insert(c.chemin.to_string_lossy().to_lowercase()));
    sortie
}

// ---------------------------------------------------------------------------------------------
// Juger
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Gravite {
    AProteger,
    ASurveiller,
    Attendu,
}

/// Une trouvaille : le genre de secret, où il est, et pourquoi c'est grave. Jamais la valeur.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Trouvaille {
    /// Le motif (`github`, `cle-privee`, `valeur`…).
    pub id: String,
    /// « Jeton GitHub », « Clé privée sans phrase de passe »…
    pub nom: String,
    pub fichier: PathBuf,
    pub ligne: usize,
    pub occurrences: usize,
    pub gravite: Gravite,
    pub sorte: Sorte,
    pub raisons: Vec<String>,
    /// Le dépôt git du fichier, s'il est suivi par git.
    pub depot: Option<PathBuf>,
    /// La règle du Nettoyage qui retire ce fichier (conversations des IA, spec 035).
    pub regle: Option<String>,
    /// Les commandes à lancer vous-même, dans PowerShell. Clean ne les lance jamais.
    pub commandes: Vec<String>,
    /// Une phrase de plus : changer le secret chez son fournisseur.
    pub conseil: Option<String>,
}

/// Ce qu'il faut savoir d'un fichier pour juger une trouvaille.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Faits {
    pub suivi: Option<SuiviFichier>,
    pub depot: Option<PathBuf>,
    pub synchronise: bool,
    pub lisible_par_d_autres: bool,
}

/// Vrai si le chemin est dans un dossier synchronisé (OneDrive, Google Drive, Dropbox…).
pub fn synchronise(chemin: &Path, env: Environnement<'_>) -> bool {
    if doublons::protection_par_chemin(chemin) == Some(doublons::RAISON_SYNC) {
        return true;
    }
    ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"]
        .iter()
        .filter_map(|v| env(v))
        .any(|racine| crate::chemins::est_dans(chemin, Path::new(&racine)))
}

fn texte(chemin: &Path) -> String {
    let t = chemin.display().to_string();
    t.strip_prefix(r"\\?\").map_or(t.clone(), str::to_string)
}

/// Juge une détection d'après les faits du fichier : gravité, raisons, commandes.
pub fn juger(regles: &Regles, d: &Detection, c: &Candidat, f: &Faits) -> Trouvaille {
    let cle = d.id == ID_CLE;
    let suivi = f.suivi == Some(SuiviFichier::Suivi);
    let mut raisons = Vec::new();
    let mut commandes = Vec::new();
    let chemin = texte(&c.chemin);
    if cle {
        raisons.push("Clé privée sans phrase de passe : qui copie le fichier peut s’en servir.".to_string());
        if !chemin.to_lowercase().ends_with(".ppk") {
            commandes.extend(montrees::proteger_cle(&chemin).unwrap_or_default());
        }
    }
    if suivi {
        raisons.push("Fichier suivi par git : le secret part avec chaque envoi du dépôt.".into());
        if let Some(depot) = &f.depot {
            let relatif = c.chemin.strip_prefix(depot).map(|r| r.display().to_string()).unwrap_or_default();
            commandes.extend(montrees::ne_plus_suivre(&texte(depot), &relatif).unwrap_or_default());
        }
    }
    if f.synchronise {
        raisons.push("Dossier synchronisé : le secret est aussi dans le nuage.".into());
    }
    if f.lisible_par_d_autres {
        raisons.push("Lisible par les autres comptes de ce PC.".into());
        commandes.extend(montrees::reserver_au_compte(&chemin).unwrap_or_default());
    }
    let gravite = if !raisons.is_empty() {
        Gravite::AProteger
    } else if c.sorte == Sorte::Identifiants {
        raisons.push("Fichier d’identifiants de l’outil, réservé à votre compte.".into());
        Gravite::Attendu
    } else {
        raisons.push(match (c.sorte, f.suivi) {
            (Sorte::Historique, _) => "Historique des commandes de PowerShell : le secret y reste en clair.".into(),
            (Sorte::Conversation, _) => {
                "Conversation d’un outil d’IA : le secret y reste en clair. Le Nettoyage peut la retirer.".into()
            }
            (_, Some(SuiviFichier::Ignore)) => "Fichier ignoré par git, gardé sur ce PC seulement.".into(),
            (_, Some(SuiviFichier::NonSuivi)) => "Pas ignoré par git : « git add . » l’ajouterait au dépôt.".into(),
            _ => "Fichier gardé sur ce PC seulement.".to_string(),
        });
        Gravite::ASurveiller
    };
    let fournisseur = regles.fournisseur(&d.id);
    let conseil = suivi.then(|| {
        format!(
            "Changez-le chez {} : le retirer du dépôt ne suffit pas, il reste dans l’historique.",
            fournisseur.as_deref().map_or("son fournisseur".to_string(), |f| format!("son fournisseur ({f})"))
        )
    });
    Trouvaille {
        id: d.id.clone(),
        nom: regles.nom(&d.id),
        fichier: c.chemin.clone(),
        ligne: d.ligne,
        occurrences: d.occurrences,
        gravite,
        sorte: c.sorte,
        raisons,
        depot: if suivi { f.depot.clone() } else { None },
        regle: c.regle.clone(),
        commandes,
        conseil,
    }
}

// ---------------------------------------------------------------------------------------------
// Chercher
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Recherche {
    /// Du plus grave au moins grave, puis par fichier.
    pub trouvailles: Vec<Trouvaille>,
    pub fichiers_lus: usize,
    /// Plus de 20 Mo : pas lus.
    pub trop_gros: usize,
    pub binaires: usize,
    /// Disponibles en ligne seulement : jamais ouverts.
    pub en_ligne: usize,
    /// Refusés par Windows (ouverts par un programme, droits) : pas lus.
    pub illisibles: usize,
    pub interrompue: bool,
}

/// Cherche les secrets dans les emplacements du catalogue et les dossiers de projets.
/// `progres` reçoit le nombre de fichiers lus et le total.
pub fn chercher(
    regles: &Regles,
    projets: &[PathBuf],
    env: Environnement<'_>,
    git: Option<&Git>,
    annule: &AtomicBool,
    progres: &mut dyn FnMut(usize, usize),
) -> Recherche {
    let liste = candidats(regles, projets, env, annule);
    let mut r = Recherche::default();
    for (n, c) in liste.iter().enumerate() {
        if annule.load(Ordering::Relaxed) {
            r.interrompue = true;
            break;
        }
        progres(n, liste.len());
        let Some((attr, taille)) = attributs(&c.chemin) else { continue };
        if attr & (ATTRIBUTS_EN_LIGNE | ATTRIBUT_POINT_ANALYSE) != 0 {
            r.en_ligne += 1;
            continue;
        }
        if taille > TAILLE_MAX {
            r.trop_gros += 1;
            continue;
        }
        let Ok(octets) = fs::read(&c.chemin) else {
            r.illisibles += 1;
            continue;
        };
        if octets[..octets.len().min(DEBUT_BINAIRE)].contains(&0) {
            r.binaires += 1;
            continue;
        }
        r.fichiers_lus += 1;
        let detections = {
            let texte = String::from_utf8_lossy(&octets);
            analyser(&texte, regles, c.sorte != Sorte::Conversation)
        };
        drop(octets);
        if detections.is_empty() {
            continue;
        }
        let depot = depot_de(&c.chemin);
        let suivi = match (&depot, git) {
            (Some(d), Some(g)) => c
                .chemin
                .strip_prefix(d)
                .ok()
                .and_then(|relatif| g.suivi(Path::new(&texte(d)), &relatif.display().to_string()).ok()),
            _ => None,
        };
        let faits = Faits {
            suivi,
            depot,
            synchronise: synchronise(&c.chemin, env),
            lisible_par_d_autres: win::acl::lisible_par_d_autres(&c.chemin).unwrap_or(false),
        };
        r.trouvailles.extend(detections.iter().map(|d| juger(regles, d, c, &faits)));
    }
    // Arrêtée pendant le parcours des dossiers, la liste est incomplète, voire vide.
    r.interrompue |= annule.load(Ordering::Relaxed);
    progres(liste.len(), liste.len());
    r.trouvailles
        .sort_by(|a, b| a.gravite.cmp(&b.gravite).then_with(|| a.fichier.cmp(&b.fichier)).then(a.ligne.cmp(&b.ligne)));
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regles() -> Regles {
        Regles::charger().unwrap()
    }

    /// Un jeton factice : le préfixe puis `n` fois un caractère (jamais un vrai format copié).
    fn faux(prefixe: &str, c: char, n: usize) -> String {
        format!("{prefixe}{}", c.to_string().repeat(n))
    }

    fn ids(texte: &str, valeurs: bool) -> Vec<String> {
        analyser(texte, &regles(), valeurs).into_iter().map(|d| d.id).collect()
    }

    #[test]
    fn catalogue_valide() {
        let r = regles();
        assert!(r.jetons.len() >= 10);
        assert!(r.emplacements.iter().any(|e| e.sorte == Sorte::Conversation && e.regle.is_some()));
    }

    #[test]
    fn chaque_jeton_a_un_cas_positif_et_negatif() {
        let r = regles();
        for j in &r.jetons {
            let c = if j.alphabet == Alphabet::Majuscules { 'X' } else { 'x' };
            for p in &j.prefixes {
                let bon = faux(p, c, j.min);
                assert_eq!(ids(&format!("cle = \"{bon}\""), false), std::slice::from_ref(&j.id), "{}", j.id);
                // Trop court, trop long, collé à un mot : rien.
                assert!(ids(&faux(p, c, j.min - 1), false).is_empty(), "{} court", j.id);
                assert!(ids(&faux(p, c, j.max + 1), false).is_empty(), "{} long", j.id);
                assert!(ids(&format!("a{bon}"), false).is_empty(), "{} collé", j.id);
            }
        }
    }

    #[test]
    fn valeurs_de_configuration() {
        let oui = [
            "DB_PASSWORD=zzzzzzzzzzzz",
            "export OPENAI_API_KEY='zzzzzzzzzzzzzz'",
            "  \"password\": \"zzzzzzzzzzzz\",",
            "//registry.npmjs.org/:_authToken=zzzzzzzzzzzz",
            "machine example.com login moi password zzzzzzzzzz",
            "aws_secret_access_key = zzzzzzzzzzzzzzzz",
        ];
        for l in oui {
            assert_eq!(ids(l, true), [ID_VALEUR], "{l}");
            assert!(ids(l, false).is_empty(), "sans `valeurs` : {l}");
        }
        let non = [
            "DB_PASSWORD=",
            "DB_PASSWORD=court",
            "DB_PASSWORD=changeme123",
            "API_KEY=${API_KEY}",
            "API_KEY=<votre clé>",
            "# PASSWORD=zzzzzzzzzzzz",
            "PASSWORD_MIN_LENGTH=12345678",
            "token = process.env.TOKEN_GITHUB",
            "username=quelqu-un-de-long",
        ];
        for l in non {
            assert!(ids(l, true).is_empty(), "{l}");
        }
    }

    /// Une clé OpenSSH factice : l'en-tête binaire avec `ciphername`, en base64, sur des lignes.
    fn openssh(chiffre: &str) -> String {
        let mut octets = b"openssh-key-v1\0".to_vec();
        octets.extend((chiffre.len() as u32).to_be_bytes());
        octets.extend(chiffre.as_bytes());
        octets.extend([0u8; 40]);
        let b64 = crate::powershell::base64(&octets);
        let debut = ["-----BEGIN ", "OPENSSH ", "PRIVATE KEY-----"].concat();
        let fin = ["-----END ", "OPENSSH ", "PRIVATE KEY-----"].concat();
        format!("{debut}\n{b64}\n{fin}\n")
    }

    #[test]
    fn cles_privees() {
        assert_eq!(ids(&openssh("none"), false), [ID_CLE]);
        assert!(ids(&openssh("aes256-ctr"), false).is_empty());
        let pem = |genre: &str, corps: &str| {
            format!("-----BEGIN {genre}PRIVATE KEY-----\n{corps}\n-----END {genre}PRIVATE KEY-----\n")
        };
        assert_eq!(ids(&pem("RSA ", "QUJD"), false), [ID_CLE]);
        assert!(ids(&pem("RSA ", "Proc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,00\n\nQUJD"), false).is_empty());
        assert_eq!(ids(&pem("", "QUJD"), false), [ID_CLE]);
        assert!(ids(&pem("ENCRYPTED ", "QUJD"), false).is_empty());
        assert_eq!(ids("PuTTY-User-Key-File-3: ssh-ed25519\nEncryption: none\n", false), [ID_CLE]);
        assert!(ids("PuTTY-User-Key-File-3: ssh-ed25519\nEncryption: aes256-cbc\n", false).is_empty());
        // Une clé publique n'est pas un secret.
        assert!(ids("ssh-ed25519 QUJD moi@pc", false).is_empty());
    }

    #[test]
    fn une_ligne_et_un_compte_par_motif() {
        let j = faux("ghp_", 'x', 36);
        let d = analyser(&format!("rien\n{j}\nencore {j} et {j}\n"), &regles(), false);
        assert_eq!(d, [Detection { id: "github".into(), ligne: 2, occurrences: 3 }]);
    }

    #[test]
    fn gravites() {
        let r = regles();
        let d = Detection { id: "github".into(), ligne: 3, occurrences: 1 };
        let c = |sorte| Candidat { chemin: PathBuf::from(r"C:\p\site\.env"), sorte, regle: None };
        let suivi =
            Faits { suivi: Some(SuiviFichier::Suivi), depot: Some(PathBuf::from(r"C:\p\site")), ..Faits::default() };
        let t = juger(&r, &d, &c(Sorte::Projet), &suivi);
        assert_eq!(t.gravite, Gravite::AProteger);
        assert!(t.conseil.as_deref().is_some_and(|x| x.contains("GitHub")));
        assert!(t.commandes.iter().any(|x| x.contains("rm --cached") && x.contains("'.env'")));
        assert!(t.commandes.iter().any(|x| x.contains(".gitignore") && x.contains("'/.env'")));
        let ignore = Faits { suivi: Some(SuiviFichier::Ignore), ..Faits::default() };
        assert_eq!(juger(&r, &d, &c(Sorte::Projet), &ignore).gravite, Gravite::ASurveiller);
        assert_eq!(juger(&r, &d, &c(Sorte::Identifiants), &Faits::default()).gravite, Gravite::Attendu);
        assert_eq!(juger(&r, &d, &c(Sorte::Historique), &Faits::default()).gravite, Gravite::ASurveiller);
        let partage = Faits { lisible_par_d_autres: true, ..Faits::default() };
        let t = juger(&r, &d, &c(Sorte::Identifiants), &partage);
        assert_eq!(t.gravite, Gravite::AProteger);
        assert!(t.commandes.iter().any(|x| x.starts_with("icacls ") && x.contains("${env:USERNAME}:F")));
        let sync = Faits { synchronise: true, ..Faits::default() };
        assert_eq!(juger(&r, &d, &c(Sorte::Conversation), &sync).gravite, Gravite::AProteger);
        let cle = Detection { id: ID_CLE.into(), ligne: 1, occurrences: 1 };
        let t = juger(&r, &cle, &c(Sorte::Cles), &Faits::default());
        assert_eq!(t.gravite, Gravite::AProteger);
        assert_eq!(t.commandes, [r"ssh-keygen -p -f 'C:\p\site\.env'"]);
    }

    /// La source ne fait que lire : ni écriture, ni réseau, ni processus lancé (hors git, par
    /// `git.rs` et ses lectures constantes).
    #[test]
    fn lecture_seule() {
        let source = include_str!("secrets.rs");
        let code = source.split("#[cfg(test)]").next().unwrap_or(source);
        for interdit in [
            "fs::write",
            "File::create",
            "OpenOptions",
            "remove_file",
            "rename(",
            "Command::",
            "TcpStream",
            "set_permissions",
            "Set-Acl",
        ] {
            assert!(!code.contains(interdit), "{interdit}");
        }
    }
}
