//! Programmes lancés à l'ouverture de session (spec 011, ADR 0007).
//!
//! Clean lit les entrées comme le Gestionnaire des tâches et les règle **par le même mécanisme** :
//! la valeur `StartupApproved` qui porte le nom de l'entrée. L'entrée elle-même (valeur `Run`,
//! raccourci du dossier Démarrage) n'est jamais modifiée, sauf une exception étroite (spec 032,
//! ADR 0013) : une entrée de l'utilisateur dont le programme est introuvable lors d'une lecture
//! fraîche peut être retirée, de façon à pouvoir la remettre (valeur notée au journal avant le
//! retrait, raccourci à la corbeille).
//!
//! Format de `StartupApproved` (12 octets) : `02` ou `06` = activée, `03` ou `07` = désactivée ;
//! les octets 4 à 11 portent l'heure de la désactivation (FILETIME). Une valeur absente = activée.
//! Toute autre valeur (`04…` existe en HKLM, sans documentation) = **état inconnu** : Clean ne
//! propose alors pas d'interrupteur.
//!
//! Clean règle l'état de toute entrée lue (spec 036, ADR 0016) : celles de l'utilisateur sans
//! droits, ses tâches planifiées par `schtasks.exe /Change`, et les entrées de tous les comptes ou
//! les tâches d'un autre compte par une aide élevée qui ne reçoit que des identifiants et relit
//! tout elle-même. Jamais les composants de Windows, les stratégies ni ce que le catalogue
//! verrouille. Les applis du Store ne sont pas lues : aucune API ne les expose hors de leur paquet.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::win::Ruche;
use crate::win::registre::{self, Valeur};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROUVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const STRATEGIE_RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run";

/// Page des Paramètres de Windows qui règle le démarrage des applis du Store (que Clean ne lit pas).
pub const PARAMETRES_DEMARRAGE: &str = "ms-settings:startupapps";
/// Le Gestionnaire des tâches, ouvert sur l'onglet Démarrage, pour les entrées de la machine.
pub const GESTIONNAIRE: (&str, &str) = ("taskmgr.exe", "/0 /startup");
/// Le Planificateur de tâches, pour les tâches lancées à l'ouverture de session.
pub const PLANIFICATEUR: &str = "taskschd.msc";

/// Programmes de Windows qui lancent le code d'un autre : on juge l'entrée sur ce qu'ils lancent.
const HOTES: [&str; 11] = [
    "rundll32.exe",
    "regsvr32.exe",
    "wscript.exe",
    "cscript.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "mshta.exe",
    "conhost.exe",
    "explorer.exe",
    "msiexec.exe",
];
const EXTENSIONS_LANCEES: [&str; 12] =
    [".dll", ".js", ".jse", ".vbs", ".vbe", ".wsf", ".ps1", ".bat", ".cmd", ".hta", ".exe", ".cpl"];

/// Les règles de conseil livrées avec Clean.
const CONSEILS: &str = include_str!("../../../catalogue/demarrage/conseils.toml");

/// D'où vient l'entrée. La valeur sert d'identifiant à l'aide élevée : liste fermée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    HkcuRun,
    HklmRun,
    HklmRun32,
    HkcuDossier,
    HklmDossier,
    /// `Policies\Explorer\Run` : imposée par une stratégie, jamais réglée par Clean.
    Strategie,
    Tache,
}

impl Source {
    pub const TOUTES: [Source; 7] = [
        Source::HkcuRun,
        Source::HklmRun,
        Source::HklmRun32,
        Source::HkcuDossier,
        Source::HklmDossier,
        Source::Strategie,
        Source::Tache,
    ];

    pub fn nom(self) -> &'static str {
        match self {
            Source::HkcuRun => "hkcu-run",
            Source::HklmRun => "hklm-run",
            Source::HklmRun32 => "hklm-run32",
            Source::HkcuDossier => "hkcu-dossier",
            Source::HklmDossier => "hklm-dossier",
            Source::Strategie => "strategie",
            Source::Tache => "tache",
        }
    }

    pub fn depuis_nom(nom: &str) -> Option<Source> {
        Source::TOUTES.into_iter().find(|s| s.nom() == nom)
    }

    /// Vrai si Clean règle lui-même ce genre d'entrée sans droits (celles de l'utilisateur, par
    /// `StartupApproved`).
    pub fn reglable_par_clean(self) -> bool {
        matches!(self, Source::HkcuRun | Source::HkcuDossier)
    }

    /// Comment Clean règle l'état d'une entrée de cette source (ADR 0016). `pour_tous` : pour une
    /// tâche, vrai si elle ne tourne pas sous votre compte.
    pub fn reglage(self, pour_tous: bool) -> Reglage {
        match self {
            Source::HkcuRun | Source::HkcuDossier => Reglage::Clean,
            Source::Tache if !pour_tous => Reglage::Tache,
            Source::Tache | Source::HklmRun | Source::HklmRun32 | Source::HklmDossier => Reglage::Administrateur,
            Source::Strategie => Reglage::Aucun,
        }
    }

    /// Où régler une entrée que Clean ne règle pas.
    pub fn ailleurs(self) -> Option<&'static str> {
        match self {
            Source::HklmRun | Source::HklmRun32 | Source::HklmDossier => Some("gestionnaire"),
            Source::Tache => Some("planificateur"),
            Source::Strategie => Some("strategie"),
            Source::HkcuRun | Source::HkcuDossier => None,
        }
    }

    /// Ruche et clé `StartupApproved` qui portent l'état (sauf tâches et stratégies).
    pub(crate) fn approbation(self) -> Option<(Ruche, String)> {
        let (ruche, sous) = match self {
            Source::HkcuRun => (Ruche::Utilisateur, "Run"),
            Source::HklmRun => (Ruche::Machine, "Run"),
            Source::HklmRun32 => (Ruche::Machine, "Run32"),
            Source::HkcuDossier => (Ruche::Utilisateur, "StartupFolder"),
            Source::HklmDossier => (Ruche::Machine, "StartupFolder"),
            Source::Strategie | Source::Tache => return None,
        };
        Some((ruche, format!(r"{APPROUVE}\{sous}")))
    }

    /// Comment retirer une entrée de cette source dont le programme est introuvable (ADR 0013).
    pub fn retrait(self) -> Retrait {
        match self {
            Source::HkcuRun | Source::HkcuDossier => Retrait::Clean,
            Source::HklmRun | Source::HklmRun32 | Source::HklmDossier | Source::Tache => Retrait::ALaMain,
            Source::Strategie => Retrait::Aucun,
        }
    }

    /// La clé du registre complète, pour la commande à lancer vous-même.
    pub fn cle_complete(self) -> Option<&'static str> {
        match self {
            Source::HkcuRun => Some(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run"),
            Source::HklmRun => Some(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run"),
            Source::HklmRun32 => Some(r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"),
            _ => None,
        }
    }

    pub fn libelle(self) -> &'static str {
        match self {
            Source::HkcuRun | Source::HklmRun | Source::HklmRun32 => "registre",
            Source::Strategie => "stratégie",
            Source::HkcuDossier | Source::HklmDossier => "dossier Démarrage",
            Source::Tache => "tâche planifiée",
        }
    }
}

