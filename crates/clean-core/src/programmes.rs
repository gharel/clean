//! Programmes installés et désinstallation (spec 010, ADR 0007).
//!
//! Clean lit les programmes déclarés dans les clés `Uninstall` du registre, comme les Paramètres
//! de Windows, et ne désinstalle jamais lui-même : il lance le **programme de l'éditeur**, tel
//! que le registre le déclare, avec son assistant visible. Ensuite seulement, il cherche les
//! restes dans le profil, qui passent par l'aperçu et la corbeille.
//!
//! Garde-fous :
//! - `QuietUninstallString` n'est jamais lu : aucune désinstallation silencieuse ;
//! - le découpage d'`UninstallString` ([`decouper`]) n'ajoute jamais `cmd /c` ni d'argument, et
//!   refuse ce qu'il ne comprend pas (la fenêtre propose alors les Paramètres de Windows) ;
//! - un reste n'est jamais le dossier entier d'un éditeur, ni un dossier qui contient un autre
//!   programme installé ou un programme en cours ([`restes`]).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::chemins::{self, Interdits};
use crate::win::Ruche;
use crate::win::registre::{self, Cle};

/// Les trois clés lues, avec leur portée.
pub const CLES: [(Origine, &str); 3] = [
    (Origine::Machine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    (Origine::Machine32, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    (Origine::Utilisateur, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
];

/// Page des Paramètres de Windows qui liste les applications installées.
pub const PARAMETRES_APPLIS: &str = "ms-settings:appsfeatures";

/// Où le programme est déclaré.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origine {
    Machine,
    Machine32,
    Utilisateur,
    Store,
}

impl Origine {
    pub fn prefixe(self) -> &'static str {
        match self {
            Origine::Machine => "hklm",
            Origine::Machine32 => "hklm32",
            Origine::Utilisateur => "hkcu",
            Origine::Store => "msix",
        }
    }

    /// « pour vous » ou « tous les utilisateurs ».
    pub fn pour_tous(self) -> bool {
        matches!(self, Origine::Machine | Origine::Machine32)
    }
}

/// Le geste officiel de désinstallation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "genre", rename_all = "kebab-case")]
pub enum Desinstallation {
    /// Paquet Windows Installer : `msiexec.exe /x {GUID}`.
    Msi { code: String },
    /// Programme de l'éditeur, lancé tel quel par `ShellExecuteExW`.
    Commande { exe: PathBuf, arguments: String },
    /// Adresse d'un lanceur de jeux (`steam://uninstall/…`), ouverte par le Shell.
    Lanceur { adresse: String, lanceur: String },
    /// Appli du Store : `RemovePackageAsync` (nom complet du paquet).
    Store { paquet: String },
    /// Rien que Clean sache lancer : la fenêtre propose les Paramètres de Windows.
    Parametres { raison: String },
}

/// Pourquoi une ligne n'a pas de bouton « Désinstaller », ou demande une case de plus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Protection {
    /// Clean lui-même, ou le runtime WebView2 dont il a besoin : pas de bouton.
    NecessaireAClean,
    /// `NoRemove = 1` : l'éditeur bloque la désinstallation.
    BloqueeParLEditeur,
    /// Redistribuable, runtime ou pilote : d'autres programmes en ont sans doute besoin.
    Partage,
    /// Le Microsoft Store : fait partie de Windows, pas de bouton.
    PartieDeWindows,
}

/// Un programme installé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Programme {
    /// Clé stable : `hklm:<clé>`, `hklm32:<clé>`, `hkcu:<clé>` ou `msix:<paquet>`.
    pub id: String,
    pub origine: Origine,
    /// Nom de la sous-clé (`{GUID}` pour un paquet Windows Installer).
    pub cle: String,
    pub nom: String,
    pub editeur: Option<String>,
    pub version: Option<String>,
    /// Date d'installation, `AAAA-MM-JJ`.
    pub date: Option<String>,
    /// Vrai si la date est celle de la dernière écriture de la clé (« environ »).
    pub date_approximative: bool,
    pub emplacement: Option<PathBuf>,
    /// Taille déclarée par l'éditeur (`EstimatedSize`), en octets : jamais présentée comme une mesure.
    pub taille_declaree: Option<u64>,
    /// Appli du Store : son dossier de données (`%LOCALAPPDATA%\Packages\<famille>`), seul mesuré.
    pub dossier_donnees: Option<PathBuf>,
    /// Appli du Store : son dossier d'installation, montré seulement. Jamais dans `emplacement`, que
    /// lisent la mesure et la recherche des fichiers laissés.
    pub dossier_paquet: Option<PathBuf>,
    pub desinstallation: Desinstallation,
    pub protection: Option<Protection>,
    /// Lanceur de jeux qui gère ce programme, s'il y en a un.
    pub lanceur: Option<String>,
    /// La valeur `DisplayIcon` de sa clé, telle quelle (spec 018) : jamais envoyée à la fenêtre.
    #[serde(skip)]
    pub display_icon: Option<String>,
}

