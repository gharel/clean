//! Catalogue : une règle TOML par cible, dans `catalogue/`.
//!
//! Une règle désigne ses emplacements de quatre façons :
//! - **fixes**, avec variables d'environnement et jokers dans un segment (`%LOCALAPPDATA%\*-updater`) ;
//! - **recherche** : des dossiers nommés (`target`, `Cache`…) trouvés sous des racines, avec un
//!   voisin qui prouve ce qu'ils sont (`Cargo.toml`, `Preferences`) ;
//! - **source** : lus dans les fichiers d'un outil (manifestes d'Ollama, bibliothèques de Steam) ;
//! - **découpage** : chaque entrée d'un emplacement devient un emplacement à part (un modèle, un
//!   fichier), pour être choisie seule.

use std::collections::HashSet;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::chemins::{self, Interdits};
use crate::sources;
use crate::win;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Famille {
    Ia,
    Dev,
    Jeux,
    Systeme,
    Nav,
    Sync,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Niveau {
    /// Se recrée seul : rien à perdre.
    SeRecree,
    /// À vérifier : se récupère, mais avec un coût (téléchargement, réglage).
    AVerifier,
    /// Information : Clean montre, n'agit pas.
    Information,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Methode {
    /// Le contenu part, le dossier reste.
    Contenu,
    /// Le dossier entier part (dossier de build d'un projet).
    Dossier,
    /// Des fichiers précis, tous dans le dossier de l'emplacement (un modèle d'Ollama : son
    /// manifeste et ses couches propres). Jamais écrit dans un fichier TOML.
    Fichiers,
    /// Un disque virtuel (WSL, Docker) qui se compacte : rien ne part à la corbeille, aucune
    /// donnée n'est retirée (spec 008). Seulement avec `source = "wsl"` ou `"docker"`.
    Compacter,
}

/// Emplacements lus dans les fichiers d'un outil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    /// Un modèle par emplacement : manifeste et couches qu'il est seul à utiliser.
    Ollama,
    /// Un jeu par emplacement, lu dans les manifestes du lanceur (information seulement).
    Steam,
    Epic,
    Gog,
    Ubisoft,
    /// Dossiers d'une ancienne version (`PhpStorm2025.2` quand `PhpStorm2026.3` est là).
    AnciennesVersions,
    /// Chaînes d'outils de rustup autres que celle par défaut.
    Rustup,
    /// Dossiers `app-x.y.z` des applis mises à jour par Squirrel, sauf le plus récent (spec 021).
    Squirrel,
    /// Anciennes versions des moteurs de LM Studio, sauf la plus récente et celle choisie (spec 021).
    LmStudio,
    /// Versions de Node.js installées par nvm, sauf l'active (spec 021).
    Nvm,
    /// Disques virtuels des distributions WSL (registre de l'utilisateur).
    Wsl,
    /// Disque virtuel de Docker Desktop (d'après ses réglages).
    Docker,
    /// Navigateurs de Playwright : la révision la plus récente de chaque navigateur (spec 035) ;
    /// les autres sont à la règle `playwright-anciennes` (`anciennes-versions`).
    Playwright,
    /// Distributions WSL, en information : nom, disque, dernière utilisation, commandes (spec 035).
    DistributionsWsl,
    /// Vidages mémoire du système (`MEMORY.DMP`, `Minidump`, `LiveKernelReports`), en information.
    VidagesSysteme,
}

/// Recherche de dossiers nommés sous des racines (`target` à côté d'un `Cargo.toml`…).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Recherche {
    pub racines: Vec<String>,
    /// Noms des dossiers cherchés (casse ignorée).
    pub noms: Vec<String>,
    /// Le dossier n'est retenu que si l'un de ces noms est à côté de lui (vide : aucune condition).
    #[serde(default)]
    pub voisins: Vec<String>,
    /// Le dossier n'est retenu que si son parent porte ce nom (`site-packages`, `.claude`).
    #[serde(default)]
    pub parent: Option<String>,
    /// Profondeur maximale des dossiers trouvés sous la racine (1 : enfants directs).
    pub profondeur: u32,
    #[serde(default)]
    pub ignorer: Vec<String>,
    /// Le dossier n'est retenu que si le `.gitignore` voisin le cite (`dist`, `build`) : la preuve
    /// qu'il est produit par un outil, pas écrit à la main.
    #[serde(default)]
    pub dans_gitignore: bool,
    /// Le voisin est un projet : sa date de dernière modification est relevée (projets dormants).
    #[serde(default)]
    pub projet: bool,
}