/// Comment Clean règle l'état d'une entrée (spec 036, ADR 0016).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reglage {
    /// `StartupApproved` de votre compte, sans droits.
    Clean,
    /// Une tâche de votre compte, par `schtasks.exe /Change`, sans droits (l'invite de Windows si
    /// Windows refuse).
    Tache,
    /// Par l'aide élevée, après l'invite de Windows.
    Administrateur,
    /// Jamais (stratégie).
    Aucun,
}

/// Qui peut retirer une entrée orpheline (ADR 0013).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Retrait {
    /// Clean, sans droits, de façon à pouvoir la remettre (valeur `Run` de HKCU, raccourci de
    /// votre dossier Démarrage).
    Clean,
    /// Vous, par la commande affichée (entrées de tout le PC, tâches planifiées).
    ALaMain,
    /// Personne : imposée par une stratégie.
    Aucun,
}

/// État d'une entrée, tel que le Gestionnaire des tâches l'affiche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Etat {
    Activee,
    Desactivee,
    /// Valeur `StartupApproved` que Clean ne sait pas lire : pas d'interrupteur.
    Inconnu,
}

/// Niveau du conseil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Niveau {
    Desactivable,
    AGarder,
    AVousDeVoir,
}

/// Une entrée de démarrage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entree {
    /// `<source>:<nom>` : ce que la fenêtre transmet au cœur, jamais un chemin.
    pub id: String,
    pub source: Source,
    /// Nom de la valeur `Run`, du fichier du dossier Démarrage, ou chemin de la tâche.
    pub nom: String,
    /// Nom affiché : celui du catalogue s'il reconnaît l'entrée, sinon le nom brut.
    pub nom_affiche: String,
    pub commande: String,
    /// Ce qui est vraiment lancé : l'exécutable, ou le script ou la DLL qu'un hôte de Windows
    /// (`rundll32`, `powershell`…) exécute.
    pub cible: Option<PathBuf>,
    pub cible_existe: bool,
    /// Vrai si la commande passe par un hôte de Windows sans qu'on sache ce qu'il lance.
    pub script_inconnu: bool,
    pub editeur: Option<String>,
    pub etat: Etat,
    pub niveau: Niveau,
    pub conseil: String,
    /// Cible dans `C:\Windows` : jamais réglée par Clean.
    pub systeme: bool,
    pub declencheurs: Vec<String>,
    pub pour_tous: bool,
    /// Le programme est introuvable, et son absence est sûre : ni disque amovible, ni réseau, ni
    /// lecteur absent, ni dossier synchronisé, ni hôte de Windows au script inconnu (ADR 0013).
    pub introuvable: bool,
    /// Comment la retirer quand elle est introuvable.
    pub retrait: Retrait,
    /// Les commandes pour la retirer vous-même, avec une sauvegarde (vide : pas de commande sûre).
    pub commandes_retrait: Vec<String>,
    /// Comment Clean la règle (spec 036).
    pub reglage: Reglage,
    /// Verrouillée par le catalogue (antivirus, matériel) : Clean n'y touche pas.
    pub verrouille: bool,
}

impl Entree {
    /// Vrai si Clean peut proposer de la désactiver ou de la réactiver (ADR 0016).
    pub fn reglable(&self) -> bool {
        self.reglage != Reglage::Aucun && !self.systeme && !self.verrouille && self.etat != Etat::Inconnu
    }
}

// ---------------------------------------------------------------------------------------------
// État StartupApproved
// ---------------------------------------------------------------------------------------------

/// État d'une entrée d'après sa valeur `StartupApproved` (absente : activée).
pub fn etat_approbation(valeur: Option<&[u8]>) -> Etat {
    match valeur {
        None | Some([2 | 6, ..]) => Etat::Activee,
        Some([3 | 7, ..]) => Etat::Desactivee,
        Some(_) => Etat::Inconnu,
    }
}

/// Valeur à écrire, comme le Gestionnaire des tâches : `03 00 00 00` puis l'heure pour
/// désactiver, `02 00 00 00` puis des zéros pour réactiver.
pub fn valeur_approbation(activer: bool, maintenant_filetime: u64) -> [u8; 12] {
    let mut v = [0u8; 12];
    if activer {
        v[0] = 2;
    } else {
        v[0] = 3;
        v[4..].copy_from_slice(&maintenant_filetime.to_le_bytes());
    }
    v
}

// ---------------------------------------------------------------------------------------------
// Commande et cible
// ---------------------------------------------------------------------------------------------

/// L'exécutable d'une commande de démarrage : entre guillemets, sinon le plus court préfixe qui
/// finit par `.exe` et existe, sinon le premier mot. Un nom seul est cherché dans `System32`.
pub fn cible(commande: &str, existe: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    let c = commande.trim();
    let brut = if let Some(reste) = c.strip_prefix('"') {
        reste.split('"').next()?.trim().to_string()
    } else {
        // En ASCII : les positions servent à découper `c` (voir programmes::decouper).
        let minuscules = c.to_ascii_lowercase();
        let mut fins = Vec::new();
        let mut depart = 0;
        while let Some(i) = minuscules[depart..].find(".exe") {
            let fin = depart + i + 4;
            if fin == c.len() || c[fin..].starts_with([' ', ',']) {
                fins.push(fin);
            }
            depart = fin;
        }
        match fins.iter().find(|&&f| existe(Path::new(&c[..f]))).or(fins.first()) {
            Some(&f) => c[..f].to_string(),
            None => c.split_whitespace().next()?.to_string(),
        }
    };
    if brut.is_empty() {
        return None;
    }
    let chemin = PathBuf::from(&brut);
    if chemin.components().count() == 1 {
        let racine = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        return Some(racine.join("System32").join(&brut));
    }
    Some(chemin)
}

/// Les mots d'une commande, guillemets compris (`"C:\a b\x.ps1"` reste un seul mot).
fn mots(commande: &str) -> Vec<String> {
    let mut mots = Vec::new();
    let mut courant = String::new();
    let mut entre = false;
    for c in commande.chars() {
        match c {
            '"' => entre = !entre,
            c if c.is_whitespace() && !entre => {
                if !courant.is_empty() {
                    mots.push(std::mem::take(&mut courant));
                }
            }
            c => courant.push(c),
        }
    }
    if !courant.is_empty() {
        mots.push(courant);
    }
    mots
}