impl Programme {
    /// Où lire son icône : le logo du paquet pour une appli du Store, sinon `DisplayIcon`.
    pub fn source_icone(&self) -> Option<crate::icones::Source> {
        match &self.desinstallation {
            Desinstallation::Store { paquet } => Some(crate::icones::Source::Paquet(paquet.clone())),
            _ => self
                .display_icon
                .as_deref()
                .and_then(|v| crate::icones::depuis_display_icon(v, &crate::win::registre::developper)),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------------------------

/// Lit tous les programmes déclarés au registre (lecture seule).
pub fn lire_registre() -> Vec<Programme> {
    let mut programmes = Vec::new();
    for (origine, chemin) in CLES {
        let ruche = if origine == Origine::Utilisateur { Ruche::Utilisateur } else { Ruche::Machine };
        for nom in crate::win::sous_cles(ruche, chemin) {
            if let Some(cle) = registre::lire_cle(ruche, &format!(r"{chemin}\{nom}"))
                && let Some(p) = depuis_cle(origine, &nom, &cle, &|p| p.exists())
            {
                programmes.push(p);
            }
        }
    }
    dedoublonner(programmes)
}

/// Un programme à partir d'une clé `Uninstall`, ou `None` s'il ne doit pas être montré (mêmes
/// filtres que les Paramètres de Windows).
pub(crate) fn depuis_cle(
    origine: Origine,
    nom_cle: &str,
    cle: &Cle,
    existe: &dyn Fn(&Path) -> bool,
) -> Option<Programme> {
    let nom = cle.texte("DisplayName")?;
    if cle.nombre("SystemComponent") == Some(1) || cle.texte("ParentKeyName").is_some() {
        return None;
    }
    if let Some(genre) = cle.texte("ReleaseType") {
        let g = genre.to_lowercase();
        if g.contains("update") || g.contains("hotfix") || g.contains("rollup") {
            return None;
        }
    }
    let editeur = cle.texte("Publisher");
    let (date, date_approximative) = match cle.texte("InstallDate").and_then(|d| date_installation(&d)) {
        Some(d) => (Some(d), false),
        None => (crate::format::jour_filetime(cle.modifiee), true),
    };
    let emplacement = cle
        .texte("InstallLocation")
        .map(|t| PathBuf::from(t.trim_matches('"').trim_end_matches('\\')))
        .filter(|p| p.is_absolute());
    let taille_declaree = cle.nombre("EstimatedSize").filter(|&k| k > 0).map(|k| u64::from(k) * 1024);
    let desinstallation = desinstallation(nom_cle, cle, existe);
    let lanceur = match &desinstallation {
        Desinstallation::Lanceur { lanceur, .. } => Some(lanceur.clone()),
        _ => None,
    };
    let protection = if cle.nombre("NoRemove") == Some(1) {
        Some(Protection::BloqueeParLEditeur)
    } else {
        protection(&nom, editeur.as_deref())
    };
    Some(Programme {
        id: format!("{}:{nom_cle}", origine.prefixe()),
        origine,
        cle: nom_cle.to_string(),
        nom,
        editeur,
        version: cle.texte("DisplayVersion"),
        date,
        date_approximative,
        emplacement,
        taille_declaree,
        dossier_donnees: None,
        dossier_paquet: None,
        desinstallation,
        protection,
        lanceur,
        display_icon: cle.texte("DisplayIcon"),
    })
}

/// Paquets qu'on ne propose jamais de retirer : App Installer porte winget (spec 012) et le Store
/// fait partie de Windows.
const PAQUETS_PROTEGES: [(&str, Protection); 2] = [
    ("Microsoft.DesktopAppInstaller", Protection::NecessaireAClean),
    ("Microsoft.WindowsStore", Protection::PartieDeWindows),
];

/// Les applis du Store de l'utilisateur ; les composants signés par Windows ne sont pas montrés.
pub fn lire_store() -> std::io::Result<Vec<Programme>> {
    Ok(crate::win::paquets::lister()?.into_iter().filter(|p| !p.systeme).map(depuis_paquet).collect())
}

fn depuis_paquet(p: crate::win::paquets::Paquet) -> Programme {
    let protection = PAQUETS_PROTEGES
        .iter()
        .find(|(nom, _)| nom.eq_ignore_ascii_case(&p.nom_paquet))
        .map(|(_, protection)| *protection)
        .or_else(|| protection(&p.nom, p.editeur.as_deref()));
    Programme {
        id: format!("{}:{}", Origine::Store.prefixe(), p.nom_complet),
        origine: Origine::Store,
        cle: p.nom_complet.clone(),
        nom: p.nom,
        editeur: p.editeur,
        version: Some(p.version),
        date: p.installe_le.and_then(crate::format::jour_filetime),
        date_approximative: false,
        emplacement: None,
        taille_declaree: None,
        dossier_donnees: crate::win::paquets::dossier_donnees(&p.famille),
        dossier_paquet: p.dossier,
        desinstallation: Desinstallation::Store { paquet: p.nom_complet },
        protection,
        lanceur: None,
        display_icon: None,
    }
}

/// Tous les programmes : registre puis Store, triés par nom. Une erreur de lecture du Store est
/// rendue à part : la liste du registre reste valable.
pub fn lire() -> (Vec<Programme>, Option<String>) {
    let mut programmes = lire_registre();
    let erreur = match lire_store() {
        Ok(store) => {
            programmes.extend(store);
            None
        }
        Err(e) => Some(e.to_string()),
    };
    programmes.sort_by_key(|p| (p.nom.to_lowercase(), p.id.clone()));
    (programmes, erreur)
}

// ---------------------------------------------------------------------------------------------
// Désinstallation
// ---------------------------------------------------------------------------------------------

/// Ce que Clean a lancé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "genre", rename_all = "kebab-case")]
pub enum Lancement {
    /// L'assistant de l'éditeur est ouvert ; la fenêtre attend qu'il se termine (ou « J'ai terminé »).
    Assistant,
    /// Adresse à ouvrir par le Shell (lanceur de jeux) : Clean ne voit pas la suite.
    Adresse { adresse: String },
    /// Appli du Store retirée.
    Retiree,
}

#[derive(Debug, thiserror::Error)]
pub enum ErreurDesinstallation {
    #[error("{0}")]
    Refus(String),
    #[error("l'assistant n'a pas pu être ouvert : {0}")]
    Lancement(String),
    #[error("Windows n'a pas retiré l'appli : {0}")]
    Store(String),
}

/// Ce qui serait lancé pour désinstaller `p` : exécutable et arguments, tels que le registre les
/// déclare. Refus pour un programme protégé ou une commande incomprise.
pub fn commande_de(p: &Programme) -> Result<Option<(PathBuf, String)>, ErreurDesinstallation> {
    match p.protection {
        Some(Protection::NecessaireAClean) => return Err(ErreurDesinstallation::Refus("Clean en a besoin".into())),
        Some(Protection::BloqueeParLEditeur) => {
            return Err(ErreurDesinstallation::Refus("l'éditeur bloque la désinstallation".into()));
        }
        Some(Protection::PartieDeWindows) => return Err(ErreurDesinstallation::Refus("fait partie de Windows".into())),
        Some(Protection::Partage) | None => {}
    }
    match &p.desinstallation {
        Desinstallation::Msi { code } if est_guid(code) => Ok(Some((systeme32("msiexec.exe"), format!("/x {code}")))),
        Desinstallation::Commande { exe, arguments } => Ok(Some((exe.clone(), arguments.clone()))),
        Desinstallation::Lanceur { .. } | Desinstallation::Store { .. } => Ok(None),
        Desinstallation::Msi { .. } => Err(ErreurDesinstallation::Refus("code produit invalide".into())),
        Desinstallation::Parametres { raison } => Err(ErreurDesinstallation::Refus(raison.clone())),
    }
}

/// Un assistant ouvert, dont on peut attendre la fin.
pub struct Assistant(crate::win::eleve::Processus);

impl Assistant {
    /// `Some(code)` si l'assistant s'est terminé dans le délai.
    pub fn attendre(&self, delai_ms: u32) -> Option<u32> {
        if self.0.attendre_fin(delai_ms) { self.0.code_sortie() } else { None }
    }
}

/// Lance la désinstallation officielle de `p` : l'assistant de l'éditeur, **visible**, tel que le
/// registre le déclare (jamais `QuietUninstallString`, jamais d'argument ajouté). Pour une appli
/// du Store, `RemovePackageAsync` pour l'utilisateur courant. Jamais appelé par les tests sur un
/// vrai PC.
pub fn desinstaller(p: &Programme) -> Result<(Lancement, Option<Assistant>), ErreurDesinstallation> {
    if let Some((exe, arguments)) = commande_de(p)? {
        let processus = crate::win::eleve::lancer_visible(&exe, &arguments)
            .map_err(|e| ErreurDesinstallation::Lancement(e.to_string()))?;
        return Ok((Lancement::Assistant, Some(Assistant(processus))));
    }
    match &p.desinstallation {
        Desinstallation::Lanceur { adresse, .. } => Ok((Lancement::Adresse { adresse: adresse.clone() }, None)),
        Desinstallation::Store { paquet } => {
            crate::win::paquets::retirer(paquet).map_err(|e| ErreurDesinstallation::Store(e.to_string()))?;
            Ok((Lancement::Retiree, None))
        }
        _ => Err(ErreurDesinstallation::Refus("rien à lancer".into())),
    }
}

/// Vrai si le programme est encore déclaré (clé `Uninstall` ou paquet présent).
pub fn encore_installe(p: &Programme) -> bool {
    match p.origine {
        Origine::Store => crate::win::paquets::installe(&p.cle),
        origine => {
            let Some((_, chemin)) = CLES.iter().find(|(o, _)| *o == origine) else { return false };
            let ruche = if origine == Origine::Utilisateur { Ruche::Utilisateur } else { Ruche::Machine };
            registre::lire_cle(ruche, &format!(r"{chemin}\{}", p.cle)).is_some()
        }
    }
}

/// Les exécutables des programmes en cours (lecture seule).
pub fn executables_en_cours() -> Vec<PathBuf> {
    crate::win::processus_detailles()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.image.map(PathBuf::from))
        .collect()
}

/// Les noms que les restes ne doivent jamais viser : noms sans version et éditeurs des autres
/// programmes installés.
pub fn autres_noms(tous: &[Programme], sauf: &str) -> Vec<String> {
    let mut noms: Vec<String> = tous
        .iter()
        .filter(|p| p.id != sauf)
        .flat_map(|p| [Some(nom_sans_version(&p.nom)), p.editeur.clone()])
        .flatten()
        .filter(|n| !n.trim().is_empty())
        .collect();
    noms.sort();
    noms.dedup();
    noms
}

/// Sens des codes de sortie connus de Windows Installer.
pub fn sens_du_code(code: u32) -> Option<&'static str> {
    match code {
        0 => Some("terminé"),
        1602 => Some("annulée dans l'assistant"),
        1605 => Some("ce programme n'était déjà plus installé"),
        1618 => Some("une autre installation est en cours ; réessayez dans un moment"),
        1641 | 3010 => Some("terminé ; redémarrez le PC pour finir"),
        _ => None,
    }
}

/// `20261204` → `2026-12-04` (certains installateurs écrivent aussi `2026-12-04` ou `04/12/2026`).
fn date_installation(texte: &str) -> Option<String> {
    let chiffres: String = texte.chars().filter(char::is_ascii_digit).collect();
    if chiffres.len() != 8 {
        return None;
    }
    let (a, m, j) = if texte.len() == 8 || texte.find(['-', '.']) == Some(4) {
        (&chiffres[..4], &chiffres[4..6], &chiffres[6..])
    } else {
        (&chiffres[4..], &chiffres[2..4], &chiffres[..2])
    };
    let (an, mois, jour): (u32, u32, u32) = (a.parse().ok()?, m.parse().ok()?, j.parse().ok()?);
    ((1990..=2100).contains(&an) && (1..=12).contains(&mois) && (1..=31).contains(&jour))
        .then(|| format!("{an:04}-{mois:02}-{jour:02}"))
}

fn protection(nom: &str, editeur: Option<&str>) -> Option<Protection> {
    let n = nom.to_lowercase();
    if nom == "Clean" || n.starts_with("microsoft edge webview2") {
        return Some(Protection::NecessaireAClean);
    }
    let partage = (n.starts_with("microsoft visual c++") && (n.contains("redistributable") || n.contains("runtime")))
        || n.starts_with("microsoft .net")
        || n.starts_with("microsoft windows desktop runtime")
        || n.starts_with("microsoft asp.net core")
        || n.starts_with("java ")
        || n.starts_with("java(tm)")
        || n.contains(" runtime")
        || n.contains("redistributable")
        || ((n.contains("driver") || n.contains("pilote"))
            && editeur.is_some_and(|e| {
                let e = e.to_lowercase();
                ["intel", "nvidia", "amd", "advanced micro devices", "realtek", "qualcomm", "mediatek", "synaptics"]
                    .iter()
                    .any(|f| e.contains(f))
            }));
    partage.then_some(Protection::Partage)
}

/// Une même entrée vue dans deux clés n'apparaît qu'une fois, **seulement** si son nom, sa
/// version et sa désinstallation sont identiques : une clé de HKCU, que tout programme peut écrire
/// sans droits, ne masque jamais celle de HKLM.
fn dedoublonner(mut programmes: Vec<Programme>) -> Vec<Programme> {
    let mut vus = HashSet::new();
    programmes.retain(|p| {
        let desinstallation = serde_json::to_string(&p.desinstallation).unwrap_or_default();
        vus.insert((p.nom.to_lowercase(), p.version.clone().unwrap_or_default().to_lowercase(), desinstallation))
    });
    programmes
}

// ---------------------------------------------------------------------------------------------
// Découpage de la commande de désinstallation
// ---------------------------------------------------------------------------------------------

const LANCEURS: [(&str, &str); 6] = [
    ("steam://", "Steam"),
    ("com.epicgames.launcher://", "Epic Games"),
    ("uplay://", "Ubisoft Connect"),
    ("goggalaxy://", "GOG Galaxy"),
    ("origin2://", "EA"),
    ("battlenet://", "Battle.net"),
];

/// Un code produit Windows Installer : `{8-4-4-4-12}` en hexadécimal.
pub fn est_guid(texte: &str) -> bool {
    let b = texte.as_bytes();
    b.len() == 38
        && b[0] == b'{'
        && b[37] == b'}'
        && b[1..37]
            .iter()
            .enumerate()
            .all(|(i, &c)| if [8, 13, 18, 23].contains(&i) { c == b'-' } else { c.is_ascii_hexdigit() })
}

fn desinstallation(nom_cle: &str, cle: &Cle, existe: &dyn Fn(&Path) -> bool) -> Desinstallation {
    if cle.nombre("WindowsInstaller") == Some(1) && est_guid(nom_cle) {
        return Desinstallation::Msi { code: nom_cle.to_uppercase() };
    }
    match cle.texte("UninstallString") {
        Some(commande) => decouper(&commande, existe),
        None => Desinstallation::Parametres { raison: "aucune commande de désinstallation déclarée".into() },
    }
}

fn systeme32(exe: &str) -> PathBuf {
    let racine = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    racine.join("System32").join(exe)
}

/// Interpréteurs de scripts : jamais lancés par Clean comme désinstallateur.
const INTERPRETEURS: [&str; 6] = ["cmd.exe", "powershell.exe", "pwsh.exe", "mshta.exe", "wscript.exe", "cscript.exe"];

/// Découpe un `UninstallString` en exécutable et arguments, sans rien y ajouter.
pub fn decouper(commande: &str, existe: &dyn Fn(&Path) -> bool) -> Desinstallation {
    let c = commande.trim();
    // En ASCII seulement : les positions trouvées dans `minuscules` servent à découper `c`, et
    // `to_lowercase` change la longueur de certains caractères (« İ »).
    let minuscules = c.to_ascii_lowercase();
    let refus = |raison: &str| Desinstallation::Parametres { raison: raison.to_string() };

    for (prefixe, lanceur) in LANCEURS {
        if minuscules.starts_with(prefixe) {
            // L'adresse part telle quelle vers le Shell : rien qui puisse y ajouter un argument.
            if c.chars().any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '"' | ',' | '^' | '&' | '|')) {
                return refus("adresse de lanceur inattendue");
            }
            return Desinstallation::Lanceur { adresse: c.to_string(), lanceur: lanceur.to_string() };
        }
    }
    // `MsiExec.exe /I{GUID}` ouvre la modification : on demande la désinstallation (`/x`).
    let sans_guillemets = minuscules.replace('"', "");
    let msiexec = sans_guillemets.starts_with("msiexec") || sans_guillemets.contains(r"\msiexec.exe");
    if msiexec {
        if let Some(debut) = c.find('{') {
            let code = c.get(debut..debut + 38).unwrap_or_default();
            if est_guid(code) {
                return Desinstallation::Msi { code: code.to_uppercase() };
            }
        }
        return refus("commande Windows Installer sans code produit");
    }

    let (exe, arguments) = if let Some(reste) = c.strip_prefix('"') {
        match reste.split_once('"') {
            Some((exe, args)) => (exe.trim().to_string(), args.trim().to_string()),
            None => return refus("guillemets non fermés"),
        }
    } else {
        // Sans guillemets, un chemin peut contenir des espaces : on prend le **plus long** préfixe
        // qui finit par « .exe » et qui existe (un `C:\Program.exe` planté ne passe jamais devant
        // le vrai chemin). Si aucun n'existe, on refuse.
        let mut candidats = Vec::new();
        let mut depart = 0;
        while let Some(i) = minuscules[depart..].find(".exe") {
            let fin = depart + i + 4;
            if fin == c.len() || c[fin..].starts_with(' ') {
                candidats.push(fin);
            }
            depart = fin;
        }
        if candidats.is_empty() {
            return refus("pas d'exécutable dans la commande");
        }
        let simple = candidats.len() == 1 && !c[..candidats[0]].contains(['\\', '/']);
        let Some(&fin) = candidats.iter().rev().find(|&&f| simple || existe(Path::new(&c[..f]))) else {
            return refus("programme de désinstallation introuvable");
        };
        (c[..fin].trim().to_string(), c[fin..].trim().to_string())
    };

    if !exe.to_ascii_lowercase().ends_with(".exe") {
        return refus("la commande ne lance pas un programme .exe");
    }
    // Un interpréteur de scripts déclaré comme désinstallateur : Clean ne le lance pas lui-même,
    // les Paramètres de Windows le font si vous le décidez.
    let fichier = Path::new(&exe).file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if INTERPRETEURS.contains(&fichier.as_str()) {
        return refus("la commande passe par un interpréteur de scripts");
    }
    let chemin = PathBuf::from(&exe);
    let chemin = if chemin.components().count() == 1 {
        // `rundll32.exe …` : seulement un outil de Windows, jamais un programme cherché ailleurs.
        let systeme = systeme32(&exe);
        if !existe(&systeme) {
            return refus("programme de désinstallation introuvable");
        }
        systeme
    } else if chemin.is_absolute() {
        if !existe(&chemin) {
            return refus("programme de désinstallation introuvable");
        }
        // Aucun désinstallateur légitime ne vit à la racine d'un disque.
        if chemin.parent().is_none_or(|p| p.parent().is_none()) {
            return refus("exécutable à la racine d'un disque");
        }
        chemin
    } else {
        return refus("chemin relatif");
    };
    Desinstallation::Commande { exe: chemin, arguments }
}