/// Chaque entrée d'un emplacement devient un emplacement à part, choisi seul.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Decouper {
    /// Profondeur des entrées sous l'emplacement (1 : ses enfants directs).
    pub profondeur: u32,
    /// Motif du nom (`models--*`), casse ignorée.
    #[serde(default)]
    pub motif: Option<String>,
    /// Plusieurs motifs : le nom doit en suivre un (`*.exe`, `*.msi`), casse ignorée.
    #[serde(default)]
    pub motifs: Vec<String>,
    /// Les fichiers de tous les étages jusqu'à `profondeur`, pas seulement du dernier (fichiers
    /// rangés par date, `sessions\2026\12\08`, à côté de fichiers archivés à plat).
    #[serde(default)]
    pub recursif: bool,
    /// L'âge minimal vient du réglage « Garder les conversations des IA » (spec 035), jamais
    /// moins d'un jour ; « Toujours » ne propose rien.
    #[serde(default)]
    pub conservation: bool,
    /// Seulement les entrées non modifiées depuis ce nombre de jours.
    #[serde(default)]
    pub age_min_jours: Option<u32>,
    #[serde(default = "vrai")]
    pub fichiers: bool,
    #[serde(default = "vrai")]
    pub dossiers: bool,
}

fn vrai() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Regle {
    pub id: String,
    pub famille: Famille,
    pub nom: String,
    /// Ce que c'est, en une phrase (spec 028) ; `consequence` dit ce qui se passe si on vide.
    #[serde(default)]
    pub explication: Option<String>,
    pub niveau: Niveau,
    pub consequence: String,
    pub methode: Methode,
    #[serde(default)]
    pub emplacements: Vec<String>,
    #[serde(default)]
    pub exclure: Vec<String>,
    #[serde(default)]
    pub programmes: Vec<String>,
    #[serde(default)]
    pub recherche: Option<Recherche>,
    #[serde(default)]
    pub source: Option<Source>,
    #[serde(default)]
    pub decouper: Option<Decouper>,
    /// Règle générique : elle cède tout emplacement qu'une règle dédiée couvre déjà.
    #[serde(default)]
    pub generique: bool,
    /// Lien qui ouvre l'outil concerné (lanceur de jeux, réglages de Windows).
    #[serde(default)]
    pub lien: Option<String>,
    #[serde(default)]
    pub lien_texte: Option<String>,
    /// Outil partagé par les projets (navigateurs de Playwright) : tant qu'un projet est en cours,
    /// il n'est jamais coché d'office ni en groupe (spec 042).
    #[serde(default)]
    pub sert_aux_projets: bool,
}

/// Les règles livrées avec Clean, intégrées à l'exécutable.
pub const INTEGRE: &[(&str, &str)] = &include!(concat!(env!("OUT_DIR"), "/catalogue.rs"));

#[derive(Debug, thiserror::Error)]
#[error("{fichier} : {message}")]
pub struct ErreurCatalogue {
    pub fichier: String,
    pub message: String,
}

/// Variables d'environnement, injectables pour les tests.
pub type Environnement<'a> = &'a (dyn Fn(&str) -> Option<String> + Sync);

/// L'environnement réel du processus, plus quelques variables propres à Clean :
/// `NPMRC_CACHE` (cache réglé dans `%USERPROFILE%\.npmrc`), `STEAM_PATH` (registre),
/// `GOG_JEUX` et `UBISOFT_JEUX` (jeux installés, lus dans le registre), `INVOKE_RACINE` (dossier
/// d'installation d'Invoke, lu dans les réglages de son lanceur, spec 028).
pub fn environnement_reel(nom: &str) -> Option<String> {
    match nom {
        "NPMRC_CACHE" => {
            let profil = std::env::var("USERPROFILE").ok()?;
            sources::cache_npmrc(&fs::read_to_string(Path::new(&profil).join(".npmrc")).ok()?)
        }
        "STEAM_PATH" => win::texte_registre(win::Ruche::Utilisateur, r"Software\Valve\Steam", "SteamPath")
            .map(|s| s.replace('/', "\\")),
        "GOG_JEUX" => sources::jeux_du_registre(true),
        "UBISOFT_JEUX" => sources::jeux_du_registre(false),
        // Le dossier Téléchargements, où qu'il soit (dossier connu de Windows, spec 035).
        "TELECHARGEMENTS" => win::dossiers_connus(&[windows::Win32::UI::Shell::FOLDERID_Downloads])
            .into_iter()
            .next()
            .map(|c| c.display().to_string()),
        "INVOKE_RACINE" => {
            let appdata = std::env::var("APPDATA").ok()?;
            let reglages = Path::new(&appdata).join(r"Invoke Community Edition\config.json");
            sources::racine_invoke(&fs::read_to_string(reglages).ok()?)
        }
        _ => std::env::var(nom).ok().filter(|v| !v.is_empty()),
    }
}