/// Si `cible` est un hôte de Windows, le fichier qu'il lance (DLL, script, exécutable) ; sinon
/// `cible` elle-même. Le second élément est vrai pour un hôte dont on ne sait pas ce qu'il lance.
pub fn cible_reelle(cible: Option<PathBuf>, commande: &str) -> (Option<PathBuf>, bool) {
    let Some(exe) = cible else { return (None, false) };
    let nom = exe.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !HOTES.contains(&nom.as_str()) {
        return (Some(exe), false);
    }
    let lance = mots(commande).into_iter().skip(1).find_map(|m| {
        let m = m.split(',').next().unwrap_or(&m).trim().to_string();
        let minuscules = m.to_lowercase();
        (EXTENSIONS_LANCEES.iter().any(|x| minuscules.ends_with(x)) && (m.contains('\\') || m.contains(':')))
            .then(|| PathBuf::from(crate::win::registre::developper(&m)))
    });
    match lance {
        Some(f) => (Some(f), false),
        None => (Some(exe), true),
    }
}

/// Vrai si l'absence de `cible` peut être constatée (ADR 0013) : chemin complet sur un disque fixe
/// de ce PC, hors dossier synchronisé. Une cible sur un disque amovible, un lecteur réseau, un
/// chemin UNC, une lettre absente ou dans Drive, OneDrive ou Dropbox peut être débranchée ou pas
/// encore téléchargée : elle n'est jamais dite introuvable.
pub fn absence_constatable(cible: &Path, disque_fixe: &dyn Fn(char) -> bool) -> bool {
    let texte = cible.to_string_lossy();
    if texte.starts_with(r"\\") || texte.contains('%') {
        return false;
    }
    let mut c = texte.chars();
    let (Some(lettre), Some(':'), Some('\\')) = (c.next(), c.next(), c.next()) else { return false };
    lettre.is_ascii_alphabetic()
        && disque_fixe(lettre)
        && crate::doublons::protection_par_chemin(cible) != Some(crate::doublons::RAISON_SYNC)
}

/// Les commandes pour retirer vous-même une entrée, avec sa sauvegarde (spec 032).
pub fn commandes_retrait(source: Source, nom: &str, dossier: Option<&Path>) -> Vec<String> {
    use crate::montrees;
    let commandes = match source {
        Source::HkcuRun | Source::HklmRun | Source::HklmRun32 => {
            source.cle_complete().and_then(|cle| montrees::sauver_et_retirer_valeur(cle, nom))
        }
        Source::HkcuDossier | Source::HklmDossier => {
            dossier.and_then(|d| montrees::mettre_de_cote_raccourci(&d.join(nom)))
        }
        Source::Tache => montrees::sauver_et_retirer_tache(nom),
        Source::Strategie => None,
    };
    commandes.unwrap_or_default()
}

fn est_dans_windows(chemin: &Path) -> bool {
    std::env::var_os("SystemRoot").is_some_and(|r| crate::chemins::est_dans(chemin, Path::new(&r)))
}

// ---------------------------------------------------------------------------------------------
// Conseils
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct Regle {
    pub nom: String,
    pub exe: Vec<String>,
    #[serde(default)]
    pub contient: Option<String>,
    pub niveau: Niveau,
    pub conseil: String,
    /// Jamais réglée par Clean (protection, matériel) : spec 036.
    #[serde(default)]
    pub verrou: bool,
}

#[derive(Deserialize)]
struct Fichier {
    regle: Vec<Regle>,
}

/// Les règles de conseil livrées avec Clean.
pub fn conseils() -> Result<Vec<Regle>, String> {
    let f: Fichier = toml::from_str(CONSEILS).map_err(|e| e.to_string())?;
    for r in &f.regle {
        if r.exe.is_empty() || r.conseil.trim().is_empty() || r.niveau == Niveau::AVousDeVoir {
            return Err(format!("règle « {} » incomplète", r.nom));
        }
        if r.exe.iter().any(|e| e != &e.to_lowercase() || !e.ends_with(".exe")) {
            return Err(format!("règle « {} » : exécutables en minuscules, finissant par .exe", r.nom));
        }
        if r.verrou && r.niveau != Niveau::AGarder {
            return Err(format!("règle « {} » : seul ce qui est « à garder » se verrouille", r.nom));
        }
    }
    Ok(f.regle)
}

/// La règle qui reconnaît une commande, s'il y en a une.
pub fn reconnaitre<'a>(regles: &'a [Regle], cible: Option<&Path>, commande: &str) -> Option<&'a Regle> {
    let exe = cible?.file_name()?.to_string_lossy().to_lowercase();
    let commande = commande.to_lowercase();
    regles
        .iter()
        .find(|r| r.exe.contains(&exe) && r.contient.as_ref().is_none_or(|c| commande.contains(&c.to_lowercase())))
}

/// Niveau et conseil d'une entrée : celui du catalogue, « ne lance plus rien », ou « à vous de voir ».
pub fn conseiller(
    regles: &[Regle],
    cible: Option<&Path>,
    cible_existe: bool,
    commande: &str,
) -> (Niveau, String, Option<String>) {
    if !cible_existe && cible.is_some() {
        return (Niveau::Desactivable, "Ne lance plus rien : le programme n'existe plus.".into(), None);
    }
    match reconnaitre(regles, cible, commande) {
        Some(r) => (r.niveau, r.conseil.clone(), Some(r.nom.clone())),
        None => (
            Niveau::AVousDeVoir,
            "Désactivez-le si vous ne vous en servez pas dès l'ouverture de session ; réactivable en un clic.".into(),
            None,
        ),
    }
}

// ---------------------------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------------------------

/// Une entrée brute, avant conseil.
#[derive(Debug, Clone)]
pub struct Brute {
    pub source: Source,
    pub nom: String,
    pub commande: String,
    pub cible: Option<PathBuf>,
    pub etat: Etat,
    /// Pour une tâche : ses déclencheurs, en français (« ouverture de session », « chaque jour »…).
    pub declencheurs: Vec<String>,
    /// Vrai si l'entrée vaut pour tous les comptes du PC.
    pub pour_tous: bool,
}

