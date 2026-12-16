//! Mises à jour des logiciels par winget (spec 012, ADR 0006).
//!
//! Clean ne contient aucun code réseau : il lance `winget list --upgrade-available`, au clic seulement, et analyse
//! son tableau. winget 1.29 n'a pas de sortie JSON, et ses en-têtes changent avec sa langue :
//! l'analyse se fait donc **par la position des colonnes**, repérée grâce à la ligne de tirets, et
//! comptée en cellules d'affichage. Une ligne qui ne tombe pas juste est écartée et comptée,
//! jamais devinée : une colonne mal lue ne doit jamais mener à une mauvaise mise à jour.
//!
//! Garde-fous :
//! - l'identifiant et la source d'une mise à jour viennent du tableau analysé ici et sont
//!   vérifiés ([`verifier_id`], [`verifier_source`]) avant de construire une commande ;
//! - les conditions des sources et les licences ne sont acceptées que si l'appelant le demande,
//!   c'est-à-dire après une case cochée par l'utilisateur ;
//! - jamais `--force`, jamais `--silent` : winget garde le mode de chaque installateur.

use std::io;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::Serialize;

use crate::commande::{self, Sortie};

/// Attente maximale d'une recherche.
pub const DELAI_RECHERCHE: Duration = Duration::from_secs(180);
/// Attente maximale d'une mise à jour (un gros installateur peut être long).
pub const DELAI_MISE_A_JOUR: Duration = Duration::from_secs(30 * 60);
/// Version minimale de winget : `--disable-interactivity` et les codes d'erreur actuels.
pub const VERSION_MINIMALE: (u32, u32) = (1, 6);

/// Page d'App Installer (qui fournit winget) dans le Microsoft Store.
pub const PAGE_APP_INSTALLER: &str = "ms-windows-store://pdp/?productid=9NBLGGH4NNS1";

const SOURCES_A_ACCEPTER: u32 = 0x8A15_0046;
const AUCUNE_APPLI: u32 = 0x8A15_0014;

/// Une mise à jour proposée par winget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MiseAJour {
    /// Nom affiché par winget, sans le « … » de troncature.
    pub nom: String,
    /// Vrai si winget a tronqué le nom (le service le complète par celui du programme installé).
    pub nom_tronque: bool,
    pub id: String,
    pub version: String,
    pub disponible: String,
    /// Source de winget (`winget`, `msstore`…) ; vide si le tableau n'a pas de colonne Source.
    pub source: String,
    /// Dans le second tableau de winget (« require explicit targeting » : épinglé, ou mis à jour
    /// seulement sur demande) : jamais coché d'office.
    pub explicite: bool,
}

/// Le programme installé qu'une mise à jour de winget concerne : même nom (même début quand winget
/// l'a tronqué), et même version quand plusieurs portent ce nom (x86 et x64).
pub fn programme_installe<'a>(
    programmes: &'a [crate::programmes::Programme],
    m: &MiseAJour,
) -> Option<&'a crate::programmes::Programme> {
    let nom = m.nom.trim().to_lowercase();
    if nom.is_empty() {
        return None;
    }
    let candidats: Vec<&crate::programmes::Programme> = programmes
        .iter()
        .filter(|p| {
            let n = p.nom.trim().to_lowercase();
            if m.nom_tronque { n.starts_with(&nom) } else { n == nom }
        })
        .collect();
    candidats.iter().find(|p| p.version.as_deref() == Some(m.version.as_str())).or(candidats.first()).copied()
}

/// Le résultat d'une recherche.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Analyse {
    pub mises_a_jour: Vec<MiseAJour>,
    /// Lignes du tableau écartées parce qu'elles ne tombaient pas juste.
    pub illisibles: usize,
    /// Paquets dont winget ne connaît pas la version installée (non proposés).
    pub versions_inconnues: Option<u32>,
    /// Un tableau était là (ligne de tirets) mais ses colonnes ne se retrouvent pas : rien n'est
    /// proposé, et l'écran le dit au lieu de dire « à jour ».
    pub illisible: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ErreurLogiciels {
    #[error("winget est absent de ce PC")]
    WingetAbsent,
    #[error("winget {0} est trop ancien : il faut la version 1.6 ou plus")]
    WingetTropAncien(String),
    #[error("les sources de winget demandent d'accepter leurs conditions")]
    ConditionsSources,
    #[error("winget ne répond pas")]
    Delai,
    #[error("recherche annulée")]
    Annulee,
    #[error("{0}")]
    Refus(String),
    #[error("winget a échoué : {0}")]
    Echec(String),
}