/// Remplace les `%VARIABLE%` ; `None` si une variable n'est pas définie.
pub fn developper(modele: &str, env: Environnement<'_>) -> Option<PathBuf> {
    let mut resultat = String::new();
    let mut reste = modele;
    while let Some(debut) = reste.find('%') {
        resultat.push_str(&reste[..debut]);
        let apres = &reste[debut + 1..];
        let fin = apres.find('%')?;
        resultat.push_str(&env(&apres[..fin])?);
        reste = &apres[fin + 1..];
    }
    resultat.push_str(reste);
    Some(PathBuf::from(resultat))
}

#[derive(Debug, Clone)]
pub struct Catalogue {
    pub regles: Vec<Regle>,
    interdits: Interdits,
}

impl Catalogue {
    /// Lit et valide toutes les règles. La moindre règle invalide fait échouer le chargement.
    pub fn charger(
        fichiers: &[(&str, &str)],
        interdits: &Interdits,
        env: Environnement<'_>,
    ) -> Result<Catalogue, ErreurCatalogue> {
        let mut regles = Vec::new();
        let mut ids = HashSet::new();
        for (fichier, texte) in fichiers {
            let erreur = |message: String| ErreurCatalogue { fichier: (*fichier).to_string(), message };
            let regle: Regle = toml::from_str(texte).map_err(|e| erreur(e.to_string()))?;
            valider(&regle, fichier, interdits, env).map_err(erreur)?;
            if !ids.insert(regle.id.clone()) {
                return Err(erreur(format!("identifiant « {} » en double", regle.id)));
            }
            regles.push(regle);
        }
        Ok(Catalogue { regles, interdits: interdits.clone() })
    }

    pub fn integre(interdits: &Interdits) -> Result<Catalogue, ErreurCatalogue> {
        Catalogue::charger(INTEGRE, interdits, &environnement_reel)
    }

    pub fn regle(&self, id: &str) -> Option<&Regle> {
        self.regles.iter().find(|r| r.id == id)
    }

    /// Les emplacements d'une règle, prêts à être mesurés : ceux que les interdits refusent sont
    /// écartés (sauf en information, où Clean ne fait que montrer), et une règle générique cède
    /// tout ce qu'une règle dédiée couvre déjà, pour ne jamais compter deux fois.
    pub fn emplacements(&self, regle: &Regle, env: Environnement<'_>) -> Vec<Emplacement> {
        self.emplacements_dans(regle, env, &Perimetre::default())
    }

    /// Comme [`Catalogue::emplacements`], avec les réglages (spec 007) : les dossiers de projets
    /// ajoutés aux recherches de projets, et les dossiers exclus jamais parcourus ni proposés.
    /// Un emplacement qui contient un dossier exclu est écarté entier : rien d'exclu ne part.
    pub fn emplacements_dans(&self, regle: &Regle, env: Environnement<'_>, perimetre: &Perimetre) -> Vec<Emplacement> {
        let mut liste = resoudre_dans(regle, env, perimetre);
        if !perimetre.exclus.is_empty() {
            liste.retain(|e| !perimetre.touche_un_exclu(&e.chemin));
        }
        // Un disque virtuel ne passe jamais par la corbeille : il se compacte en place.
        if regle.niveau != Niveau::Information && regle.methode != Methode::Compacter {
            liste.retain(|e| match e.methode {
                Methode::Fichiers => self.interdits.verifier_hors_arbres(&e.chemin).is_ok(),
                _ => self.interdits.verifier_emplacement(&e.chemin).is_ok(),
            });
        }
        if regle.generique {
            let dedies: Vec<String> = self
                .regles
                .iter()
                .filter(|r| !r.generique && r.id != regle.id && r.recherche.is_none())
                .flat_map(|r| resoudre(r, env))
                .map(|e| chemins::normaliser(&e.chemin))
                .collect();
            liste.retain(|e| {
                let cle = chemins::normaliser(&e.chemin);
                !dedies.iter().any(|d| dans_ou_egal(&cle, d) || dans_ou_egal(d, &cle))
            });
        }
        liste
    }
}

fn dans_ou_egal(enfant: &str, parent: &str) -> bool {
    enfant == parent || (enfant.starts_with(parent) && enfant.as_bytes().get(parent.len()) == Some(&b'\\'))
}

fn simple_nom(nom: &str) -> bool {
    !nom.is_empty() && !nom.contains(['\\', '/', '%']) && nom != "." && nom != ".."
}

const LIENS_PERMIS: &[&str] =
    &["steam://", "com.epicgames.launcher://", "uplay://", "goggalaxy://", "ms-settings:", "eadesktop://"];

/// Vrai si le lien ouvre un lanceur ou les réglages de Windows : jamais une page web ni un fichier.
pub fn lien_permis(lien: &str) -> bool {
    LIENS_PERMIS.iter().any(|p| lien.starts_with(p))
        && lien.chars().all(|c| c.is_ascii_alphanumeric() || ":/._-".contains(c))
}