fn approbations(source: Source) -> Vec<(String, Vec<u8>)> {
    let Some((ruche, cle)) = source.approbation() else { return Vec::new() };
    registre::lire_cle(ruche, &cle)
        .map(|c| {
            c.valeurs
                .into_iter()
                .filter_map(|(n, v)| match v {
                    Valeur::Octets(o) => Some((n, o)),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn etat(approuve: &[(String, Vec<u8>)], nom: &str) -> Etat {
    etat_approbation(approuve.iter().find(|(n, _)| n.eq_ignore_ascii_case(nom)).map(|(_, v)| v.as_slice()))
}

fn lire_run(source: Source, ruche: Ruche, chemin: &str) -> Vec<Brute> {
    let approuve = approbations(source);
    let Some(cle) = registre::lire_cle(ruche, chemin) else { return Vec::new() };
    cle.valeurs
        .into_iter()
        .filter_map(|(nom, v)| match v {
            Valeur::Texte(commande) if !nom.is_empty() && !commande.trim().is_empty() => {
                let etat = if source == Source::Strategie { Etat::Activee } else { etat(&approuve, &nom) };
                let cible = cible(&commande, &|p| p.exists());
                let pour_tous = matches!(ruche, Ruche::Machine);
                Some(Brute { source, nom, commande, cible, etat, declencheurs: Vec::new(), pour_tous })
            }
            _ => None,
        })
        .collect()
}

fn lire_dossier(source: Source, dossier: Option<PathBuf>) -> Vec<Brute> {
    let Some(dossier) = dossier else { return Vec::new() };
    let approuve = approbations(source);
    let Ok(lecture) = std::fs::read_dir(&dossier) else { return Vec::new() };
    lecture
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let nom = e.file_name().to_string_lossy().into_owned();
            if nom.eq_ignore_ascii_case("desktop.ini") {
                return None;
            }
            let chemin = e.path();
            let (cible, commande) = if nom.to_lowercase().ends_with(".lnk") {
                match crate::win::fichier::raccourci(&chemin) {
                    Some((c, args)) => (Some(c.clone()), format!("\"{}\" {args}", c.display()).trim().to_string()),
                    None => (None, chemin.display().to_string()),
                }
            } else {
                (Some(chemin.clone()), chemin.display().to_string())
            };
            let pour_tous = source == Source::HklmDossier;
            Some(Brute {
                source,
                etat: etat(&approuve, &nom),
                nom,
                commande,
                cible,
                declencheurs: Vec::new(),
                pour_tous,
            })
        })
        .collect()
}

/// Script de lecture des tâches planifiées lancées à l'ouverture de session (hors `\Microsoft\`).
pub const SCRIPT_TACHES: &str = r#"$l = @(Get-ScheduledTask | Where-Object {
  $_.TaskPath -notlike '\Microsoft\*' -and
  @($_.Triggers | Where-Object { $_.CimClass.CimClassName -eq 'MSFT_TaskLogonTrigger' }).Count -gt 0
} | ForEach-Object {
  $a = @($_.Actions | Where-Object { $_.Execute } | Select-Object -First 1)
  [pscustomobject]@{
    chemin = $_.TaskPath + $_.TaskName
    etat = [string]$_.State
    exe = if ($a.Count) { [Environment]::ExpandEnvironmentVariables($a[0].Execute) } else { '' }
    arguments = if ($a.Count) { [string]$a[0].Arguments } else { '' }
    declencheurs = @($_.Triggers | ForEach-Object { $_.CimClass.CimClassName })
    utilisateur = [string]$_.Principal.UserId
    groupe = [string]$_.Principal.GroupId
  }
})
ConvertTo-Json -InputObject $l -Depth 3 -Compress"#;

/// Nom français d'un déclencheur du Planificateur.
pub fn declencheur(classe: &str) -> &'static str {
    match classe {
        "MSFT_TaskLogonTrigger" => "ouverture de session",
        "MSFT_TaskDailyTrigger" => "chaque jour",
        "MSFT_TaskWeeklyTrigger" => "chaque semaine",
        "MSFT_TaskTimeTrigger" => "à une heure donnée",
        "MSFT_TaskBootTrigger" => "démarrage du PC",
        "MSFT_TaskIdleTrigger" => "PC inactif",
        "MSFT_TaskEventTrigger" => "sur un événement",
        "MSFT_TaskSessionStateChangeTrigger" => "verrouillage ou changement de session",
        "MSFT_TaskRegistrationTrigger" => "à l'installation de la tâche",
        _ => "autre déclencheur",
    }
}

/// Les tâches lues par le script (JSON déjà analysé), pour le compte qui lance Clean.
pub fn taches_depuis_json(valeur: serde_json::Value) -> Vec<Brute> {
    taches_depuis_json_de(valeur, &std::env::var("USERNAME").unwrap_or_default())
}

/// Vrai si le compte d'une tâche (`moi`, `PC\moi`, `DOMAINE\moi`) est `compte`.
pub fn compte_de(utilisateur: &str, compte: &str) -> bool {
    !compte.is_empty() && utilisateur.rsplit('\\').next().is_some_and(|u| u.eq_ignore_ascii_case(compte))
}

/// Les tâches lues par le script ; `compte` est le nom du compte qui lance Clean.
pub fn taches_depuis_json_de(valeur: serde_json::Value, compte: &str) -> Vec<Brute> {
    crate::powershell::liste(valeur)
        .into_iter()
        .filter_map(|v| {
            let texte =
                |cle: &str| v.get(cle).and_then(serde_json::Value::as_str).unwrap_or_default().trim().to_string();
            let chemin = texte("chemin");
            if chemin.is_empty() {
                return None;
            }
            // Le Planificateur garde parfois les guillemets (jusqu'à trois) autour du chemin.
            let exe = texte("exe").trim_matches('"').trim().to_string();
            let arguments = texte("arguments");
            let etat = match texte("etat").as_str() {
                "Disabled" => Etat::Desactivee,
                "Ready" | "Running" | "Queued" => Etat::Activee,
                _ => Etat::Inconnu,
            };
            let mut declencheurs: Vec<String> = v
                .get("declencheurs")
                .map(|d| crate::powershell::liste(d.clone()))
                .unwrap_or_default()
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(|c| declencheur(c).to_string())
                .collect();
            declencheurs.dedup();
            // Une tâche qui ne tourne pas sous votre compte (Système, un groupe, un autre compte)
            // vaut pour tous : la régler demande l'administrateur (ADR 0016).
            let pour_tous = !texte("groupe").is_empty() || !compte_de(&texte("utilisateur"), compte);
            let commande =
                if exe.is_empty() { String::new() } else { format!("\"{exe}\" {arguments}").trim().to_string() };
            let cible = (!exe.is_empty()).then(|| PathBuf::from(&exe));
            Some(Brute { source: Source::Tache, nom: chemin, commande, cible, etat, declencheurs, pour_tous })
        })
        .collect()
}

/// Les tâches planifiées lancées à l'ouverture de session (quelques secondes ; lecture seule).
pub fn lire_taches(annule: &std::sync::atomic::AtomicBool) -> Result<Vec<Brute>, String> {
    let json = crate::powershell::lire(SCRIPT_TACHES, std::time::Duration::from_secs(90), annule)
        .map_err(|e| e.to_string())?;
    Ok(taches_depuis_json(json))
}

/// Les dossiers Démarrage de l'utilisateur et de tous les utilisateurs.
fn dossiers_demarrage() -> (Option<PathBuf>, Option<PathBuf>) {
    use windows::Win32::UI::Shell as s;
    let utilisateur = crate::win::dossiers_connus(&[s::FOLDERID_Startup]).into_iter().next();
    let commun = crate::win::dossiers_connus(&[s::FOLDERID_CommonStartup]).into_iter().next();
    (utilisateur, commun)
}