// ---------------------------------------------------------------------------------------------
// Restes
// ---------------------------------------------------------------------------------------------

/// Noms trop généraux pour être le dossier d'un seul programme.
const NOMS_GENERAUX: [&str; 32] = [
    "common",
    "common files",
    "temp",
    "tmp",
    "cache",
    "caches",
    "update",
    "updater",
    "updates",
    "microsoft",
    "google",
    "programs",
    "packages",
    "data",
    "bin",
    "app",
    "apps",
    "local",
    "roaming",
    "locallow",
    "crashdumps",
    "logs",
    "log",
    "config",
    "settings",
    "windows",
    "downloads",
    "default",
    "user data",
    "plugins",
    "tools",
    "setup",
];

/// Le nom du programme sans numéro de version ni architecture : « Exemple 2.4.1 (x64) » → « Exemple ».
pub fn nom_sans_version(nom: &str) -> String {
    let mut mots: Vec<&str> = nom.split_whitespace().collect();
    while let Some(dernier) = mots.last() {
        let d = dernier.trim_matches(|c| c == '(' || c == ')').to_lowercase();
        let version = d.starts_with(|c: char| c.is_ascii_digit())
            || (d.starts_with('v') && d[1..].starts_with(|c: char| c.is_ascii_digit()));
        let architecture = matches!(d.as_str(), "x64" | "x86" | "64-bit" | "32-bit" | "arm64" | "-" | "–");
        if mots.len() > 1 && (version || architecture) {
            mots.pop();
        } else {
            break;
        }
    }
    mots.join(" ")
}