fn valider(regle: &Regle, fichier: &str, interdits: &Interdits, env: Environnement<'_>) -> Result<(), String> {
    let attendu = fichier.trim_end_matches(".toml");
    if regle.id != attendu {
        return Err(format!("l’identifiant « {} » doit être le nom du fichier (« {attendu} »)", regle.id));
    }
    if !regle.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err("identifiant en minuscules, chiffres et tirets".into());
    }
    if regle.nom.trim().is_empty() || regle.consequence.trim().is_empty() {
        return Err("nom et conséquence obligatoires".into());
    }
    if regle.famille == Famille::Sync && regle.niveau != Niveau::Information {
        return Err("une règle de synchronisation est en information seulement".into());
    }
    if regle.methode == Methode::Fichiers {
        return Err("methode = \"fichiers\" est réservée aux sources".into());
    }
    let virtuel = regle.source.is_some_and(|s| matches!(s, Source::Wsl | Source::Docker));
    if virtuel != (regle.methode == Methode::Compacter) {
        return Err("methode = \"compacter\" va avec source = \"wsl\" ou \"docker\", et seulement elle".into());
    }
    if virtuel && regle.niveau != Niveau::AVerifier {
        return Err("un disque virtuel se compacte après vérification : niveau = \"a-verifier\"".into());
    }
    let jeu = regle.source.is_some_and(|s| matches!(s, Source::Steam | Source::Epic | Source::Gog | Source::Ubisoft));
    if (jeu || (regle.famille == Famille::Jeux && regle.methode == Methode::Dossier))
        && regle.niveau != Niveau::Information
    {
        return Err("un jeu se désinstalle par son lanceur : information seulement".into());
    }
    let montre = regle.source.is_some_and(|s| matches!(s, Source::DistributionsWsl | Source::VidagesSysteme));
    if montre && regle.niveau != Niveau::Information {
        return Err("distributions WSL et vidages du système : information seulement".into());
    }
    if let Some(lien) = &regle.lien
        && !lien_permis(lien)
    {
        return Err(format!("lien « {lien} » refusé : seulement un lanceur ou les réglages de Windows"));
    }
    match (&regle.recherche, &regle.source, regle.emplacements.is_empty()) {
        (None, None, true) => return Err("ni emplacement, ni recherche, ni source".into()),
        (Some(_), Some(_), _) => return Err("recherche et source sont exclusives".into()),
        (Some(_), None, false) => return Err("emplacements et recherche sont exclusifs".into()),
        (None, None, false) if regle.methode != Methode::Contenu && regle.decouper.is_none() => {
            return Err("un emplacement fixe se vide de son contenu : methode = \"contenu\"".into());
        }
        _ => {}
    }
    let a_joker = regle.emplacements.iter().any(|e| e.contains('*'));
    if regle.generique && regle.recherche.is_none() && !a_joker {
        return Err("une règle générique cherche (recherche ou joker)".into());
    }
    for nom in regle.exclure.iter().chain(regle.recherche.iter().flat_map(|r| r.ignorer.iter())) {
        if !simple_nom(nom) {
            return Err(format!("« {nom} » doit être un simple nom de dossier"));
        }
    }
    if let Some(recherche) = &regle.recherche {
        if recherche.noms.is_empty() {
            return Err("une recherche a au moins un nom".into());
        }
        let noms = recherche.noms.iter().chain(&recherche.voisins).chain(recherche.parent.iter());
        for nom in noms {
            if !simple_nom(nom) || nom.contains('*') {
                return Err(format!("« {nom} » : noms, voisins et parent d’une recherche sont de simples noms"));
            }
        }
        if recherche.profondeur == 0 || recherche.profondeur > 12 {
            return Err("profondeur de recherche entre 1 et 12".into());
        }
    }
    if let Some(decouper) = &regle.decouper {
        if decouper.profondeur == 0 || decouper.profondeur > 4 {
            return Err("profondeur de découpage entre 1 et 4".into());
        }
        for motif in decouper.motif.iter().chain(&decouper.motifs) {
            if motif.is_empty() || motif.contains(['\\', '/']) || motif.matches('*').count() > 1 {
                return Err(format!("motif « {motif} » : un simple nom, au plus un joker"));
            }
        }
        if decouper.conservation && decouper.age_min_jours.is_some() {
            return Err("conservation et age_min_jours sont exclusifs".into());
        }
    }
    // Un emplacement ne peut ni être protégé ni contenir quelque chose de protégé ; les
    // dossiers connus (profil, Temp…) sont acceptés comme emplacement « contenu », jamais déplacés.
    // Une règle d'information ne fait que montrer : elle peut viser Program Files (jeux).
    for modele in regle.emplacements.iter() {
        if modele.contains("**") || modele.matches('*').count() > 2 {
            return Err(format!("emplacement {modele} : au plus deux jokers simples"));
        }
        if let Some(chemin) = developper(modele, env) {
            if !chemin.is_absolute() {
                if !modele.starts_with('%') {
                    return Err(format!("emplacement {modele} : chemin relatif"));
                }
                // Variable de l'utilisateur mal réglée : l'emplacement sera ignoré, pas la règle.
                continue;
            }
            if chemin.components().take(2).any(|c| c.as_os_str().to_string_lossy().contains('*')) {
                return Err(format!("emplacement {modele} : pas de joker à la racine"));
            }
            // Une règle d'information ne fait que montrer. Une variable propre à un outil
            // (`HF_HOME`, `STEAM_PATH`) dépend du PC : l'emplacement est alors écarté à la
            // résolution s'il tombe dans un interdit, sans invalider tout le catalogue.
            if regle.niveau == Niveau::Information || !variables_standard(modele) {
                continue;
            }
            let chemin = chemins::canonique_ou_absolu(&chemin);
            let fichiers_seuls = regle.decouper.as_ref().is_some_and(|d| !d.dossiers && d.profondeur == 1);
            let verdict = if fichiers_seuls {
                interdits.verifier_hors_arbres(&chemin)
            } else {
                interdits.verifier_emplacement(&chemin)
            };
            verdict.map_err(|e| format!("emplacement {modele} : {e}"))?;
        }
    }
    Ok(())
}