/// Les entrées brutes du registre et des dossiers Démarrage (rapide), en lecture seule.
pub fn lire_brutes() -> Vec<Brute> {
    let (utilisateur, commun) = dossiers_demarrage();
    let mut toutes = lire_run(Source::HkcuRun, Ruche::Utilisateur, RUN);
    toutes.extend(lire_run(Source::HklmRun, Ruche::Machine, &RUN.replace("Software", "SOFTWARE")));
    toutes.extend(lire_run(Source::HklmRun32, Ruche::Machine, RUN_32));
    toutes.extend(lire_run(Source::Strategie, Ruche::Utilisateur, STRATEGIE_RUN));
    toutes.extend(lire_run(Source::Strategie, Ruche::Machine, &STRATEGIE_RUN.replace("Software", "SOFTWARE")));
    toutes.extend(lire_dossier(Source::HkcuDossier, utilisateur));
    toutes.extend(lire_dossier(Source::HklmDossier, commun));
    toutes
}

/// Une entrée prête pour la fenêtre, avec son éditeur et son conseil.
pub fn completer(
    b: Brute,
    regles: &[Regle],
    existe: &dyn Fn(&Path) -> bool,
    editeur: &dyn Fn(&Path) -> Option<String>,
) -> Entree {
    let (cible, script_inconnu) = cible_reelle(b.cible, &b.commande);
    let b = Brute { cible, ..b };
    let cible_existe = b.cible.as_deref().is_some_and(existe);
    // Un hôte de Windows qui lance on ne sait quoi n'est pas un composant de Windows.
    let systeme = !script_inconnu && b.cible.as_deref().is_some_and(est_dans_windows);
    let verrouille = !systeme
        && b.source != Source::Strategie
        && reconnaitre(regles, b.cible.as_deref(), &b.commande).is_some_and(|r| r.verrou);
    let (niveau, conseil, nom_regle) = if b.source == Source::Strategie {
        (
            Niveau::AGarder,
            "Imposée par une stratégie de l'organisation ou d'un programme : Clean n'y touche pas.".into(),
            None,
        )
    } else if systeme {
        (Niveau::AGarder, "Composant de Windows : Clean n'y touche pas.".into(), None)
    } else if script_inconnu {
        (
            Niveau::AVousDeVoir,
            "Lance une commande ou un script par un outil de Windows : vérifiez que vous le reconnaissez.".into(),
            None,
        )
    } else {
        conseiller(regles, b.cible.as_deref(), cible_existe, &b.commande)
    };
    let constatable = b.cible.as_deref().is_some_and(|c| absence_constatable(c, &crate::win::icone::disque_fixe));
    let introuvable = !cible_existe && !script_inconnu && !systeme && b.source != Source::Strategie && constatable;
    // Un programme sur un disque débranché n'a pas disparu : à vous de voir, jamais « introuvable ».
    let (niveau, conseil) = if !cible_existe && !script_inconnu && !systeme && !constatable && b.cible.is_some() {
        (
            Niveau::AVousDeVoir,
            "Son programme est sur un disque absent, débranché, en réseau ou synchronisé : Clean ne peut pas dire qu'il a disparu.".into(),
        )
    } else {
        (niveau, conseil)
    };
    let editeur = if cible_existe { b.cible.as_deref().and_then(editeur) } else { None };
    let nom_affiche = match (&nom_regle, b.source) {
        (Some(n), _) => n.clone(),
        (None, Source::HkcuDossier | Source::HklmDossier) => {
            Path::new(&b.nom).file_stem().map_or_else(|| b.nom.clone(), |s| s.to_string_lossy().into_owned())
        }
        (None, _) => b.nom.clone(),
    };
    let nom_brut = b.nom.clone();
    let dossier = match b.source {
        Source::HkcuDossier if introuvable => dossiers_demarrage().0,
        Source::HklmDossier if introuvable => dossiers_demarrage().1,
        _ => None,
    };
    Entree {
        id: format!("{}:{}", b.source.nom(), b.nom),
        source: b.source,
        nom: b.nom,
        nom_affiche,
        commande: b.commande,
        cible: b.cible,
        cible_existe,
        script_inconnu,
        editeur,
        etat: b.etat,
        niveau,
        conseil,
        systeme,
        declencheurs: b.declencheurs,
        pour_tous: b.pour_tous,
        introuvable,
        retrait: b.source.retrait(),
        commandes_retrait: if introuvable {
            commandes_retrait(b.source, &nom_brut, dossier.as_deref())
        } else {
            Vec::new()
        },
        reglage: b.source.reglage(b.pour_tous),
        verrouille,
    }
}

/// Complète et trie des entrées : désactivables d'abord, puis à vous de voir, puis à garder.
pub fn preparer(brutes: Vec<Brute>, regles: &[Regle]) -> Vec<Entree> {
    let mut entrees: Vec<Entree> =
        brutes.into_iter().map(|b| completer(b, regles, &|p| p.exists(), &crate::win::fichier::editeur)).collect();
    trier(&mut entrees);
    entrees
}

/// Toutes les entrées, tâches comprises (lecture seule). Une erreur de lecture des tâches est
/// rendue à part : le reste de la liste reste valable.
pub fn lire(annule: &std::sync::atomic::AtomicBool) -> Result<(Vec<Entree>, Option<String>), String> {
    let regles = conseils()?;
    let mut brutes = lire_brutes();
    let erreur_taches = match lire_taches(annule) {
        Ok(t) => {
            brutes.extend(t);
            None
        }
        Err(e) => Some(e),
    };
    Ok((preparer(brutes, &regles), erreur_taches))
}

/// Ordre d'affichage : désactivables, à vous de voir, à garder ; composants de Windows à la fin.
pub fn trier(entrees: &mut [Entree]) {
    entrees.sort_by_key(|e| {
        let rang = match e.niveau {
            Niveau::Desactivable => 0,
            Niveau::AVousDeVoir => 1,
            Niveau::AGarder => 2,
        };
        (rang, e.systeme, e.nom_affiche.to_lowercase())
    });
}

/// L'état actuel d'une entrée et ses octets `StartupApproved`, relus juste avant d'agir.
pub fn relire(source: Source, nom: &str) -> (Etat, Option<Vec<u8>>) {
    let approuve = approbations(source);
    let octets = approuve.iter().find(|(n, _)| n.eq_ignore_ascii_case(nom)).map(|(_, v)| v.clone());
    (etat_approbation(octets.as_deref()), octets)
}