// ---------------------------------------------------------------------------------------------
// Analyse du tableau
// ---------------------------------------------------------------------------------------------

/// Largeur d'un caractère en cellules de console, comme winget la compte (largeur est-asiatique :
/// « large » et « pleine chasse » valent deux cellules, les marques combinantes zéro).
pub fn largeur(c: char) -> usize {
    let u = c as u32;
    if matches!(u, 0x0300..=0x036F | 0x200B..=0x200F | 0x20D0..=0x20FF | 0xFE00..=0xFE0F) {
        return 0;
    }
    let large = matches!(u,
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1F64F
        | 0x1F900..=0x1F9FF
        | 0x20000..=0x3FFFD);
    if large { 2 } else { 1 }
}

/// Retire les séquences d'échappement de la console (couleurs, effacements).
fn sans_echappements(ligne: &str) -> String {
    let mut sortie = String::with_capacity(ligne.len());
    let mut car = ligne.chars().peekable();
    while let Some(c) = car.next() {
        if c != '\u{1b}' {
            sortie.push(c);
            continue;
        }
        match car.peek() {
            Some('[') => {
                car.next();
                for d in car.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&d) {
                        break;
                    }
                }
            }
            Some(']') => {
                car.next();
                while let Some(d) = car.next() {
                    if d == '\u{7}' || (d == '\u{1b}' && car.peek() == Some(&'\\')) {
                        if d == '\u{1b}' {
                            car.next();
                        }
                        break;
                    }
                }
            }
            _ => {
                car.next();
            }
        }
    }
    sortie
}

/// Les lignes telles que la console les montrerait : ce qui suit le dernier retour chariot
/// (les barres de progression et la toupie réécrivent la même ligne), sans échappements.
fn lignes_affichees(texte: &str) -> Vec<String> {
    texte
        .split('\n')
        .map(|l| {
            let l = l.strip_suffix('\r').unwrap_or(l);
            let visible = l.rsplit('\r').next().unwrap_or(l);
            sans_echappements(visible).trim_end().to_string()
        })
        .collect()
}

/// Chaque caractère avec la cellule où il commence.
fn cellules(ligne: &str) -> Vec<(usize, char)> {
    let mut position = 0;
    ligne
        .chars()
        .map(|c| {
            let p = position;
            position += largeur(c);
            (p, c)
        })
        .collect()
}

fn largeur_ligne(cellules: &[(usize, char)]) -> usize {
    cellules.last().map_or(0, |&(p, c)| p + largeur(c))
}

fn est_ligne_de_tirets(ligne: &str) -> bool {
    let t = ligne.trim();
    t.len() >= 10 && t.chars().all(|c| c == '-' || c == '─')
}

/// Vrai si une valeur commence exactement à la cellule `p` de la ligne (caractère visible, espace
/// juste avant).
fn valeur_commence_a(ligne: &str, p: usize) -> bool {
    let cel = cellules(ligne);
    let Some(i) = cel.iter().position(|&(q, _)| q == p) else { return false };
    !cel[i].1.is_whitespace() && i > 0 && cel[i - 1].1.is_whitespace()
}

/// Début (en cellules) de chaque mot de l'en-tête : un caractère visible précédé d'une espace.
fn debuts_colonnes(entete: &str) -> Vec<usize> {
    let mut debuts = Vec::new();
    let mut avant_espace = true;
    for (p, c) in cellules(entete) {
        let espace = c.is_whitespace();
        if !espace && avant_espace {
            debuts.push(p);
        }
        avant_espace = espace;
    }
    debuts
}

/// Le texte entre deux cellules, sans espaces autour ; `None` si la colonne ne commence pas juste
/// (pas d'espace juste avant, ou un caractère large à cheval sur la limite).
fn champ(cellules: &[(usize, char)], debut: usize, fin: Option<usize>) -> Option<String> {
    if debut > 0 {
        let avant = cellules.iter().rev().find(|&&(p, _)| p < debut)?;
        if !avant.1.is_whitespace() || avant.0 + largeur(avant.1) > debut {
            return None;
        }
    }
    let texte: String =
        cellules.iter().filter(|&&(p, _)| p >= debut && fin.is_none_or(|f| p < f)).map(|&(_, c)| c).collect();
    Some(texte.trim().to_string())
}