/// Vrai si le modèle n'utilise que des variables de Windows (profil, AppData, Program Files…).
fn variables_standard(modele: &str) -> bool {
    const STANDARD: &[&str] = &[
        "USERPROFILE",
        "LOCALAPPDATA",
        "APPDATA",
        "TEMP",
        "TMP",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
        "ProgramData",
        "SystemRoot",
        "windir",
        "PUBLIC",
    ];
    modele.split('%').skip(1).step_by(2).all(|v| STANDARD.iter().any(|s| s.eq_ignore_ascii_case(v)))
}

/// Emplacement résolu d'une règle, prêt à être mesuré ou vidé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emplacement {
    /// Le dossier (méthodes contenu et dossier) ou le dossier qui contient les fichiers.
    pub chemin: PathBuf,
    pub methode: Methode,
    /// Méthode « fichiers » : les fichiers qui partent, tous dans `chemin`.
    pub fichiers: Vec<PathBuf>,
    /// Nom affiché : appli, profil, modèle, jeu.
    pub libelle: Option<String>,
    /// Montré et mesuré, jamais proposé (couches partagées par plusieurs modèles).
    pub information: bool,
    /// Dernière modification du projet voisin (projets dormants), en secondes depuis 1970.
    pub projet_modifie: Option<u64>,
    /// Date propre à l'emplacement (dernière partie d'un jeu), en secondes depuis 1970.
    pub date: Option<u64>,
    /// Lien propre à l'emplacement (désinstaller ce jeu avec son lanceur).
    pub lien: Option<String>,
    /// Disque virtuel (`wsl:{GUID}` ou `docker`), pour la méthode « compacter ».
    pub virtuel: Option<String>,
    /// Dernière utilisation connue (distribution WSL), en secondes depuis 1970.
    pub utilise_le: Option<u64>,
    /// Commandes à lancer vous-même, montrées avec « Copier » : Clean ne les lance jamais.
    pub commandes: Vec<String>,
}

impl Emplacement {
    pub fn simple(chemin: PathBuf, methode: Methode) -> Emplacement {
        Emplacement {
            chemin,
            methode,
            fichiers: Vec::new(),
            libelle: None,
            information: false,
            projet_modifie: None,
            date: None,
            lien: None,
            virtuel: None,
            utilise_le: None,
            commandes: Vec::new(),
        }
    }

    /// Identifiant stable et opaque, que la fenêtre renvoie pour choisir cet emplacement seul :
    /// jamais un chemin, et le cœur ne l'accepte que s'il le retrouve dans sa propre liste.
    pub fn cle(&self) -> String {
        let mut texte = chemins::normaliser(&self.chemin);
        if let Some(premier) = self.fichiers.first() {
            texte.push('|');
            texte.push_str(&chemins::normaliser(premier));
        }
        // FNV-1a 64 bits : stable d'une version à l'autre, sans dépendance.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for octet in texte.bytes() {
            h ^= u64::from(octet);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        format!("{h:016x}")
    }
}

/// Durée de conservation des conversations des IA par défaut, en jours (spec 035).
pub const CONSERVATION_PAR_DEFAUT: u32 = 30;

/// Ce que les réglages changent au catalogue (spec 007).
#[derive(Debug, Clone, Default)]
pub struct Perimetre {
    /// Dossiers de projets ajoutés au profil, pour les recherches de projets.
    pub projets: Vec<PathBuf>,
    /// Dossiers jamais parcourus.
    pub exclus: Vec<PathBuf>,
    /// Garder les conversations des IA tant de jours (spec 035) : `None` pour
    /// [`CONSERVATION_PAR_DEFAUT`], `Some(0)` pour toujours (rien n'est proposé).
    pub conversations_jours: Option<u32>,
}