/// Règle l'état d'une entrée **de l'utilisateur**, sans droits. Seule la valeur
/// `StartupApproved` est écrite ; l'entrée elle-même n'est jamais touchée. Rend les octets
/// d'avant (pour le journal).
pub fn regler(source: Source, nom: &str, activer: bool, maintenant_filetime: u64) -> std::io::Result<Option<Vec<u8>>> {
    if !source.reglable_par_clean() {
        return Err(std::io::Error::other("Clean ne règle que les entrées de l'utilisateur"));
    }
    let Some((ruche, cle)) = source.approbation() else {
        return Err(std::io::Error::other("cette entrée ne se règle pas par StartupApproved"));
    };
    let (etat, avant) = relire(source, nom);
    if etat == Etat::Inconnu {
        return Err(std::io::Error::other("état inconnu : Clean n'y touche pas"));
    }
    registre::ecrire_octets(ruche, &cle, nom, &valeur_approbation(activer, maintenant_filetime))?;
    Ok(avant)
}

/// Règle l'état d'une entrée **de tous les comptes** (`HKLM`), par sa valeur `StartupApproved`,
/// comme le Gestionnaire des tâches (ADR 0016). Demande l'administrateur : appelée par l'aide
/// élevée. Rend les octets d'avant.
pub fn regler_machine(
    source: Source,
    nom: &str,
    activer: bool,
    maintenant_filetime: u64,
) -> std::io::Result<Option<Vec<u8>>> {
    if !matches!(source, Source::HklmRun | Source::HklmRun32 | Source::HklmDossier) {
        return Err(std::io::Error::other("seules les entrées de tous les comptes passent par ici"));
    }
    let Some((ruche, cle)) = source.approbation() else {
        return Err(std::io::Error::other("cette entrée ne se règle pas par StartupApproved"));
    };
    let (etat, avant) = relire(source, nom);
    if etat == Etat::Inconnu {
        return Err(std::io::Error::other("état inconnu : Clean n'y touche pas"));
    }
    registre::ecrire_octets(ruche, &cle, nom, &valeur_approbation(activer, maintenant_filetime))?;
    Ok(avant)
}

/// Vrai pour un chemin de tâche que Clean accepte de régler : complet, hors des tâches de Windows.
pub fn tache_permise(chemin: &str) -> bool {
    chemin.starts_with('\\')
        && !chemin.to_lowercase().starts_with(r"\microsoft\")
        && !chemin.contains(['"', '\n', '\r', '\0'])
        && chemin.len() < 1024
}

/// Active ou désactive une tâche planifiée par `schtasks.exe /Change`, comme le Planificateur
/// (ADR 0016). Les arguments sont passés un à un, jamais à un interpréteur. La tâche n'est jamais
/// retirée.
pub fn regler_tache(chemin: &str, activer: bool) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const SANS_FENETRE: u32 = 0x0800_0000;
    if !tache_permise(chemin) {
        return Err(std::io::Error::other("tâche refusée"));
    }
    let o = std::process::Command::new("schtasks.exe")
        .args(["/Change", "/TN", chemin, if activer { "/ENABLE" } else { "/DISABLE" }])
        .creation_flags(SANS_FENETRE)
        .output()?;
    if o.status.success() {
        return Ok(());
    }
    let texte = String::from_utf8_lossy(&o.stderr).trim().to_string();
    let texte = if texte.is_empty() { String::from_utf8_lossy(&o.stdout).trim().to_string() } else { texte };
    Err(std::io::Error::other(texte.trim_start_matches("ERREUR :").trim_start_matches("ERROR:").trim().to_string()))
}

// ---------------------------------------------------------------------------------------------
// Retrait d'une entrée orpheline de l'utilisateur (spec 032, ADR 0013)
// ---------------------------------------------------------------------------------------------

/// Une valeur `Run` de l'utilisateur telle qu'elle était : de quoi la remettre à l'identique.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValeurRun {
    pub nom: String,
    /// `REG_SZ` (1) ou `REG_EXPAND_SZ` (2).
    pub genre: u32,
    /// Les octets exacts, en hexadécimal.
    pub donnees: String,
    /// La valeur `StartupApproved` d'avant, en hexadécimal, s'il y en avait une.
    pub approbation: Option<String>,
}

fn hex(o: &[u8]) -> String {
    o.iter().map(|b| format!("{b:02x}")).collect()
}

fn depuis_hex(t: &str) -> Option<Vec<u8>> {
    if !t.len().is_multiple_of(2) {
        return None;
    }
    (0..t.len()).step_by(2).map(|i| u8::from_str_radix(t.get(i..i + 2)?, 16).ok()).collect()
}

/// La valeur `Run` de l'utilisateur, lue telle quelle (type et octets), avec son état.
pub fn lire_valeur_run(nom: &str) -> Option<ValeurRun> {
    let (genre, donnees) = registre::lire_brute(Ruche::Utilisateur, RUN, nom)?;
    if genre != 1 && genre != 2 {
        return None;
    }
    let (_, approbation) = relire(Source::HkcuRun, nom);
    Some(ValeurRun { nom: nom.to_string(), genre, donnees: hex(&donnees), approbation: approbation.map(|a| hex(&a)) })
}

/// Retire la valeur `Run` de l'utilisateur et son état `StartupApproved`, **seulement** si elle
/// est encore celle qui a été notée au journal (`attendue`).
pub fn retirer_valeur_run(attendue: &ValeurRun) -> std::io::Result<()> {
    if lire_valeur_run(&attendue.nom).as_ref() != Some(attendue) {
        return Err(std::io::Error::other("l'entrée a changé depuis la lecture : rien n'est retiré"));
    }
    registre::retirer_valeur(Ruche::Utilisateur, RUN, &attendue.nom)?;
    registre::retirer_valeur(Ruche::Utilisateur, &format!(r"{APPROUVE}\Run"), &attendue.nom)
}

/// Remet une valeur `Run` retirée par Clean, à l'identique (type compris), avec son état.
/// Refusé si une valeur du même nom existe déjà.
pub fn remettre_valeur_run(v: &ValeurRun) -> std::io::Result<()> {
    let donnees = depuis_hex(&v.donnees).ok_or_else(|| std::io::Error::other("valeur notée illisible"))?;
    registre::remettre_texte(Ruche::Utilisateur, RUN, &v.nom, v.genre, &donnees)?;
    if let Some(a) = v.approbation.as_deref().and_then(depuis_hex) {
        registre::ecrire_octets(Ruche::Utilisateur, &format!(r"{APPROUVE}\Run"), &v.nom, &a)?;
    }
    Ok(())
}