fn ligne_vers_mise_a_jour(ligne: &str, debuts: &[usize]) -> Option<MiseAJour> {
    let cel = cellules(ligne);
    let mut champs = Vec::with_capacity(debuts.len());
    for (i, &d) in debuts.iter().enumerate() {
        champs.push(champ(&cel, d, debuts.get(i + 1).copied())?);
    }
    let (nom, id, version, disponible) = (&champs[0], &champs[1], &champs[2], &champs[3]);
    let source = champs.get(4).cloned().unwrap_or_default();
    if nom.is_empty() || version.is_empty() || disponible.is_empty() || disponible.contains(char::is_whitespace) {
        return None;
    }
    if verifier_id(id).is_err() || (!source.is_empty() && verifier_source(&source).is_err()) {
        return None;
    }
    let (nom, nom_tronque) = match nom.strip_suffix('…') {
        Some(n) => (n.trim_end().to_string(), true),
        None => (nom.clone(), false),
    };
    Some(MiseAJour {
        nom,
        nom_tronque,
        id: id.clone(),
        version: version.clone(),
        disponible: disponible.clone(),
        source,
        explicite: false,
    })
}

/// Premier nombre d'une ligne (« 3 paquets… », « 3 package(s)… »).
fn premier_nombre(ligne: &str) -> Option<u32> {
    let chiffres: String = ligne.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    chiffres.parse().ok()
}

/// Analyse la sortie de `winget list --upgrade-available`, quelle que soit la langue de winget.
pub fn analyser(texte: &str) -> Analyse {
    let lignes = lignes_affichees(texte);
    let mut analyse = Analyse::default();
    let mut tables = 0;
    let mut i = 0;
    while i < lignes.len() {
        let ligne = &lignes[i];
        if ligne.contains("--include-unknown") {
            analyse.versions_inconnues = premier_nombre(ligne);
        }
        if !est_ligne_de_tirets(ligne) || i == 0 {
            i += 1;
            continue;
        }
        let mots = debuts_colonnes(&lignes[i - 1]);
        i += 1;
        let Some(&derniere) = mots.last() else {
            analyse.illisible = true;
            continue;
        };
        let premiere = i;
        while i < lignes.len() {
            let ligne = &lignes[i];
            if ligne.trim().is_empty() || ligne.contains("--include-") || est_ligne_de_tirets(ligne) {
                break;
            }
            // Une vraie ligne atteint toujours la dernière colonne ; plus courte, c'est le pied.
            if largeur_ligne(&cellules(ligne)) <= derniere {
                break;
            }
            i += 1;
        }
        let rangees = &lignes[premiere..i];
        tables += 1;
        // Une colonne commence là où l'en-tête a un mot **et** où une valeur au moins commence
        // juste là : le second mot d'un en-tête comme « Version disponible » n'en est pas une.
        let debuts: Vec<usize> =
            mots.into_iter().filter(|&p| p == 0 || rangees.iter().any(|r| valeur_commence_a(r, p))).collect();
        if !(4..=5).contains(&debuts.len()) {
            analyse.illisible = !rangees.is_empty();
            continue;
        }
        for ligne in rangees {
            match ligne_vers_mise_a_jour(ligne, &debuts) {
                Some(m) => analyse.mises_a_jour.push(MiseAJour { explicite: tables > 1, ..m }),
                None => analyse.illisibles += 1,
            }
        }
    }
    analyse.illisible &= analyse.mises_a_jour.is_empty();
    analyse
}

// ---------------------------------------------------------------------------------------------
// Commandes
// ---------------------------------------------------------------------------------------------

/// Un identifiant winget : lettres, chiffres, `.`, `-`, `_`, `+`, sans « … » de troncature.
pub fn verifier_id(id: &str) -> Result<(), ErreurLogiciels> {
    let permis = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '+');
    if id.is_empty() || id.len() > 128 || !id.chars().all(permis) || id.starts_with('-') {
        return Err(ErreurLogiciels::Refus(format!("identifiant winget refusé : {id}")));
    }
    Ok(())
}

/// Un nom de source winget : lettres, chiffres, `.`, `-`, `_`.
pub fn verifier_source(source: &str) -> Result<(), ErreurLogiciels> {
    let permis = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
    if source.is_empty() || source.len() > 64 || !source.chars().all(permis) || source.starts_with('-') {
        return Err(ErreurLogiciels::Refus(format!("source winget refusée : {source}")));
    }
    Ok(())
}

/// Arguments de la recherche. `accepter_sources` seulement après la case cochée par l'utilisateur.
pub fn arguments_recherche(accepter_sources: bool) -> Vec<String> {
    let mut a: Vec<String> = ["list", "--upgrade-available", "--disable-interactivity"].map(String::from).to_vec();
    if accepter_sources {
        a.push("--accept-source-agreements".into());
    }
    a
}