impl Perimetre {
    /// Vrai si `chemin` est exclu, sous un exclu, ou en contient un.
    pub fn touche_un_exclu(&self, chemin: &Path) -> bool {
        self.exclus.iter().any(|x| chemins::est_dans(chemin, x) || chemins::est_dans(x, chemin))
    }

    fn est_exclu(&self, chemin: &Path) -> bool {
        self.exclus.iter().any(|x| chemins::est_dans(chemin, x))
    }
}

/// Les emplacements existants d'une règle, sans filtre (voir [`Catalogue::emplacements`]).
pub fn resoudre(regle: &Regle, env: Environnement<'_>) -> Vec<Emplacement> {
    resoudre_dans(regle, env, &Perimetre::default())
}

fn resoudre_dans(regle: &Regle, env: Environnement<'_>, perimetre: &Perimetre) -> Vec<Emplacement> {
    let mut liste = match (&regle.source, &regle.recherche) {
        (Some(source), _) => sources::resoudre(*source, regle, env),
        (None, Some(recherche)) => chercher_tout(recherche, regle.methode, env, perimetre),
        (None, None) => fixes(regle, env),
    };
    if let Some(decouper) = &regle.decouper {
        let age = if decouper.conservation {
            match perimetre.conversations_jours.unwrap_or(CONSERVATION_PAR_DEFAUT) {
                0 => return Vec::new(),
                jours => Some(jours.max(1)),
            }
        } else {
            decouper.age_min_jours
        };
        liste = decouper_tout(liste, decouper, age);
    }
    let mut vus = HashSet::new();
    liste.retain(|e| vus.insert(e.cle()));
    liste
}

fn est_lien_ou_absent(chemin: &Path) -> bool {
    match fs::symlink_metadata(chemin) {
        Ok(meta) => meta.file_attributes() & win::ATTR_REPARSE != 0,
        Err(_) => true,
    }
}

/// Correspondance d'un nom avec un motif à un joker au plus (`*-updater`), casse ignorée.
pub(crate) fn correspond(nom: &str, motif: &str) -> bool {
    let nom = nom.to_lowercase();
    let motif = motif.to_lowercase();
    match motif.split_once('*') {
        None => nom == motif,
        Some((debut, fin)) => nom.len() >= debut.len() + fin.len() && nom.starts_with(debut) && nom.ends_with(fin),
    }
}

/// Développe les jokers d'un chemin : seulement des dossiers réels (ni liens ni jonctions).
/// Rend chaque chemin avec le nom qui a remplacé le premier joker.
pub(crate) fn etendre(chemin: &Path) -> Vec<(PathBuf, Option<String>)> {
    let mut courants: Vec<(PathBuf, Option<String>)> = vec![(PathBuf::new(), None)];
    for composant in chemin.components() {
        let texte = composant.as_os_str().to_string_lossy();
        if !texte.contains('*') {
            for (c, _) in courants.iter_mut() {
                c.push(composant);
            }
            continue;
        }
        let mut suivants = Vec::new();
        for (dossier, libelle) in courants {
            let Ok(entrees) = fs::read_dir(&dossier) else { continue };
            for entree in entrees.flatten() {
                let nom = entree.file_name().to_string_lossy().into_owned();
                let Ok(meta) = entree.metadata() else { continue };
                if meta.is_dir() && meta.file_attributes() & win::ATTR_REPARSE == 0 && correspond(&nom, &texte) {
                    suivants.push((entree.path(), libelle.clone().or(Some(nom))));
                }
            }
        }
        courants = suivants;
    }
    courants.sort();
    courants
}

fn fixes(regle: &Regle, env: Environnement<'_>) -> Vec<Emplacement> {
    let mut resultat = Vec::new();
    for chemin in regle.emplacements.iter().filter_map(|m| developper(m, env)).filter(|c| c.is_absolute()) {
        let candidats = if chemin.to_string_lossy().contains('*') { etendre(&chemin) } else { vec![(chemin, None)] };
        for (chemin, libelle) in candidats {
            let Ok(meta) = fs::symlink_metadata(&chemin) else { continue };
            if meta.file_attributes() & win::ATTR_REPARSE != 0 || !meta.is_dir() {
                continue;
            }
            if let Ok(chemin) = fs::canonicalize(&chemin) {
                let methode = if regle.decouper.is_some() { Methode::Contenu } else { regle.methode };
                resultat.push(Emplacement { libelle, ..Emplacement::simple(chemin, methode) });
            }
        }
    }
    resultat
}