/// Le nom d'un éditeur sans sa forme juridique : « Éditeur, Inc. » → « éditeur ».
pub fn editeur_court(editeur: &str) -> String {
    let mut e = editeur.trim().to_lowercase();
    for suffixe in [
        " corporation",
        " corp.",
        " corp",
        " incorporated",
        ", inc.",
        ", inc",
        " inc.",
        " inc",
        " ltd.",
        " ltd",
        " limited",
        " gmbh",
        " s.a.s.",
        " sas",
        " s.a.",
        " sa",
        " llc",
        " co.",
        " b.v.",
        " bv",
        " ab",
        " oy",
        " srl",
        " s.r.l.",
        " ag",
    ] {
        if let Some(court) = e.strip_suffix(suffixe) {
            e = court.trim_end_matches([',', ' ']).to_string();
        }
    }
    e
}

fn nom_acceptable(nom: &str, editeur: Option<&str>) -> bool {
    let n = nom.trim().to_lowercase();
    n.chars().filter(|c| c.is_alphanumeric()).count() >= 3
        && !NOMS_GENERAUX.contains(&n.as_str())
        && editeur.is_none_or(|e| e.trim().to_lowercase() != n && editeur_court(e) != n)
        && !n.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
}

/// Motifs de fichiers et de dossiers qui signalent des données de l'utilisateur.
const DONNEES: [&str; 11] =
    [".db", ".sqlite", ".sqlite3", ".kdbx", "wallet.dat", ".pst", ".ost", "saved", "user data", "profiles", "backups"];