/// Arguments de la mise à jour d'un paquet. `accepter_licences` seulement après la case cochée.
pub fn arguments_mise_a_jour(m: &MiseAJour, accepter_licences: bool) -> Result<Vec<String>, ErreurLogiciels> {
    verifier_id(&m.id)?;
    let mut a: Vec<String> = vec!["upgrade".into(), "--id".into(), m.id.clone(), "--exact".into()];
    if !m.source.is_empty() {
        verifier_source(&m.source)?;
        a.extend(["--source".into(), m.source.clone()]);
    }
    a.push("--disable-interactivity".into());
    if accepter_licences {
        a.push("--accept-package-agreements".into());
    }
    Ok(a)
}

/// Vrai pour une mise à jour à cocher soi-même : pilote, VPN ou runtime (Visual C++, .NET, Java),
/// dont d'autres programmes ou la connexion dépendent.
pub fn a_cocher_soi_meme(m: &MiseAJour) -> bool {
    let texte = format!("{} {}", m.nom, m.id).to_lowercase();
    [
        "driver",
        "pilote",
        "vpn",
        "wireguard",
        "openvpn",
        "runtime",
        "redistributable",
        "vcredist",
        "visual c++",
        ".net",
        "dotnet",
        "java",
        "jdk",
        "jre",
        "openjdk",
    ]
    .iter()
    .any(|mot| texte.contains(mot))
}

/// Identifiants winget qui passent en dernier : App Installer (qui porte winget) et Clean.
pub const EN_DERNIER: [&str; 2] = ["Microsoft.AppInstaller", "gharel.Clean"];

/// L'ordre de la file : celui de la liste, App Installer et Clean à la fin.
pub fn ordonner(mut file: Vec<MiseAJour>) -> Vec<MiseAJour> {
    file.sort_by_key(|m| EN_DERNIER.iter().any(|d| d.eq_ignore_ascii_case(&m.id)));
    file
}

/// Raison en français des codes de winget les plus courants.
pub fn raison(code: u32) -> Option<&'static str> {
    Some(match code {
        0x8A15_0101 | 0x8A15_0111 | 0x8A15_0103 => "le programme est ouvert : fermez-le puis réessayez",
        0x8A15_010C => "annulé dans l'installateur ou à l'invite de Windows",
        0x8A15_0077 => "authentification annulée",
        0x8A15_0109 | 0x8A15_010A => "redémarrez le PC pour terminer",
        0x8A15_010B => "l'installateur redémarre le PC",
        0x8A15_002B | 0x8A15_004F => "plus de mise à jour applicable",
        0x8A15_0107 => "pas de connexion réseau",
        0x8A15_0105 => "disque plein",
        0x8A15_0041 => "la licence du programme n'a pas été acceptée",
        0x8A15_0046 => "les conditions des sources de winget n'ont pas été acceptées",
        0x8A15_010F | 0x8A15_003A => "bloqué par une stratégie de l'organisation",
        0x8A15_0068 => "version épinglée dans winget : rien n'est changé",
        0x8A15_0102 => "une autre installation est en cours",
        0x8A15_0056 => "l'installateur refuse d'être lancé avec les droits administrateur",
        // Paquets MSIX avec un service (spec 025) : Windows exige l'administrateur pour eux.
        0x8007_3D28 => {
            "droits administrateur requis : mettez-le à jour depuis le Microsoft Store, ou lancez Clean en administrateur"
        }
        0x8007_3D02 => "le programme est ouvert : fermez-le puis réessayez",
        _ => return None,
    })
}

/// Vrai si le code signifie que l'installation est faite mais demande un redémarrage. Pas
/// `0x8A15010B` (l'installateur redémarre le PC lui-même) : celui-là est un échec qui arrête la
/// file, pour ne pas lancer un installateur pendant que Windows s'éteint.
pub fn redemarrage_necessaire(code: u32) -> bool {
    matches!(code, 0x8A15_0109 | 0x8A15_010A)
}

/// L'issue d'une mise à jour d'après le code de sortie de winget (`None` : arrêté sans code).
pub fn issue(code: Option<u32>) -> Issue {
    match code {
        Some(0) => Issue::Faite,
        Some(c) if redemarrage_necessaire(c) => Issue::RedemarrageNecessaire,
        Some(c) => Issue::Echec { code: Some(c), message: message_echec(c) },
        None => Issue::Echec { code: None, message: "winget s'est arrêté".into() },
    }
}

/// Message d'échec : la raison connue, sinon le code brut.
pub fn message_echec(code: u32) -> String {
    raison(code).map_or_else(|| format!("winget a renvoyé 0x{code:08X}"), str::to_string)
}