fn secondes(date: SystemTime) -> Option<u64> {
    date.duration_since(SystemTime::UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// Date de dernière modification d'un projet : la plus récente de ses entrées de premier niveau
/// (fichiers et dossiers, `.git` compris), sans les dossiers de build eux-mêmes.
pub(crate) fn date_projet(projet: &Path, sans: &[String]) -> Option<u64> {
    const BUILD: &[&str] = &["target", "node_modules", ".venv", "dist", "build", ".next", ".turbo"];
    let mut date = None;
    for entree in fs::read_dir(projet).ok()?.flatten() {
        let nom = entree.file_name().to_string_lossy().to_lowercase();
        if BUILD.contains(&nom.as_str()) || sans.iter().any(|s| s.eq_ignore_ascii_case(&nom)) {
            continue;
        }
        if let Some(d) = entree.metadata().ok().and_then(|m| m.modified().ok()).and_then(secondes) {
            date = date.max(Some(d));
        }
    }
    date
}

/// Date d'activité d'un projet (spec 042) : la sienne, ou celle du dépôt git qui le contient si elle
/// est plus récente. Un sous-dossier d'un dépôt où l'on travaille ne passe jamais pour dormant.
fn date_activite(projet: &Path, sans: &[String]) -> Option<u64> {
    let depot = projet.ancestors().find(|d| d.join(".git").exists());
    let du_depot = depot.filter(|d| *d != projet).and_then(|d| date_projet(d, sans));
    date_projet(projet, sans).max(du_depot)
}

fn gitignore_cite(projet: &Path, nom: &str) -> bool {
    let Ok(texte) = fs::read_to_string(projet.join(".gitignore")) else { return false };
    texte.lines().any(|ligne| {
        let ligne = ligne.trim();
        !ligne.starts_with('#')
            && !ligne.starts_with('!')
            && ligne.trim_start_matches('/').trim_end_matches('/').eq_ignore_ascii_case(nom)
    })
}

struct Trouve {
    chemin: PathBuf,
    libelle: String,
    projet: Option<u64>,
}

fn chercher_tout(
    recherche: &Recherche,
    methode: Methode,
    env: Environnement<'_>,
    perimetre: &Perimetre,
) -> Vec<Emplacement> {
    let trouves = Mutex::new(Vec::new());
    let mut racines: Vec<PathBuf> =
        recherche.racines.iter().filter_map(|m| developper(m, env)).filter(|c| c.is_absolute()).collect();
    if recherche.projet {
        racines.extend(perimetre.projets.iter().filter(|c| c.is_absolute()).cloned());
    }
    // Un dossier de projets sous le profil est relu depuis lui-même (sa profondeur repart de
    // zéro) ; les doublons sont retirés par leur clé dans `resoudre_dans`.
    for racine in racines {
        if est_lien_ou_absent(&racine) || perimetre.est_exclu(&racine) {
            continue;
        }
        let Ok(racine) = fs::canonicalize(&racine) else { continue };
        rayon::scope(|portee| explorer(portee, racine, None, recherche, &perimetre.exclus, 1, &trouves));
    }
    let mut trouves = trouves.into_inner().unwrap_or_default();
    trouves.sort_by(|a, b| a.chemin.cmp(&b.chemin));
    trouves
        .into_iter()
        .map(|t| Emplacement {
            libelle: Some(t.libelle),
            projet_modifie: t.projet,
            ..Emplacement::simple(t.chemin, methode)
        })
        .collect()
}

fn explorer<'a>(
    portee: &rayon::Scope<'a>,
    dossier: PathBuf,
    appli: Option<String>,
    recherche: &'a Recherche,
    exclus: &'a [PathBuf],
    profondeur: u32,
    trouves: &'a Mutex<Vec<Trouve>>,
) {
    if exclus.iter().any(|x| chemins::est_dans(&dossier, x)) {
        return;
    }
    let Ok(entrees) = fs::read_dir(&dossier) else { return };
    let entrees: Vec<_> = entrees.flatten().collect();
    let nom_de = |e: &fs::DirEntry| e.file_name().to_string_lossy().into_owned();
    let a_voisin = recherche.voisins.is_empty()
        || entrees.iter().any(|e| recherche.voisins.iter().any(|v| v.eq_ignore_ascii_case(&nom_de(e))));
    let parent_ok = recherche
        .parent
        .as_ref()
        .is_none_or(|p| dossier.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(p)));
    for entree in entrees {
        let Ok(meta) = entree.metadata() else { continue };
        if !meta.is_dir() || meta.file_attributes() & win::ATTR_REPARSE != 0 {
            continue;
        }
        let nom = nom_de(&entree);
        let cherche = recherche.noms.iter().any(|n| n.eq_ignore_ascii_case(&nom));
        if cherche && a_voisin && parent_ok && (!recherche.dans_gitignore || gitignore_cite(&dossier, &nom)) {
            let projet = if recherche.projet { date_activite(&dossier, &recherche.noms) } else { None };
            let libelle = if recherche.projet {
                dossier.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            } else {
                appli.clone().unwrap_or_else(|| nom.clone())
            };
            if let Ok(mut t) = trouves.lock() {
                t.push(Trouve { chemin: entree.path(), libelle, projet });
            }
            continue;
        }
        if profondeur >= recherche.profondeur || cherche {
            continue;
        }
        let cache = nom.starts_with('.') && recherche.parent.as_ref().is_none_or(|p| !p.eq_ignore_ascii_case(&nom));
        if cache || nom.starts_with('$') || recherche.ignorer.iter().any(|i| i.eq_ignore_ascii_case(&nom)) {
            continue;
        }
        // L'appli est nommée d'après son dossier, sous `Programs` quand elle y est installée.
        let appli = match &appli {
            None if nom.eq_ignore_ascii_case("Programs") => None,
            None => Some(nom.clone()),
            Some(a) => Some(a.clone()),
        };
        let chemin = entree.path();
        portee.spawn(move |portee| explorer(portee, chemin, appli, recherche, exclus, profondeur + 1, trouves));
    }
}