/// Vrai si un dossier contient des données (bases, coffres, sauvegardes, profils) : on regarde
/// au plus trois niveaux et 2 000 entrées, sans suivre les liens.
pub fn contient_des_donnees(dossier: &Path) -> bool {
    let mut a_voir = vec![(dossier.to_path_buf(), 0u32)];
    let mut vus = 0u32;
    while let Some((d, profondeur)) = a_voir.pop() {
        let Ok(lecture) = std::fs::read_dir(&d) else { continue };
        for e in lecture.flatten() {
            vus += 1;
            if vus > 2_000 {
                return false;
            }
            let nom = e.file_name().to_string_lossy().to_lowercase();
            let Ok(genre) = e.file_type() else { continue };
            if genre.is_symlink() {
                continue;
            }
            let motif = DONNEES.iter().any(|m| if m.starts_with('.') { nom.ends_with(m) } else { nom.starts_with(m) });
            if motif {
                return true;
            }
            if genre.is_dir() && profondeur < 3 {
                a_voir.push((e.path(), profondeur + 1));
            }
        }
    }
    false
}

/// Un reste trouvé après une désinstallation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reste {
    pub chemin: PathBuf,
    /// Vrai pour l'ancien `InstallLocation` exact, dans le profil : le seul coché d'office.
    pub installation: bool,
    /// Faux pour un reste dans `Program Files` ou `ProgramData` : montré, jamais déplacé.
    pub deplacable: bool,
    /// Vrai si le dossier contient des données (bases, coffres, sauvegardes) : jamais coché d'office.
    pub donnees: bool,
}

/// Où chercher, et ce qui empêche de proposer un dossier.
pub struct Recherche<'a> {
    /// `%APPDATA%`, `%LOCALAPPDATA%`, `%LOCALAPPDATA%\Programs`.
    pub bases: Vec<PathBuf>,
    /// `%ProgramFiles%`, `%ProgramFiles(x86)%`, `%ProgramData%` : en information seulement.
    pub bases_information: Vec<PathBuf>,
    /// Emplacements des programmes encore installés.
    pub autres_emplacements: &'a [PathBuf],
    /// Exécutables des programmes en cours.
    pub processus: &'a [PathBuf],
    /// Noms (sans version) et éditeurs des programmes encore installés : jamais un reste.
    pub autres_noms: &'a [String],
    pub interdits: &'a Interdits,
    pub existe: &'a dyn Fn(&Path) -> bool,
    pub donnees: &'a dyn Fn(&Path) -> bool,
}