/// Lit `v1.29.380` (sortie de `winget --version`).
pub fn version(texte: &str) -> Option<(u32, u32, u32)> {
    let t = texte.trim().trim_start_matches('v');
    let mut parties = t.split(['.', '-']).map(|p| p.parse::<u32>().ok());
    Some((parties.next()??, parties.next()??, parties.next().flatten().unwrap_or(0)))
}

// ---------------------------------------------------------------------------------------------
// Lancement
// ---------------------------------------------------------------------------------------------

/// winget : l'alias d'exécution d'App Installer, sinon le `PATH`.
pub fn winget_exe() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join(r"Microsoft\WindowsApps\winget.exe"))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("winget.exe"))
}

fn lancer(arguments: &[String], delai: Duration, annule: &AtomicBool) -> Result<Sortie, ErreurLogiciels> {
    commande::executer(&winget_exe(), arguments, delai, annule).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => ErreurLogiciels::WingetAbsent,
        io::ErrorKind::TimedOut => ErreurLogiciels::Delai,
        io::ErrorKind::Interrupted => ErreurLogiciels::Annulee,
        _ => ErreurLogiciels::Echec(e.to_string()),
    })
}

/// Vérifie que winget est là et assez récent ; rend sa version.
pub fn verifier_winget(annule: &AtomicBool) -> Result<String, ErreurLogiciels> {
    let sortie = lancer(&["--version".into()], Duration::from_secs(20), annule)?;
    let texte = commande::texte(&sortie.sortie).trim().to_string();
    match version(&texte) {
        Some((a, b, _)) if (a, b) >= VERSION_MINIMALE => Ok(texte),
        Some(_) => Err(ErreurLogiciels::WingetTropAncien(texte)),
        None => Err(ErreurLogiciels::WingetAbsent),
    }
}

/// Interprète la sortie d'une recherche.
pub fn lire_recherche(sortie: &Sortie) -> Result<Analyse, ErreurLogiciels> {
    let texte = commande::texte(&sortie.sortie);
    let analyse = analyser(&texte);
    match sortie.hresult() {
        Some(0) => Ok(analyse),
        Some(SOURCES_A_ACCEPTER) => Err(ErreurLogiciels::ConditionsSources),
        Some(AUCUNE_APPLI) => Ok(Analyse::default()),
        // Certaines versions rendent un code non nul quand une source échoue alors que le
        // tableau des autres est complet : on garde le tableau s'il a été lu.
        Some(_) if !analyse.mises_a_jour.is_empty() => Ok(analyse),
        Some(code) => Err(ErreurLogiciels::Echec(message_echec(code))),
        None => Err(ErreurLogiciels::Annulee),
    }
}

/// Cherche les mises à jour (au clic seulement : ADR 0006).
pub fn chercher(accepter_sources: bool, annule: &AtomicBool) -> Result<Analyse, ErreurLogiciels> {
    verifier_winget(annule)?;
    let sortie = lancer(&arguments_recherche(accepter_sources), DELAI_RECHERCHE, annule)?;
    lire_recherche(&sortie)
}

/// Issue d'une mise à jour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "etat", rename_all = "kebab-case")]
pub enum Issue {
    Faite,
    RedemarrageNecessaire,
    Echec { code: Option<u32>, message: String },
}