/// Vrai si le nom suit le motif ou l'un des motifs (aucun motif : tout nom).
fn suit_les_motifs(nom: &str, decouper: &Decouper) -> bool {
    let mut motifs = decouper.motif.iter().chain(&decouper.motifs).peekable();
    motifs.peek().is_none() || motifs.any(|m| correspond(nom, m))
}

/// Date d'un fichier : la plus récente de sa création et de sa modification (un installateur
/// téléchargé hier garde parfois la date de modification de son éditeur).
fn date_fichier(meta: &fs::Metadata) -> Option<u64> {
    let modifie = meta.modified().ok().and_then(secondes);
    let cree = meta.created().ok().and_then(secondes);
    modifie.max(cree)
}

fn decouper_tout(liste: Vec<Emplacement>, decouper: &Decouper, age_min_jours: Option<u32>) -> Vec<Emplacement> {
    let limite = age_min_jours.map(|j| {
        let maintenant = secondes(SystemTime::now()).unwrap_or(0);
        maintenant.saturating_sub(u64::from(j) * 86_400)
    });
    let mut resultat = Vec::new();
    for racine in liste {
        let mut niveau = vec![racine.chemin.clone()];
        for etage in 1..=decouper.profondeur {
            let mut suivant = Vec::new();
            for dossier in niveau {
                let Ok(entrees) = fs::read_dir(&dossier) else { continue };
                for entree in entrees.flatten() {
                    let Ok(meta) = entree.metadata() else { continue };
                    if meta.file_attributes() & win::ATTR_REPARSE != 0 {
                        continue;
                    }
                    if etage < decouper.profondeur {
                        if meta.is_dir() {
                            suivant.push(entree.path());
                        }
                        // En récursif, un fichier d'un étage intermédiaire compte aussi.
                        if !decouper.recursif || meta.is_dir() {
                            continue;
                        }
                    }
                    let nom = entree.file_name().to_string_lossy().into_owned();
                    // Les entrées cachées (`.locks`) restent avec leur dossier.
                    if nom.starts_with('.') {
                        continue;
                    }
                    let garde = if meta.is_dir() { decouper.dossiers } else { decouper.fichiers };
                    if !garde || !suit_les_motifs(&nom, decouper) {
                        continue;
                    }
                    if let Some(limite) = limite {
                        let date = if meta.is_dir() { date_projet(&entree.path(), &[]) } else { date_fichier(&meta) };
                        if date.is_some_and(|d| d > limite) {
                            continue;
                        }
                    }
                    let mut e = if meta.is_dir() {
                        Emplacement::simple(entree.path(), Methode::Dossier)
                    } else {
                        Emplacement {
                            fichiers: vec![entree.path()],
                            ..Emplacement::simple(dossier.clone(), Methode::Fichiers)
                        }
                    };
                    e.libelle = Some(nom);
                    resultat.push(e);
                }
            }
            niveau = suivant;
        }
    }
    resultat.sort_by(|a, b| a.libelle.cmp(&b.libelle));
    resultat
}

#[cfg(test)]
mod tests {
    use super::{correspond, lien_permis};

    #[test]
    fn motifs_a_un_joker() {
        assert!(correspond("claude-updater", "*-updater"));
        assert!(correspond("Models--org--nom", "models--*"));
        assert!(!correspond("updater", "*-updater"));
        assert!(correspond("Cache", "cache"));
        assert!(!correspond("Cache2", "cache"));
    }

    #[test]
    fn liens_des_lanceurs_seulement() {
        assert!(lien_permis("steam://uninstall/570"));
        assert!(lien_permis("ms-settings:appsfeatures"));
        assert!(!lien_permis("https://exemple.org"));
        assert!(!lien_permis("file:///C:/Windows"));
        assert!(!lien_permis("steam://run/1 & calc"));
    }
}