/// Les restes d'un programme désinstallé : dossiers du profil au nom exact du programme, de son
/// dossier d'installation ou `<éditeur>\<nom>` ; jamais le dossier de l'éditeur entier.
pub fn restes(p: &Programme, r: &Recherche<'_>) -> Vec<Reste> {
    let editeur = p.editeur.as_deref();
    let autre = |n: &str| {
        let n = n.trim().to_lowercase();
        r.autres_noms.iter().any(|a| a.trim().to_lowercase() == n || editeur_court(a) == n)
    };
    let mut noms: Vec<PathBuf> = Vec::new();
    let mut ajouter = |n: PathBuf| {
        if !noms.contains(&n) {
            noms.push(n);
        }
    };
    for nom in [p.nom.clone(), nom_sans_version(&p.nom)] {
        if nom_acceptable(&nom, editeur) && !autre(&nom) {
            ajouter(PathBuf::from(&nom));
            if let Some(e) = editeur.filter(|e| nom_acceptable(e, None)) {
                ajouter(PathBuf::from(e).join(&nom));
                let court = editeur_court(e);
                // Le début du nom d'origine dont la minuscule est `court` (jamais un découpage par
                // longueur : `to_lowercase` change la taille de certains caractères).
                let origine = e.trim();
                let prefixe = (!court.is_empty() && court != origine.to_lowercase())
                    .then(|| {
                        origine.char_indices().map(|(i, _)| i).skip(1).find(|&i| origine[..i].to_lowercase() == court)
                    })
                    .flatten();
                if let Some(i) = prefixe {
                    ajouter(PathBuf::from(origine[..i].trim()).join(&nom));
                }
            }
        }
    }

    let utilise = |chemin: &Path| {
        r.autres_emplacements.iter().any(|a| chemins::est_dans(a, chemin) || chemins::est_dans(chemin, a))
            || r.processus.iter().any(|x| chemins::est_dans(x, chemin))
    };
    let mut trouves: Vec<Reste> = Vec::new();
    let mut garder = |chemin: PathBuf, installation: bool, deplacable: bool| {
        if !trouves.iter().any(|t| chemins::normaliser(&t.chemin) == chemins::normaliser(&chemin)) {
            let donnees = deplacable && (r.donnees)(&chemin);
            trouves.push(Reste { chemin, installation: installation && !donnees, deplacable, donnees });
        }
    };

    // L'ancien `InstallLocation` exact, s'il est resté : le seul coché d'office, et seulement s'il
    // est au moins un niveau sous une base du profil.
    if let Some(e) = p.emplacement.as_deref().filter(|e| (r.existe)(e) && !r.interdits.trop_large(e) && !utilise(e)) {
        let deplacable = r.bases.iter().any(|b| chemins::est_strictement_dans(e, b)) && r.interdits.verifier(e).is_ok();
        let information = r.bases_information.iter().any(|b| chemins::est_strictement_dans(e, b));
        if deplacable || information {
            garder(e.to_path_buf(), deplacable, deplacable);
        }
    }
    // Les dossiers au nom du programme : jamais cochés d'office.
    for base in &r.bases {
        for nom in &noms {
            let chemin = base.join(nom);
            if (r.existe)(&chemin) && !utilise(&chemin) && r.interdits.verifier(&chemin).is_ok() {
                garder(chemin, false, true);
            }
        }
    }
    for base in &r.bases_information {
        for nom in &noms {
            let chemin = base.join(nom);
            if (r.existe)(&chemin) && !utilise(&chemin) && !r.interdits.trop_large(&chemin) {
                garder(chemin, false, false);
            }
        }
    }
    trouves
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::registre::Valeur;

    fn cle(valeurs: &[(&str, Valeur)]) -> Cle {
        Cle { valeurs: valeurs.iter().map(|(n, v)| ((*n).to_string(), v.clone())).collect(), modifiee: 0 }
    }
    fn t(s: &str) -> Valeur {
        Valeur::Texte(s.into())
    }
    fn tout_existe(_: &Path) -> bool {
        true
    }
    fn rien_n_existe(_: &Path) -> bool {
        false
    }

    #[test]
    fn filtres_des_parametres() {
        let base = [("DisplayName", t("Exemple")), ("UninstallString", t(r#""C:\Prog\Exemple\unins000.exe""#))];
        assert!(depuis_cle(Origine::Machine, "Exemple", &cle(&base), &tout_existe).is_some());
        for de_trop in [
            ("SystemComponent", Valeur::Nombre(1)),
            ("ParentKeyName", t("Autre")),
            ("ReleaseType", t("Security Update")),
            ("ReleaseType", t("Hotfix")),
        ] {
            let mut v = base.to_vec();
            v.push(de_trop.clone());
            assert!(depuis_cle(Origine::Machine, "Exemple", &cle(&v), &tout_existe).is_none(), "{de_trop:?}");
        }
        assert!(depuis_cle(Origine::Machine, "X", &cle(&[("UninstallString", t("a.exe"))]), &tout_existe).is_none());
    }

    #[test]
    fn champs_et_dates() {
        let c = cle(&[
            ("DisplayName", t("Exemple 2.1")),
            ("Publisher", t("Éditeur")),
            ("DisplayVersion", t("2.1.0")),
            ("InstallDate", t("20261204")),
            ("InstallLocation", t(r#""C:\Prog\Exemple\""#)),
            ("EstimatedSize", Valeur::Nombre(2048)),
            ("UninstallString", t(r"C:\Prog\Exemple\uninstall.exe /x")),
        ]);
        let p = depuis_cle(Origine::Utilisateur, "Exemple", &c, &tout_existe).unwrap();
        assert_eq!(p.id, "hkcu:Exemple");
        assert_eq!(p.date.as_deref(), Some("2026-12-04"));
        assert!(!p.date_approximative);
        assert_eq!(p.emplacement, Some(PathBuf::from(r"C:\Prog\Exemple")));
        assert_eq!(p.taille_declaree, Some(2048 * 1024));
        assert!(!p.origine.pour_tous());
        assert_eq!(date_installation("2026-12-04").as_deref(), Some("2026-12-04"));
        assert_eq!(date_installation("04/12/2026").as_deref(), Some("2026-12-04"));
        assert_eq!(date_installation("2026"), None);
        assert_eq!(date_installation("99999999"), None);
    }

    #[test]
    fn decoupage() {
        let c = |s: &str| decouper(s, &tout_existe);
        assert_eq!(
            c(r#""C:\Program Files\Exemple\unins000.exe" /SILENT-NON"#),
            Desinstallation::Commande {
                exe: PathBuf::from(r"C:\Program Files\Exemple\unins000.exe"),
                arguments: "/SILENT-NON".into()
            }
        );
        // Sans guillemets, avec des espaces dans le chemin : le plus court préfixe qui existe.
        let existe = |p: &Path| p == Path::new(r"C:\Program Files\Mon Appli\uninst.exe");
        assert_eq!(
            decouper(r"C:\Program Files\Mon Appli\uninst.exe /x /y", &existe),
            Desinstallation::Commande {
                exe: PathBuf::from(r"C:\Program Files\Mon Appli\uninst.exe"),
                arguments: "/x /y".into()
            }
        );
        // `/I` (modifier) devient une désinstallation.
        assert_eq!(
            c("MsiExec.exe /I{12345678-90AB-CDEF-1234-567890ABCDEF}"),
            Desinstallation::Msi { code: "{12345678-90AB-CDEF-1234-567890ABCDEF}".into() }
        );
        assert!(matches!(c(r#""C:\Windows\System32\msiexec.exe" /X{1234}"#), Desinstallation::Parametres { .. }));
        assert!(
            matches!(c("steam://uninstall/123"), Desinstallation::Lanceur { ref lanceur, .. } if lanceur == "Steam")
        );
        assert!(
            matches!(c(r"rundll32.exe C:\x\y.dll,Desinstaller"), Desinstallation::Commande { ref exe, .. } if exe.ends_with(r"System32\rundll32.exe"))
        );
        for refuse in [
            "",
            r#""C:\Exemple\unins.exe"#,
            r"C:\Exemple\desinstaller.bat",
            r"C:\Exemple\setup.msi",
            r"..\unins.exe /x",
            "http://exemple.invalid/unins.exe",
            "cmd /c del C:\\",
            // Interpréteurs de scripts déclarés : jamais lancés par Clean.
            r"cmd.exe /c C:\Exemple\desinstaller.bat",
            r"powershell.exe -File C:\Exemple\retirer.ps1",
            r#""C:\Windows\System32\mshta.exe" C:\Exemple\retirer.hta"#,
            // Une adresse de lanceur qui ajouterait un argument au Shell.
            "steam://uninstall/123 --autre",
            "steam://uninstall/123,\"x\"",
        ] {
            assert!(matches!(c(refuse), Desinstallation::Parametres { .. }), "{refuse}");
        }
        assert!(matches!(decouper(r"C:\Absent\unins.exe", &rien_n_existe), Desinstallation::Parametres { .. }));
        // Un `C:\Program.exe` planté ne passe jamais devant le vrai chemin ; seul, il est refusé.
        let piege = |p: &Path| p == Path::new(r"C:\Program.exe") || p == Path::new(r"C:\Program Files\A\u.exe");
        assert!(
            matches!(decouper(r"C:\Program Files\A\u.exe /x", &piege), Desinstallation::Commande { ref exe, .. } if exe == Path::new(r"C:\Program Files\A\u.exe"))
        );
        let seul_piege = |p: &Path| p == Path::new(r"C:\Program.exe");
        assert!(matches!(decouper(r"C:\Program Files\A\u.exe /x", &seul_piege), Desinstallation::Parametres { .. }));
        assert!(matches!(c(r#""C:\unins.exe" /x"#), Desinstallation::Parametres { .. }));
        // Un caractère dont la minuscule change de longueur (« İ ») ne décale pas le découpage.
        let turc = |p: &Path| p == Path::new(r"C:\Users\İsmail\AppData\Local\Programs\A\u.exe");
        assert!(matches!(
            decouper(r"C:\Users\İsmail\AppData\Local\Programs\A\u.exe /x", &turc),
            Desinstallation::Commande { ref arguments, .. } if arguments == "/x"
        ));
        // Jamais de `cmd /c` ajouté, jamais d'argument ajouté.
        if let Desinstallation::Commande { arguments, .. } = c(r#""C:\Exemple\u.exe""#) {
            assert!(arguments.is_empty());
        }
    }

    #[test]
    fn msi_par_la_cle() {
        let c = cle(&[
            ("DisplayName", t("Exemple")),
            ("WindowsInstaller", Valeur::Nombre(1)),
            ("UninstallString", t("MsiExec.exe /I{12345678-90AB-CDEF-1234-567890ABCDEF}")),
        ]);
        let p = depuis_cle(Origine::Machine, "{12345678-90ab-cdef-1234-567890abcdef}", &c, &tout_existe).unwrap();
        assert_eq!(p.desinstallation, Desinstallation::Msi { code: "{12345678-90AB-CDEF-1234-567890ABCDEF}".into() });
    }

    #[test]
    fn protections() {
        assert_eq!(protection("Clean", None), Some(Protection::NecessaireAClean));
        assert_eq!(protection("Microsoft Edge WebView2 Runtime", None), Some(Protection::NecessaireAClean));
        assert_eq!(protection("Microsoft Visual C++ 2015-2022 Redistributable (x64)", None), Some(Protection::Partage));
        assert_eq!(protection("Pilote graphique", Some("Intel Corporation")), Some(Protection::Partage));
        assert_eq!(protection("Éditeur de texte", Some("Éditeur")), None);
        let c = cle(&[
            ("DisplayName", t("Exemple")),
            ("NoRemove", Valeur::Nombre(1)),
            ("UninstallString", t(r"C:\a\u.exe")),
        ]);
        assert_eq!(
            depuis_cle(Origine::Machine, "E", &c, &tout_existe).unwrap().protection,
            Some(Protection::BloqueeParLEditeur)
        );
    }

    #[test]
    fn doublons_de_cles() {
        let c =
            |u: &str| cle(&[("DisplayName", t("Exemple")), ("DisplayVersion", t("1.0")), ("UninstallString", t(u))]);
        let a = depuis_cle(Origine::Machine, "A", &c(r"C:\a\u.exe"), &tout_existe).unwrap();
        let b = depuis_cle(Origine::Machine32, "A", &c(r"C:\a\u.exe"), &tout_existe).unwrap();
        assert_eq!(dedoublonner(vec![a.clone(), b]).len(), 1, "même commande : une seule ligne");
        // Une clé de HKCU au même nom mais à la commande différente ne masque jamais celle de HKLM.
        let piege = depuis_cle(Origine::Utilisateur, "A", &c(r"C:\b\autre.exe"), &tout_existe).unwrap();
        assert_eq!(dedoublonner(vec![piege, a]).len(), 2);
    }

    #[test]
    fn noms_sans_version() {
        assert_eq!(nom_sans_version("Exemple 2.4.1 (x64)"), "Exemple");
        assert_eq!(nom_sans_version("Exemple v3"), "Exemple");
        assert_eq!(nom_sans_version("7-Zip 24.09"), "7-Zip");
        assert_eq!(nom_sans_version("2048"), "2048");
        assert!(!nom_acceptable("Updater", None));
        assert!(!nom_acceptable("Éditeur", Some("Éditeur")));
        assert!(!nom_acceptable("Éditeur", Some("Éditeur, Inc.")));
        assert_eq!(editeur_court("Exemple Software GmbH"), "exemple software");
        assert!(!nom_acceptable("ab", None));
        assert!(nom_acceptable("Exemple", Some("Éditeur")));
    }

    fn programme(nom: &str, editeur: Option<&str>, emplacement: Option<&str>) -> Programme {
        Programme {
            id: "hkcu:x".into(),
            origine: Origine::Utilisateur,
            cle: "x".into(),
            nom: nom.into(),
            editeur: editeur.map(String::from),
            version: None,
            date: None,
            date_approximative: true,
            emplacement: emplacement.map(PathBuf::from),
            taille_declaree: None,
            dossier_donnees: None,
            dossier_paquet: None,
            desinstallation: Desinstallation::Parametres { raison: String::new() },
            protection: None,
            lanceur: None,
            display_icon: None,
        }
    }

    #[test]
    fn restes_sur_arborescence_factice() {
        let racine = std::env::temp_dir().join(format!("clean-essai-restes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&racine);
        let roaming = racine.join("Roaming");
        let local = racine.join("Local");
        let programs = local.join("Programs");
        let pf = racine.join("ProgramFiles");
        for d in [
            roaming.join(r"Éditeur\Exemple"),
            roaming.join(r"Éditeur\Autre programme"),
            local.join("Exemple"),
            programs.join("Exemple"),
            pf.join("Exemple"),
            local.join("Partage"),
            local.join(r"Partage\Encore installé"),
        ] {
            std::fs::create_dir_all(&d).unwrap();
        }
        std::fs::create_dir_all(local.join(r"Exemple\Saved")).unwrap();
        std::fs::create_dir_all(roaming.join("Python")).unwrap();
        let autres = [local.join(r"Partage\Encore installé")];
        let autres_noms = ["Python 3.11".to_string(), "Python".to_string()];
        let interdits = Interdits::default();
        let existe = |p: &Path| p.is_dir();
        let r = Recherche {
            bases: vec![roaming.clone(), local.clone(), programs.clone()],
            bases_information: vec![pf.clone()],
            autres_emplacements: &autres,
            processus: &[],
            autres_noms: &autres_noms,
            interdits: &interdits,
            existe: &existe,
            donnees: &contient_des_donnees,
        };
        let p = programme("Exemple 1.2", Some("Éditeur"), Some(programs.join("Exemple").to_str().unwrap()));
        let trouves = restes(&p, &r);
        let chemins: Vec<&Path> = trouves.iter().map(|t| t.chemin.as_path()).collect();
        assert!(chemins.contains(&programs.join("Exemple").as_path()));
        assert!(chemins.contains(&local.join("Exemple").as_path()));
        assert!(chemins.contains(&roaming.join(r"Éditeur\Exemple").as_path()));
        assert!(!chemins.contains(&roaming.join("Éditeur").as_path()), "jamais le dossier de l'éditeur entier");
        assert!(!chemins.iter().any(|c| c.ends_with("Autre programme")));
        let installe = trouves.iter().find(|t| t.chemin == programs.join("Exemple")).unwrap();
        assert!(installe.installation && installe.deplacable);
        let reglages = trouves.iter().find(|t| t.chemin == local.join("Exemple")).unwrap();
        assert!(!reglages.installation && reglages.donnees, "dossier Saved : contient vos données");
        let nomme = trouves.iter().find(|t| t.chemin == roaming.join(r"Éditeur\Exemple")).unwrap();
        assert!(!nomme.installation, "un dossier trouvé par son nom n'est jamais coché d'office");
        // « Python 3.12 » ne propose pas le dossier « Python » d'un autre programme installé.
        let py = programme("Python 3.12 (64-bit)", Some("Python Software Foundation"), None);
        assert!(restes(&py, &r).is_empty());
        let pf_reste = trouves.iter().find(|t| t.chemin == pf.join("Exemple")).unwrap();
        assert!(!pf_reste.deplacable, "Program Files : montré, jamais déplacé");

        // Un dossier qui contient un programme encore installé n'est jamais proposé.
        let p2 = programme("Partage", None, None);
        assert!(restes(&p2, &r).is_empty());
        // Un programme en cours non plus.
        let en_cours = [local.join(r"Exemple\exemple.exe")];
        let r2 = Recherche { processus: &en_cours, ..r };
        assert!(!restes(&p, &r2).iter().any(|t| t.chemin == local.join("Exemple")));
        let _ = std::fs::remove_dir_all(&racine);
    }

    #[test]
    fn lecture_reelle_en_lecture_seule() {
        let liste = lire_registre();
        assert!(!liste.is_empty());
        let ids: HashSet<&str> = liste.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids.len(), liste.len(), "identifiants uniques");
    }

    #[test]
    fn store_lu_en_lecture_seule() {
        // Lit les paquets de l'utilisateur par PackageManager, sans rien retirer.
        let store = lire_store().unwrap();
        for p in &store {
            assert!(p.id.starts_with("msix:") && matches!(p.desinstallation, Desinstallation::Store { .. }));
            assert!(p.emplacement.is_none(), "le dossier WindowsApps n'est jamais un reste");
            assert!(p.dossier_paquet.as_deref().is_none_or(Path::is_absolute), "un chemin entier, ou rien");
        }
        if let Some(a) = store.iter().find(|p| p.cle.starts_with("Microsoft.DesktopAppInstaller_")) {
            assert_eq!(a.protection, Some(Protection::NecessaireAClean), "App Installer porte winget");
        }
        let (tous, erreur) = lire();
        assert_eq!(erreur, None);
        assert!(tous.len() >= store.len());
    }

    #[test]
    fn commandes_et_refus() {
        let mut p = programme("Exemple", None, None);
        p.desinstallation = Desinstallation::Msi { code: "{12345678-1234-1234-1234-123456789ABC}".into() };
        let (exe, arguments) = commande_de(&p).unwrap().unwrap();
        assert!(exe.ends_with(r"System32\msiexec.exe"));
        assert_eq!(arguments, "/x {12345678-1234-1234-1234-123456789ABC}");
        p.desinstallation = Desinstallation::Msi { code: "{x} & calc".into() };
        assert!(commande_de(&p).is_err(), "un code produit est revérifié avant d'être lancé");
        p.desinstallation = Desinstallation::Commande { exe: PathBuf::from(r"C:\a\u.exe"), arguments: "/S".into() };
        assert!(commande_de(&p).is_ok());
        for protection in [Protection::NecessaireAClean, Protection::BloqueeParLEditeur, Protection::PartieDeWindows] {
            p.protection = Some(protection);
            assert!(commande_de(&p).is_err(), "{protection:?}");
        }
        p.protection = Some(Protection::Partage);
        assert!(commande_de(&p).is_ok(), "partagé : une case de plus dans la fenêtre, pas un refus");
        p.protection = None;
        p.desinstallation = Desinstallation::Parametres { raison: "x".into() };
        assert!(commande_de(&p).is_err());
        assert_eq!(sens_du_code(1605), Some("ce programme n'était déjà plus installé"));
        assert_eq!(sens_du_code(42), None);
    }
}