/// Met à jour un paquet ; attend la fin de l'installateur (jamais interrompu, sauf délai dépassé).
pub fn mettre_a_jour(m: &MiseAJour, accepter_licences: bool) -> Issue {
    let arguments = match arguments_mise_a_jour(m, accepter_licences) {
        Ok(a) => a,
        Err(e) => return Issue::Echec { code: None, message: e.to_string() },
    };
    let jamais = AtomicBool::new(false);
    match lancer(&arguments, DELAI_MISE_A_JOUR, &jamais) {
        Ok(s) => issue(s.hresult()),
        Err(e) => Issue::Echec { code: None, message: e.to_string() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec 018 : l'icône d'un logiciel de winget vient du programme installé de même nom.
    #[test]
    fn programme_installe_par_nom_puis_version() {
        use crate::programmes::{Desinstallation, Origine, Programme};
        let p = |id: &str, nom: &str, version: &str| Programme {
            id: id.into(),
            origine: Origine::Machine,
            cle: id.into(),
            nom: nom.into(),
            editeur: None,
            version: Some(version.into()),
            date: None,
            date_approximative: false,
            emplacement: None,
            taille_declaree: None,
            dossier_donnees: None,
            dossier_paquet: None,
            desinstallation: Desinstallation::Parametres { raison: String::new() },
            protection: None,
            lanceur: None,
            display_icon: None,
        };
        let programmes = [
            p("a", "Exemple Runtime (x86)", "2.0"),
            p("b", "Exemple Runtime (x64)", "2.1"),
            p("c", "Éditeur de texte", "8.6"),
        ];
        let m = |nom: &str, tronque: bool, version: &str| MiseAJour {
            nom: nom.into(),
            nom_tronque: tronque,
            id: "Exemple.X".into(),
            version: version.into(),
            disponible: "9".into(),
            source: "winget".into(),
            explicite: false,
        };
        let id = |m: &MiseAJour| programme_installe(&programmes, m).map(|p| p.id.as_str());
        assert_eq!(id(&m("éditeur de texte", false, "8.6")), Some("c"));
        assert_eq!(id(&m("Exemple Runtime", true, "2.1")), Some("b"), "tronqué : départagé par la version");
        assert_eq!(id(&m("Exemple Runtime", true, "1.0")), Some("a"), "sans version égale : le premier");
        assert_eq!(id(&m("Exemple Runtime", false, "2.1")), None, "non tronqué : le nom entier");
        assert_eq!(id(&m("  ", true, "1")), None);
    }

    #[test]
    fn cases_et_file() {
        let m = |nom: &str, id: &str| MiseAJour {
            nom: nom.into(),
            nom_tronque: false,
            id: id.into(),
            version: "1".into(),
            disponible: "2".into(),
            source: "winget".into(),
            explicite: false,
        };
        assert!(a_cocher_soi_meme(&m("Bibliothèque C++ 2015+", "Exemple.VCRedist.2015+.x64")));
        assert!(a_cocher_soi_meme(&m("Exemple VPN", "Exemple.Tunnel")));
        assert!(a_cocher_soi_meme(&m("Exemple Desktop Runtime", "Microsoft.DotNet.DesktopRuntime.8")));
        assert!(!a_cocher_soi_meme(&m("Éditeur de texte", "Exemple.Editeur")));
        let file =
            ordonner(vec![m("App Installer", "Microsoft.AppInstaller"), m("A", "Exemple.A"), m("B", "Exemple.B")]);
        let ids: Vec<&str> = file.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["Exemple.A", "Exemple.B", "Microsoft.AppInstaller"]);
    }

    /// Tableau synthétique au format de winget 1.29 (anglais), avec une toupie avant l'en-tête.
    const ANGLAIS: &str = "\r   - \r   \\ \r   | \r                                                                                                                        \r\
Name                              Id                         Version      Available    Source\r\n\
-----------------------------------------------------------------------------------------------\r\n\
Éditeur de texte                  Exemple.Editeur            1.2.3        1.4.0        winget\r\n\
Outil de compression 7            Exemple.Compression        23.01        24.09        winget\r\n\
Lecteur multimédia avec un nom l… Exemple.Lecteur            3.0.18       3.0.21       winget\r\n\
Appli du Store                    9NEXEMPLE0001              1.0.0.0      1.1.0.0      msstore\r\n\
Bibliothèque C++ 2015+            Exemple.VCRedist.2015+.x64 14.38.33135  14.42.34433  winget\r\n\
5 upgrades available.\r\n\
3 package(s) have version numbers that cannot be determined. Use --include-unknown to see all results.\r\n";

    /// Le second tableau (« require explicit targeting ») : lu, mais marqué explicite.
    #[test]
    fn second_tableau_marque_explicite() {
        let t = "Name  Id           Version Available Source\n\
-------------------------------------------\n\
Un    Exemple.Un   1.0     2.0       winget\n\
1 upgrades available.\n\
\n\
The following packages have an upgrade available, but require explicit targeting for upgrade:\n\
Name  Id           Version Available Source\n\
-------------------------------------------\n\
Deux  Exemple.Deux 1.0     2.0       winget\n";
        let a = analyser(t);
        assert_eq!(a.illisibles, 0);
        assert_eq!(
            a.mises_a_jour.iter().map(|m| (m.id.as_str(), m.explicite)).collect::<Vec<_>>(),
            [("Exemple.Un", false), ("Exemple.Deux", true)]
        );
    }

    /// Un en-tête de plusieurs mots par colonne : seuls les mots où une valeur commence comptent.
    #[test]
    fn entete_de_plusieurs_mots() {
        let ligne =
            |cols: [&str; 5]| format!("{:<20}{:<21}{:<18}{:<19}{}\r\n", cols[0], cols[1], cols[2], cols[3], cols[4]);
        let mut texte = ligne(["Nom du paquet", "Identifiant", "Version installée", "Version disponible", "Source"]);
        texte.push_str(&"-".repeat(84));
        texte.push_str("\r\n");
        texte.push_str(&ligne(["Éditeur de texte", "Exemple.Editeur", "1.2.3", "1.4.0", "winget"]));
        texte.push_str(&ligne(["Outil", "Exemple.Outil", "23.01", "24.09", "winget"]));
        let a = analyser(&texte);
        assert!(!a.illisible);
        assert_eq!(a.illisibles, 0);
        assert_eq!(a.mises_a_jour.len(), 2);
        assert_eq!((a.mises_a_jour[1].id.as_str(), a.mises_a_jour[1].disponible.as_str()), ("Exemple.Outil", "24.09"));
    }

    /// Des colonnes introuvables : « illisible », jamais « à jour ».
    #[test]
    fn colonnes_introuvables_illisible() {
        let a = analyser("Nom      Identifiant\r\n-------------------\r\nÉditeur  Exemple.Editeur\r\n");
        assert!(a.illisible);
        assert!(a.mises_a_jour.is_empty());
        // Sans tableau du tout (message « aucun paquet »), rien d'illisible.
        assert!(!analyser("Aucun paquet installé ne correspond aux critères.\r\n").illisible);
    }

    #[test]
    fn tableau_anglais() {
        let a = analyser(ANGLAIS);
        assert!(!a.illisible);
        assert_eq!(a.illisibles, 0);
        assert_eq!(a.versions_inconnues, Some(3));
        assert_eq!(a.mises_a_jour.len(), 5);
        let m = &a.mises_a_jour[0];
        assert_eq!(
            (m.nom.as_str(), m.id.as_str(), m.version.as_str()),
            ("Éditeur de texte", "Exemple.Editeur", "1.2.3")
        );
        assert_eq!((m.disponible.as_str(), m.source.as_str()), ("1.4.0", "winget"));
        assert!(a.mises_a_jour[2].nom_tronque);
        assert_eq!(a.mises_a_jour[2].nom, "Lecteur multimédia avec un nom l");
        assert_eq!(a.mises_a_jour[3].source, "msstore");
        assert_eq!(a.mises_a_jour[4].id, "Exemple.VCRedist.2015+.x64");
    }

    #[test]
    fn tableau_francais_et_caracteres_larges() {
        // « 写字板 » occupe 6 cellules pour 3 caractères : les colonnes suivantes restent justes.
        let t = "Nom              ID                Version  Disponible Source\n\
-------------------------------------------------------------\n\
写字板 Pro       Exemple.Ecriture  2.0      2.1        winget\n\
Outil            Exemple.Outil     1.0      1.5        winget\n\
2 mises à niveau disponibles.\n";
        let a = analyser(t);
        assert_eq!(a.illisibles, 0, "{a:?}");
        assert_eq!(a.mises_a_jour.len(), 2);
        assert_eq!(a.mises_a_jour[0].nom, "写字板 Pro");
        assert_eq!(a.mises_a_jour[0].id, "Exemple.Ecriture");
        assert_eq!(a.mises_a_jour[1].disponible, "1.5");
    }

    #[test]
    fn colonne_decalee_ecartee() {
        // La deuxième ligne a un caractère de trop dans le nom : l'identifiant ne commence plus juste.
        let t = "Name      Id            Version  Available Source\n\
-------------------------------------------------\n\
Bon       Exemple.Bon   1.0      2.0       winget\n\
Décalé    xExemple.Mal  1.0      2.0       winget\n\
Décalé1234Exemple.Pire  1.0      2.0       winget\n";
        let a = analyser(t);
        assert_eq!(a.mises_a_jour.len(), 2);
        assert_eq!(a.mises_a_jour[1].id, "xExemple.Mal");
        assert_eq!(a.illisibles, 1, "le nom collé à l'identifiant ne tombe pas juste");
    }

    #[test]
    fn identifiant_tronque_ou_avec_espace_ecarte() {
        let t = "Name   Id                Version  Available Source\n\
--------------------------------------------------\n\
Un     Exemple.Tres.Lon… 1.0      2.0       winget\n\
Deux   Exemple avec      1.0      2.0       winget\n";
        let a = analyser(t);
        assert!(a.mises_a_jour.is_empty());
        assert_eq!(a.illisibles, 2);
    }

    #[test]
    fn sans_tableau_et_vide() {
        assert_eq!(analyser(""), Analyse::default());
        assert_eq!(analyser("No installed package found matching input criteria.\n").mises_a_jour.len(), 0);
        // Un en-tête sans ligne de tirets n'est pas un tableau.
        assert!(analyser("Name Id Version Available Source\nUn Exemple.Un 1 2 winget\n").mises_a_jour.is_empty());
    }

    #[test]
    fn echappements_et_progression() {
        let t = "\u{1b}[2K\r  ██████████  1.00 MB / 1.00 MB\r\n\u{1b}[32mName\u{1b}[0m   Id          Version Available Source\n\
------------------------------------------------\n\
Un     Exemple.Un  1.0     2.0       winget\n";
        let a = analyser(t);
        assert_eq!(a.mises_a_jour.len(), 1, "{a:?}");
        assert_eq!(a.mises_a_jour[0].id, "Exemple.Un");
    }

    #[test]
    fn second_tableau_explicite() {
        let t = "Name  Id          Version Available Source\n\
------------------------------------------\n\
Un    Exemple.Un  1.0     2.0       winget\n\
1 upgrades available.\n\
\n\
The following packages have an upgrade available, but require explicit targeting for upgrade:\n\
Name  Id          Version Available Source\n\
------------------------------------------\n\
Deux  Exemple.Deux 1.0    2.0       winget\n";
        let a = analyser(t);
        // « Exemple.Deux » déborde d'une cellule sur la colonne Version : ligne écartée, jamais devinée.
        assert_eq!(a.mises_a_jour.len(), 1);
        assert_eq!(a.illisibles, 1);
    }

    #[test]
    fn commandes() {
        let m = MiseAJour {
            nom: "Un".into(),
            nom_tronque: false,
            id: "Exemple.Un".into(),
            version: "1".into(),
            disponible: "2".into(),
            source: "winget".into(),
            explicite: false,
        };
        let a = arguments_mise_a_jour(&m, false).unwrap();
        assert_eq!(a, ["upgrade", "--id", "Exemple.Un", "--exact", "--source", "winget", "--disable-interactivity"]);
        assert!(!a.iter().any(|x| x == "--silent" || x == "--force" || x.starts_with("--accept")));
        assert!(arguments_mise_a_jour(&m, true).unwrap().contains(&"--accept-package-agreements".to_string()));
        assert_eq!(arguments_recherche(false), ["list", "--upgrade-available", "--disable-interactivity"]);
        assert!(!arguments_recherche(false).iter().any(|x| x.starts_with("--accept")));
        assert!(arguments_recherche(true).contains(&"--accept-source-agreements".to_string()));
        for mauvais in ["", "--force", "Un & calc", "a b", "Ex\"emple", "Exemple.Tres.Lon…"] {
            let m = MiseAJour { id: mauvais.into(), ..m.clone() };
            assert!(arguments_mise_a_jour(&m, false).is_err(), "{mauvais}");
        }
        let m = MiseAJour { source: "msstore --force".into(), ..m };
        assert!(arguments_mise_a_jour(&m, false).is_err());
    }

    #[test]
    fn codes_et_version() {
        assert_eq!(message_echec(0x8A15_0101), "le programme est ouvert : fermez-le puis réessayez");
        assert_eq!(message_echec(0x8A15_9999), "winget a renvoyé 0x8A159999");
        assert!(message_echec(0x8007_3D28).starts_with("droits administrateur requis"));
        assert!(redemarrage_necessaire(0x8A15_0109));
        // L'installateur qui redémarre le PC lui-même est un échec, qui arrête la file.
        assert!(!redemarrage_necessaire(0x8A15_010B));
        assert_eq!(issue(Some(0)), Issue::Faite);
        assert_eq!(issue(Some(0x8A15_010A)), Issue::RedemarrageNecessaire);
        assert!(matches!(issue(Some(0x8A15_010B)), Issue::Echec { code: Some(0x8A15_010B), .. }));
        assert!(matches!(issue(None), Issue::Echec { code: None, .. }));
        assert_eq!(version("v1.29.380\r\n"), Some((1, 29, 380)));
        assert_eq!(version("v1.6"), Some((1, 6, 0)));
        assert_eq!(version("winget"), None);
        let s = |code| Sortie { code: Some(code), sortie: ANGLAIS.as_bytes().to_vec(), erreur: vec![] };
        assert_eq!(lire_recherche(&s(0)).unwrap().mises_a_jour.len(), 5);
        assert!(matches!(
            lire_recherche(&Sortie { code: Some(0x8A15_0046u32 as i32), ..Default::default() }),
            Err(ErreurLogiciels::ConditionsSources)
        ));
        assert!(
            lire_recherche(&Sortie { code: Some(0x8A15_0014u32 as i32), ..Default::default() })
                .unwrap()
                .mises_a_jour
                .is_empty()
        );
    }
}