/// Le raccourci de votre dossier Démarrage qui porte ce nom (un nom de fichier seul).
pub fn raccourci_utilisateur(nom: &str) -> Option<PathBuf> {
    if nom.is_empty() || nom.contains(['\\', '/', ':']) || nom == "." || nom == ".." {
        return None;
    }
    let dossier = dossiers_demarrage().0?;
    Some(dossier.join(nom))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absence_jamais_dite_sur_un_disque_qui_peut_manquer() {
        let fixe = |l: char| l == 'C';
        assert!(absence_constatable(Path::new(r"C:\Prog\x.exe"), &fixe));
        // Clé USB, lecteur réseau, lettre absente : `disque_fixe` faux.
        assert!(!absence_constatable(Path::new(r"E:\Outils\x.exe"), &fixe));
        assert!(!absence_constatable(Path::new(r"\\serveur\partage\x.exe"), &fixe));
        assert!(!absence_constatable(Path::new(r"x.exe"), &fixe));
        assert!(!absence_constatable(Path::new(r"%ProgramFiles%\x.exe"), &fixe));
        for sync in [r"C:\Users\U\OneDrive\x.exe", r"C:\Users\U\Dropbox\x.exe", r"C:\Users\U\Google Drive\x.exe"] {
            assert!(!absence_constatable(Path::new(sync), &fixe), "{sync}");
        }
    }

    #[test]
    fn retrait_par_source() {
        assert_eq!(Source::HkcuRun.retrait(), Retrait::Clean);
        assert_eq!(Source::HkcuDossier.retrait(), Retrait::Clean);
        assert_eq!(Source::HklmRun.retrait(), Retrait::ALaMain);
        assert_eq!(Source::Tache.retrait(), Retrait::ALaMain);
        assert_eq!(Source::Strategie.retrait(), Retrait::Aucun);
        assert!(commandes_retrait(Source::Strategie, "x", None).is_empty());
        let c = commandes_retrait(Source::HklmRun, "Outil & 100%", None);
        assert_eq!(c[1], r"reg delete 'HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run' /v 'Outil & 100%' /f");
    }

    #[test]
    fn hexadecimal_aller_retour() {
        assert_eq!(depuis_hex(&hex(&[0, 1, 0xab, 0xff])), Some(vec![0, 1, 0xab, 0xff]));
        assert_eq!(depuis_hex("abc"), None);
        assert_eq!(depuis_hex("zz"), None);
    }

    #[test]
    fn raccourci_un_nom_seul() {
        assert!(raccourci_utilisateur(r"..\x.lnk").is_none());
        assert!(raccourci_utilisateur("a/b.lnk").is_none());
        assert!(raccourci_utilisateur("..").is_none());
    }

    #[test]
    fn decodage_comme_le_gestionnaire_des_taches() {
        assert_eq!(etat_approbation(None), Etat::Activee);
        assert_eq!(etat_approbation(Some(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])), Etat::Activee);
        assert_eq!(etat_approbation(Some(&[6, 0, 0, 0])), Etat::Activee);
        assert_eq!(etat_approbation(Some(&[3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8])), Etat::Desactivee);
        assert_eq!(etat_approbation(Some(&[7])), Etat::Desactivee);
        // Valeurs non documentées : état inconnu, jamais deviné.
        assert_eq!(etat_approbation(Some(&[4, 0, 0, 0])), Etat::Inconnu);
        assert_eq!(etat_approbation(Some(&[])), Etat::Inconnu);
        assert_eq!(etat_approbation(Some(&[0, 0, 0, 0])), Etat::Inconnu);
    }

    #[test]
    fn encodage() {
        let d = valeur_approbation(false, 0x0102_0304_0506_0708);
        assert_eq!(d[..4], [3, 0, 0, 0]);
        assert_eq!(d[4..], 0x0102_0304_0506_0708u64.to_le_bytes());
        assert_eq!(etat_approbation(Some(&d)), Etat::Desactivee);
        let a = valeur_approbation(true, 123);
        assert_eq!(a, [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(etat_approbation(Some(&a)), Etat::Activee);
    }

    #[test]
    fn sources_fermees() {
        for s in Source::TOUTES {
            assert_eq!(Source::depuis_nom(s.nom()), Some(s));
        }
        assert_eq!(Source::depuis_nom("hklm-run;calc"), None);
        assert_eq!(Source::HklmRun32.approbation().unwrap().1, format!(r"{APPROUVE}\Run32"));
        assert!(Source::Tache.approbation().is_none() && Source::Strategie.approbation().is_none());
        assert!(Source::HkcuRun.reglable_par_clean() && Source::HkcuDossier.reglable_par_clean());
        for s in [Source::HklmRun, Source::HklmRun32, Source::HklmDossier, Source::Strategie, Source::Tache] {
            assert!(!s.reglable_par_clean(), "{s:?}");
            assert!(s.ailleurs().is_some());
            assert!(regler(s, "x", false, 0).is_err(), "jamais d'écriture hors de l'utilisateur");
        }
    }

    #[test]
    fn cibles() {
        let tout = |_: &Path| true;
        assert_eq!(cible(r#""C:\Prog\A\a.exe" --min"#, &tout), Some(PathBuf::from(r"C:\Prog\A\a.exe")));
        let existe = |p: &Path| p == Path::new(r"C:\Program Files\Mon Appli\app.exe");
        assert_eq!(
            cible(r"C:\Program Files\Mon Appli\app.exe -startup", &existe),
            Some(PathBuf::from(r"C:\Program Files\Mon Appli\app.exe"))
        );
        assert!(cible("rundll32.exe x.dll,Point", &tout).unwrap().ends_with(r"System32\rundll32.exe"));
        assert_eq!(cible("", &tout), None);
    }

    #[test]
    fn catalogue_de_conseils() {
        let regles = conseils().unwrap();
        assert!(regles.len() >= 40, "{} règles", regles.len());
        let r =
            reconnaitre(&regles, Some(Path::new(r"C:\Jeux\Steam\steam.exe")), r#""C:\Jeux\Steam\steam.exe" -silent"#);
        assert_eq!(r.map(|r| r.niveau), Some(Niveau::Desactivable));
        // `Update.exe` n'est reconnu comme Discord que si la commande le dit.
        let squirrel = Path::new(r"C:\U\AppData\Local\Discord\Update.exe");
        assert_eq!(
            reconnaitre(&regles, Some(squirrel), "Update.exe --processStart Discord.exe").map(|r| r.nom.as_str()),
            Some("Discord")
        );
        assert!(reconnaitre(&regles, Some(squirrel), "Update.exe --processStart Autre.exe").is_none());
        assert_eq!(
            reconnaitre(&regles, Some(Path::new(r"C:\x\OneDrive.exe")), "").map(|r| r.niveau),
            Some(Niveau::AGarder)
        );
        let (niveau, conseil, _) = conseiller(&regles, Some(Path::new(r"C:\absent\x.exe")), false, "");
        assert_eq!(niveau, Niveau::Desactivable);
        assert!(conseil.contains("plus rien"));
        assert_eq!(conseiller(&regles, Some(Path::new(r"C:\x\inconnu.exe")), true, "").0, Niveau::AVousDeVoir);
    }

    #[test]
    fn composant_de_windows_jamais_reglable() {
        let regles = conseils().unwrap();
        let racine = std::env::var("SystemRoot").unwrap();
        let b = Brute {
            source: Source::HklmRun,
            nom: "SecurityHealth".into(),
            commande: format!(r"{racine}\System32\SecurityHealthSystray.exe"),
            cible: Some(PathBuf::from(format!(r"{racine}\System32\SecurityHealthSystray.exe"))),
            etat: Etat::Activee,
            declencheurs: Vec::new(),
            pour_tous: true,
        };
        let e = completer(b, &regles, &|_| true, &|_| None);
        assert!(e.systeme && !e.reglable());
        assert_eq!(e.id, "hklm-run:SecurityHealth");

        // Un hôte de Windows est jugé sur ce qu'il lance.
        let hote = |commande: &str| Brute {
            source: Source::HkcuRun,
            nom: "x".into(),
            commande: commande.into(),
            cible: Some(PathBuf::from(format!(r"{racine}\System32\rundll32.exe"))),
            etat: Etat::Activee,
            declencheurs: Vec::new(),
            pour_tous: false,
        };
        let e = completer(hote(r#"rundll32.exe "C:\Prog\Outil\outil.dll",Demarrer"#), &regles, &|_| true, &|_| None);
        assert_eq!(e.cible, Some(PathBuf::from(r"C:\Prog\Outil\outil.dll")));
        assert!(!e.systeme && e.reglable());
        let ps = Brute {
            cible: Some(PathBuf::from(format!(r"{racine}\System32\WindowsPowerShell\v1.0\powershell.exe"))),
            ..hote("")
        };
        let cache = Brute { commande: "powershell.exe -WindowStyle Hidden -Command Start-Truc".into(), ..ps.clone() };
        let e = completer(cache, &regles, &|_| true, &|_| None);
        assert!(e.script_inconnu && !e.systeme && e.niveau == Niveau::AVousDeVoir);
        let script = Brute { commande: r"powershell.exe -File C:\Scripts\demarrer.ps1".into(), ..ps };
        let e = completer(script, &regles, &|_| true, &|_| None);
        assert_eq!(e.cible, Some(PathBuf::from(r"C:\Scripts\demarrer.ps1")));

        // État inconnu : pas d'interrupteur.
        let inconnu = Brute { etat: Etat::Inconnu, ..hote(r#"rundll32.exe "C:\Prog\Outil\outil.dll",X"#) };
        assert!(!completer(inconnu, &regles, &|_| true, &|_| None).reglable());
    }

    #[test]
    fn lecture_reelle_en_lecture_seule() {
        // Lit le registre, les dossiers Démarrage et les tâches de ce PC, sans rien écrire.
        let (entrees, erreur) = lire(&std::sync::atomic::AtomicBool::new(false)).unwrap();
        assert_eq!(erreur, None);
        for e in &entrees {
            assert!(!e.id.is_empty() && !e.nom_affiche.is_empty());
        }
    }

    #[test]
    fn taches_lues_depuis_le_json() {
        let json = serde_json::json!([
            {"chemin": r"\Éditeur\Mise à jour", "etat": "Ready", "exe": r"C:\Prog\maj.exe", "arguments": "/c",
             "declencheurs": ["MSFT_TaskLogonTrigger", "MSFT_TaskDailyTrigger"], "utilisateur": "", "groupe": "S-1-5-4"},
            {"chemin": r"\Outil", "etat": "Disabled", "exe": "", "arguments": "",
             "declencheurs": "MSFT_TaskLogonTrigger", "utilisateur": "moi", "groupe": ""},
            {"chemin": "", "etat": "Ready"}
        ]);
        let t = taches_depuis_json_de(json, "moi");
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].declencheurs, ["ouverture de session", "chaque jour"]);
        assert!(t[0].pour_tous && t[0].etat == Etat::Activee);
        assert_eq!(t[0].commande, r#""C:\Prog\maj.exe" /c"#);
        assert_eq!(t[1].etat, Etat::Desactivee);
        let guillemets =
            serde_json::json!({"chemin": r"\G", "etat": "Ready", "exe": r#""""C:\P\a.exe""""#, "arguments": "-b"});
        let g = &taches_depuis_json(guillemets)[0];
        assert_eq!(g.cible.as_deref(), Some(std::path::Path::new(r"C:\P\a.exe")));
        assert_eq!(g.commande, r#""C:\P\a.exe" -b"#);
        assert!(!t[1].pour_tous && t[1].cible.is_none());
        // Un objet seul (PowerShell n'en fait pas une liste) est lu aussi.
        let seul = serde_json::json!({"chemin": r"\Seul", "etat": "Ready", "exe": "a.exe"});
        assert_eq!(taches_depuis_json(seul).len(), 1);
    }

    #[test]
    fn reglage_par_source() {
        assert_eq!(Source::HkcuRun.reglage(false), Reglage::Clean);
        assert_eq!(Source::HkcuDossier.reglage(false), Reglage::Clean);
        assert_eq!(Source::Tache.reglage(false), Reglage::Tache);
        assert_eq!(Source::Tache.reglage(true), Reglage::Administrateur);
        for s in [Source::HklmRun, Source::HklmRun32, Source::HklmDossier] {
            assert_eq!(s.reglage(true), Reglage::Administrateur);
        }
        assert_eq!(Source::Strategie.reglage(true), Reglage::Aucun);
        assert!(compte_de(r"PC\Moi", "moi") && compte_de("moi", "Moi"));
        assert!(!compte_de("SYSTEM", "moi") && !compte_de("", "moi") && !compte_de("moi", ""));
    }

    #[test]
    fn taches_de_windows_jamais_reglees() {
        assert!(tache_permise(r"\Éditeur\Mise à jour"));
        for t in [r"\Microsoft\Windows\Defrag", r"\microsoft\x", "Sans barre", r#"\a\"b""#, "\\a\nb"] {
            assert!(!tache_permise(t), "{t}");
        }
    }

    #[test]
    fn verrous_du_catalogue() {
        let regles = conseils().unwrap();
        let verrouillees: Vec<&str> = regles.iter().filter(|r| r.verrou).map(|r| r.nom.as_str()).collect();
        assert!(verrouillees.contains(&"Antivirus") && verrouillees.contains(&"Pavé tactile"), "{verrouillees:?}");
        let b = |exe: &str| Brute {
            source: Source::HklmRun,
            nom: "x".into(),
            commande: format!(r#""C:\Prog\{exe}""#),
            cible: Some(PathBuf::from(format!(r"C:\Prog\{exe}"))),
            etat: Etat::Activee,
            declencheurs: Vec::new(),
            pour_tous: true,
        };
        let e = completer(b("avastui.exe"), &regles, &|_| true, &|_| None);
        assert!(e.verrouille && !e.reglable() && e.reglage == Reglage::Administrateur);
        let e = completer(b("steam.exe"), &regles, &|_| true, &|_| None);
        assert!(!e.verrouille && e.reglable());
    }

    #[test]
    fn script_des_taches_en_lecture_seule() {
        for verbe in crate::powershell::VERBES_INTERDITS {
            assert!(!SCRIPT_TACHES.contains(verbe), "{verbe}");
        }
    }
}
