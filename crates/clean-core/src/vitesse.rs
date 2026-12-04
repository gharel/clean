//! Vitesse du PC (spec 015) : ce qui ralentit vraiment un PC sous Windows 11, mesuré sans droits
//! et en lecture seule.
//!
//! Clean ne change ici **aucun réglage** : chaque point dit ce qui a été mesuré, pourquoi cela
//! compte et quel outil de Windows ouvrir pour le régler. Pas de note, pas de pourcentage
//! d'« optimisation » : quatre verdicts, dont « Non lu », qui n'est jamais présenté comme
//! « En ordre ». Chaque seuil est écrit ici et dans la spec.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::{format, powershell};

/// Lecture de tout sauf les processus : chaque partie est protégée, une erreur la laisse vide
/// (« Non lu ») sans arrêter les autres. Les dates partent en secondes depuis 1970.
const SCRIPT_BASE: &str = r#"$r = @{}
function Lire($bloc) { try { & $bloc } catch { $null } }
$os = Lire { Get-CimInstance Win32_OperatingSystem }
if ($os) {
  $r.depuis_demarrage = [int64]((Get-Date) - $os.LastBootUpTime).TotalSeconds
  $r.memoire_totale = [int64]$os.TotalVisibleMemorySize * 1024
  $r.memoire_libre = [int64]$os.FreePhysicalMemory * 1024
}
$cs = Lire { Get-CimInstance Win32_ComputerSystem }
if ($cs) { $r.logiques = [int]$cs.NumberOfLogicalProcessors; $r.echange_auto = [bool]$cs.AutomaticManagedPagefile }
$r.echanges = Lire { ,@(Get-CimInstance Win32_PageFileUsage | ForEach-Object { @{ taille = [int64]$_.AllocatedBaseSize; pic = [int64]$_.PeakUsage } }) }
$r.echanges_fixes = Lire { ,@(Get-CimInstance Win32_PageFileSetting | ForEach-Object { @{ initiale = [int64]$_.InitialSize; maximale = [int64]$_.MaximumSize } }) }
$r.echanges_declares = Lire { ,@((Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management').PagingFiles | Where-Object { $_ } | ForEach-Object { [string]$_ }) }
$r.redemarrage_attendu = Lire { (Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired') -or (Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending') }
$r.demarrage_rapide = Lire { [int](Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power').HiberbootEnabled }
$p = Lire { Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes' }
if ($p) { $r.alimentation = @{ plan = [string]$p.ActivePowerScheme; secteur = [string]$p.ActiveOverlayAcPowerScheme; batterie = [string]$p.ActiveOverlayDcPowerScheme } }
$r.source = Lire { Add-Type -AssemblyName System.Windows.Forms; [string][System.Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus }
$t = Lire { Get-ScheduledTask -TaskPath '\Microsoft\Windows\Defrag\' -TaskName 'ScheduledDefrag' }
if ($t) {
  $i = Lire { $t | Get-ScheduledTaskInfo }
  $d = $null
  if ($i -and $i.LastRunTime -and $i.LastRunTime.Year -ge 2000) { $d = [DateTimeOffset]::new($i.LastRunTime).ToUnixTimeSeconds() }
  $r.optimisation = @{ etat = [string]$t.State; derniere = $d }
}
$r.antivirus = Lire { ,@(Get-CimInstance -Namespace root/SecurityCenter2 -ClassName AntiVirusProduct | ForEach-Object {
  $a = $_
  $vu = Lire { [DateTimeOffset]::Parse($a.timestamp, [Globalization.CultureInfo]::InvariantCulture).ToUnixTimeSeconds() }
  @{ nom = [string]$a.displayName; etat = [int64]$a.productState; vu = $vu }
}) }
$m = Lire { Get-MpComputerStatus }
if ($m) { $r.defender = @{ mode = [string]$m.AMRunningMode; temps_reel = [bool]$m.RealTimeProtectionEnabled } }
$r.disque_systeme = Lire {
  $n = [string](Get-Partition -DriveLetter $env:SystemDrive.TrimEnd(':')).DiskNumber
  [string](Get-PhysicalDisk | Where-Object { [string]$_.DeviceId -eq $n }).MediaType
}
"#;

/// Deux lectures des compteurs de chaque processus, à 3 s d'écart : le temps de processeur et le
/// jeu de travail privé (le chiffre « Mémoire » du Gestionnaire des tâches). Le PowerShell de la
/// mesure est exclu ici, Clean dans [`programmes`].
const SCRIPT_PROCESSUS: &str = r#"$a = Lire { Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property Name, IDProcess, PercentProcessorTime, Timestamp_Sys100NS }
Start-Sleep -Milliseconds 3000
$b = Lire { Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property Name, IDProcess, PercentProcessorTime, WorkingSetPrivate, Timestamp_Sys100NS }
if ($a -and $b) {
  $avant = @{}
  foreach ($x in $a) { $avant["$($x.IDProcess):$($x.Name)"] = $x }
  $ta = ($a | Where-Object Name -eq '_Total' | Select-Object -First 1).Timestamp_Sys100NS
  $tb = ($b | Where-Object Name -eq '_Total' | Select-Object -First 1).Timestamp_Sys100NS
  $r.duree = [int64]($tb - $ta)
  $r.processus = @(foreach ($x in $b) {
    if ($x.Name -eq '_Total' -or $x.IDProcess -eq 0 -or $x.IDProcess -eq $PID) { continue }
    $y = $avant["$($x.IDProcess):$($x.Name)"]
    $c = 0
    if ($y) { $c = [int64]($x.PercentProcessorTime - $y.PercentProcessorTime) }
    @{ nom = [string]$x.Name; cpu = $c; memoire = [int64]$x.WorkingSetPrivate }
  })
}
"#;

const SCRIPT_FIN: &str = "ConvertTo-Json -InputObject $r -Depth 4 -Compress";

/// Le script complet. Constant : aucun texte venu de la fenêtre n'y entre.
pub fn script(processus: bool) -> String {
    format!("{SCRIPT_BASE}{}{SCRIPT_FIN}", if processus { SCRIPT_PROCESSUS } else { "" })
}

// --- Seuils (spec 015) ---------------------------------------------------------------------------

const GO: u64 = 1024 * 1024 * 1024;
const JOUR: u64 = 86_400;

/// Redémarrage : « À vous de voir » à partir de 30 jours.
pub const JOURS_SANS_REDEMARRAGE: u64 = 30;
/// Mémoire : « À régler » à 85 % d'occupation et moins de 3 Go disponibles.
pub const MEMOIRE_PLEINE: u64 = 85;
pub const MEMOIRE_DISPONIBLE: u64 = 3 * GO;
/// Mémoire modeste : 8 Go ou moins (conseil d'en ajouter).
pub const MEMOIRE_MODESTE: u64 = 8 * GO;
/// Beaucoup de mémoire : sans fichier d'échange, « À vous de voir » plutôt que « À régler ».
pub const MEMOIRE_GRANDE: u64 = 32 * GO;
/// Processeur : un programme au-dessus de 25 % de la machine pendant la mesure (jamais « À régler »).
pub const PROCESSEUR_OCCUPE: f64 = 25.0;
/// Place libre : « À régler » sous 10 Go, ou sous 10 % du volume et 50 Go.
pub const PLACE_MINIMUM: u64 = 10 * GO;
pub const PLACE_POURCENT: u64 = 10;
pub const PLACE_PLAFOND: u64 = 50 * GO;
/// Fichier d'échange de taille fixe : « À régler » quand son pic atteint 90 % de sa taille.
pub const ECHANGE_PLEIN: u64 = 90;
/// Antivirus : muet depuis plus de 30 jours, peut-être un reste de désinstallation.
pub const ANTIVIRUS_MUET: u64 = 30 * JOUR;

/// Processus de Windows qui travaillent par moments : antivirus, indexation, mises à jour.
const TACHES_DE_WINDOWS: [&str; 10] = [
    "msmpeng",
    "mpdefendercoreservice",
    "nissrv",
    "tiworker",
    "trustedinstaller",
    "searchindexer",
    "searchprotocolhost",
    "searchfilterhost",
    "mousocoreworker",
    "wuauclt",
];

/// Clean lui-même (l'appli et la ligne de commande) : exclu de la mesure.
const CLEAN: [&str; 2] = ["clean-app", "clean"];

/// Le service WMI répond à la mesure elle-même : son processeur n'est pas compté (sa mémoire, si).
const SERVICE_DE_MESURE: &str = "wmiprvse";

// --- Relevé --------------------------------------------------------------------------------------

/// Un programme, tous ses processus réunis (comme le Gestionnaire des tâches).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Programme {
    pub nom: String,
    pub processus: u32,
    /// Jeu de travail privé, en octets.
    pub memoire: u64,
    /// Part du processeur pendant la mesure, en pour cent de toute la machine.
    pub processeur: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Alimentation {
    pub plan: Option<String>,
    pub secteur: Option<String>,
    pub batterie: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Antivirus {
    pub nom: String,
    pub etat: u64,
    /// Dernier signe de vie donné au Centre de sécurité (secondes depuis 1970).
    pub vu: Option<u64>,
}

/// Ce que le script a lu ; `None` partout où Windows n'a pas répondu.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Releve {
    pub depuis_demarrage: Option<u64>,
    pub redemarrage_attendu: Option<bool>,
    pub demarrage_rapide: Option<bool>,
    pub memoire_totale: Option<u64>,
    pub memoire_libre: Option<u64>,
    pub echange_auto: Option<bool>,
    /// (taille, pic) de chaque fichier d'échange, en octets.
    pub echanges: Option<Vec<(u64, u64)>>,
    /// (initiale, maximale) de chaque fichier d'échange réglé à la main, en octets ; (0, 0) quand
    /// Windows gère sa taille.
    pub echanges_fixes: Option<Vec<(u64, u64)>>,
    /// Valeur `PagingFiles` : vide quand il n'y a aucun fichier d'échange.
    pub echanges_declares: Option<Vec<String>>,
    pub alimentation: Option<Alimentation>,
    /// `Some(true)` sur secteur, `Some(false)` sur batterie.
    pub branche: Option<bool>,
    /// État de la tâche d'optimisation des disques et sa dernière exécution (secondes depuis 1970).
    pub optimisation: Option<(String, Option<u64>)>,
    pub antivirus: Option<Vec<Antivirus>>,
    /// Protection en temps réel de Microsoft Defender en mode normal (actif lui-même).
    pub defender_actif: Option<bool>,
    pub disque_systeme: Option<String>,
    /// Programmes mesurés, du plus gros en mémoire au plus petit ; `None` sans la mesure.
    pub programmes: Option<Vec<Programme>>,
}

fn entier(v: &Value, cle: &str) -> Option<u64> {
    let x = v.get(cle)?;
    x.as_u64().or_else(|| x.as_i64().map(|i| i.max(0) as u64)).or_else(|| x.as_f64().map(|f| f.max(0.0) as u64))
}

fn texte(v: &Value, cle: &str) -> Option<String> {
    v.get(cle).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(str::to_lowercase)
}

/// `None` si la clé manque ou vaut `null` ; une liste sinon (PowerShell rend un objet seul).
fn liste(v: &Value, cle: &str) -> Option<Vec<Value>> {
    v.get(cle).filter(|x| !x.is_null()).map(|x| powershell::liste(x.clone()))
}

fn mo(v: &Value, cle: &str) -> u64 {
    entier(v, cle).unwrap_or(0).saturating_mul(1024 * 1024)
}

/// Réunit les processus par nom (« chrome#3 » → « chrome ») et calcule leur part du processeur.
fn programmes(v: &Value) -> Option<Vec<Programme>> {
    let processus = liste(v, "processus")?;
    let duree = entier(v, "duree").filter(|&d| d > 0)? as f64;
    let logiques = entier(v, "logiques").filter(|&l| l > 0).unwrap_or(1) as f64;
    let mut reunis: Vec<Programme> = Vec::new();
    for p in &processus {
        let Some(nom) = p.get("nom").and_then(Value::as_str) else { continue };
        let nom = nom.split('#').next().unwrap_or(nom).trim();
        if nom.is_empty() || nom.eq_ignore_ascii_case("idle") || CLEAN.iter().any(|c| nom.eq_ignore_ascii_case(c)) {
            continue;
        }
        let part = entier(p, "cpu").unwrap_or(0) as f64 / duree / logiques * 100.0;
        let memoire = entier(p, "memoire").unwrap_or(0);
        match reunis.iter_mut().find(|r| r.nom.eq_ignore_ascii_case(nom)) {
            Some(r) => {
                r.processus += 1;
                r.memoire += memoire;
                r.processeur += part;
            }
            None => reunis.push(Programme { nom: nom.to_string(), processus: 1, memoire, processeur: part }),
        }
    }
    reunis.sort_by(|a, b| b.memoire.cmp(&a.memoire).then_with(|| a.nom.cmp(&b.nom)));
    Some(reunis)
}

/// Le JSON du script, champ par champ.
pub fn depuis_json(v: &Value) -> Releve {
    Releve {
        depuis_demarrage: entier(v, "depuis_demarrage"),
        redemarrage_attendu: v.get("redemarrage_attendu").and_then(Value::as_bool),
        demarrage_rapide: entier(v, "demarrage_rapide").map(|x| x == 1),
        memoire_totale: entier(v, "memoire_totale").filter(|&t| t > 0),
        memoire_libre: entier(v, "memoire_libre"),
        echange_auto: v.get("echange_auto").and_then(Value::as_bool),
        echanges: liste(v, "echanges").map(|l| l.iter().map(|e| (mo(e, "taille"), mo(e, "pic"))).collect()),
        echanges_fixes: liste(v, "echanges_fixes")
            .map(|l| l.iter().map(|e| (mo(e, "initiale"), mo(e, "maximale"))).collect()),
        echanges_declares: liste(v, "echanges_declares")
            .map(|l| l.iter().filter_map(Value::as_str).map(str::to_string).collect()),
        alimentation: v.get("alimentation").filter(|a| a.is_object()).map(|a| Alimentation {
            plan: texte(a, "plan"),
            secteur: texte(a, "secteur"),
            batterie: texte(a, "batterie"),
        }),
        branche: texte(v, "source").and_then(|s| match s.as_str() {
            "online" => Some(true),
            "offline" => Some(false),
            _ => None,
        }),
        optimisation: v
            .get("optimisation")
            .and_then(|o| Some((texte(o, "etat")?, entier(o, "derniere").filter(|&d| d > 0)))),
        antivirus: liste(v, "antivirus").map(|l| {
            l.iter()
                .filter_map(|a| {
                    let nom = a.get("nom").and_then(Value::as_str)?.trim().to_string();
                    Some(Antivirus { nom, etat: entier(a, "etat")?, vu: entier(a, "vu").filter(|&d| d > 0) })
                })
                .collect()
        }),
        defender_actif: v.get("defender").filter(|d| d.is_object()).map(|d| {
            texte(d, "mode").as_deref() == Some("normal") && d.get("temps_reel").and_then(Value::as_bool) == Some(true)
        }),
        disque_systeme: texte(v, "disque_systeme"),
        programmes: programmes(v),
    }
}

/// Mesure ce PC (quelques secondes, lecture seule, sans droits). `processus` : avec la mesure de
/// 3 s du processeur et de la mémoire de chaque programme.
pub fn lire(processus: bool, annule: &AtomicBool) -> Result<Releve, String> {
    let json = powershell::lire(&script(processus), Duration::from_secs(90), annule).map_err(|e| e.to_string())?;
    Ok(depuis_json(&json))
}

// --- Constats ------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    ARegler,
    AVousDeVoir,
    NonLu,
    EnOrdre,
}

/// Le bouton d'un point : un outil de Windows (nom de la liste fermée de [`crate::outils`]) ou un
/// écran de Clean (`ecran:<nom>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Action {
    pub libelle: &'static str,
    pub outil: &'static str,
}

/// Une jauge (spec 017) : la part mesurée et le seuil de Clean, sur la même échelle de 0 à 1.
/// Seulement quand un nombre a été lu ; jamais une note.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Jauge {
    pub part: f64,
    pub seuil: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Constat {
    pub id: &'static str,
    pub nom: &'static str,
    pub verdict: Verdict,
    /// Ce qui a été mesuré, en une phrase.
    pub valeur: String,
    /// Pourquoi cela compte, ou quoi faire ; vide quand il n'y a rien à ajouter.
    pub phrase: String,
    /// Le seuil appliqué, montré dans le détail.
    pub seuil: &'static str,
    pub action: Option<Action>,
    /// Les programmes qui occupent le plus (mémoire ou processeur).
    pub programmes: Vec<Programme>,
    /// La mesure et son seuil en jauge, quand un nombre existe (mémoire, disque, fichier d'échange fixe).
    pub jauge: Option<Jauge>,
}

/// Ce que le script ne lit pas : la place libre (déjà mesurée par Clean), le nombre de programmes
/// désactivables actifs au démarrage (spec 011), l'heure et le fuseau.
#[derive(Debug, Clone, Default)]
pub struct Externes {
    /// (volume, libre, total).
    pub place: Option<(String, u64, u64)>,
    pub desactivables: Option<usize>,
    /// Secondes depuis 1970.
    pub maintenant: u64,
    /// Minutes à ajouter à l'UTC (heure locale), pour les dates.
    pub decalage: i64,
}

fn constat(id: &'static str, nom: &'static str, seuil: &'static str) -> Constat {
    Constat {
        id,
        nom,
        verdict: Verdict::NonLu,
        valeur: String::new(),
        phrase: String::new(),
        seuil,
        action: None,
        programmes: Vec::new(),
        jauge: None,
    }
}

/// `part / total`, bornée entre 0 et 1 ; 0 pour un total nul.
fn fraction(part: u64, total: u64) -> f64 {
    if total == 0 { 0.0 } else { (part as f64 / total as f64).clamp(0.0, 1.0) }
}

fn pluriel(n: u64, un: &str, plusieurs: &str) -> String {
    format!("{}\u{a0}{}", format::nombre(n), if n > 1 { plusieurs } else { un })
}

fn pourcent(part: u64, total: u64) -> u64 {
    part.saturating_mul(100).saturating_add(total / 2).checked_div(total).unwrap_or(0)
}

fn anciennete(secondes: u64) -> String {
    match secondes {
        s if s < 3600 => "moins d'une heure".to_string(),
        s if s < 2 * JOUR => pluriel(s / 3600, "heure", "heures"),
        s => pluriel(s / JOUR, "jour", "jours"),
    }
}

fn redemarrage(r: &Releve) -> Constat {
    let mut c = constat(
        "redemarrage",
        "Redémarrage",
        "À régler quand une mise à jour de Windows attend un redémarrage\u{a0}; à vous de voir à partir de 30\u{a0}jours sans redémarrage.",
    );
    let Some(depuis) = r.depuis_demarrage else {
        c.valeur = "Date du dernier démarrage non communiquée par Windows.".into();
        return c;
    };
    let attendu = r.redemarrage_attendu == Some(true);
    let ancien = depuis >= JOURS_SANS_REDEMARRAGE * JOUR;
    c.valeur = format!("Dernier démarrage il y a {}.", anciennete(depuis));
    let mut phrases = Vec::new();
    if attendu {
        phrases.push("Des mises à jour de Windows s'appliqueront au prochain redémarrage.");
        c.action = Some(Action { libelle: "Ouvrir Windows Update", outil: "windows-update-accueil" });
    } else if ancien {
        phrases.push("Un redémarrage remet Windows à zéro et applique les changements en attente.");
    }
    if (attendu || ancien) && r.demarrage_rapide == Some(true) {
        phrases.push("Avec le démarrage rapide, «\u{a0}Arrêter\u{a0}» ne remet pas Windows à zéro\u{a0}; «\u{a0}Redémarrer\u{a0}», si.");
    }
    c.phrase = phrases.join(" ");
    c.verdict = if attendu {
        Verdict::ARegler
    } else if ancien {
        Verdict::AVousDeVoir
    } else {
        Verdict::EnOrdre
    };
    c
}

fn memoire(r: &Releve) -> Constat {
    let mut c = constat(
        "memoire",
        "Mémoire",
        "À régler à partir de 85\u{a0}% de mémoire occupée et moins de 3\u{a0}Go disponibles.",
    );
    let (Some(totale), Some(libre)) = (r.memoire_totale, r.memoire_libre) else {
        c.valeur = "Occupation de la mémoire non communiquée par Windows.".into();
        return c;
    };
    let utilisee = totale.saturating_sub(libre);
    let part = pourcent(utilisee, totale);
    c.valeur = format!(
        "Mémoire utilisée\u{a0}: {} sur {} ({}\u{a0}%).",
        format::taille(utilisee),
        format::taille(totale),
        part
    );
    c.programmes = r.programmes.as_ref().map(|p| p.iter().take(5).cloned().collect()).unwrap_or_default();
    c.action = Some(Action { libelle: "Ouvrir le Gestionnaire des tâches", outil: "gestionnaire-processus" });
    c.jauge = Some(Jauge { part: fraction(utilisee, totale), seuil: Some(MEMOIRE_PLEINE as f64 / 100.0) });
    if part >= MEMOIRE_PLEINE && libre < MEMOIRE_DISPONIBLE {
        c.verdict = Verdict::ARegler;
        c.phrase = "Quand la mémoire est pleine, Windows déplace des données sur le disque et tout ralentit\u{a0}: \
                    fermez les programmes dont vous n'avez pas besoin."
            .into();
        if totale <= MEMOIRE_MODESTE {
            c.phrase.push_str(" Si votre modèle le permet, ajouter de la mémoire est le gain le plus net.");
        }
    } else {
        c.verdict = Verdict::EnOrdre;
    }
    c
}

fn processeur(r: &Releve) -> Constat {
    let mut c = constat(
        "processeur",
        "Processeur",
        "Mesuré pendant 3\u{a0}secondes\u{a0}: jamais «\u{a0}À régler\u{a0}» sur un instantané\u{a0}; à vous de voir au-dessus de 25\u{a0}% pour un programme.",
    );
    let Some(programmes) = &r.programmes else {
        c.valeur = "Activité du processeur non communiquée par Windows.".into();
        return c;
    };
    let comptes = || programmes.iter().filter(|p| !p.nom.eq_ignore_ascii_case(SERVICE_DE_MESURE));
    let total: f64 = comptes().map(|p| p.processeur).sum::<f64>().min(100.0);
    let mut actifs: Vec<Programme> = comptes().filter(|p| p.processeur >= 0.5).cloned().collect();
    actifs.sort_by(|a, b| b.processeur.total_cmp(&a.processeur));
    actifs.truncate(5);
    c.valeur = format!("Processeur occupé à {}\u{a0}% pendant la mesure.", total.round() as u64);
    c.verdict = Verdict::EnOrdre;
    if let Some(premier) = actifs.first().filter(|p| p.processeur >= PROCESSEUR_OCCUPE) {
        c.verdict = Verdict::AVousDeVoir;
        c.phrase = if TACHES_DE_WINDOWS.contains(&premier.nom.to_ascii_lowercase().as_str()) {
            "Analyse ou mise à jour de Windows en cours\u{a0}: laissez-la finir.".to_string()
        } else {
            format!(
                "{} occupait {}\u{a0}% du processeur pendant la mesure\u{a0}; s'il continue, regardez-le dans le Gestionnaire des tâches.",
                premier.nom,
                premier.processeur.round() as u64
            )
        };
    }
    c.programmes = actifs;
    c.action = Some(Action { libelle: "Ouvrir le Gestionnaire des tâches", outil: "gestionnaire-processus" });
    c
}

/// Le type du disque de Windows : `Some(true)` pour un SSD, `Some(false)` pour un disque dur.
fn ssd(r: &Releve) -> Option<bool> {
    match r.disque_systeme.as_deref() {
        Some("ssd" | "4") => Some(true),
        Some("hdd" | "3") => Some(false),
        _ => None,
    }
}

fn disque(r: &Releve, x: &Externes) -> Constat {
    let mut c = constat(
        "disque",
        "Disque de Windows",
        "À régler sous 10\u{a0}Go libres, ou sous 10\u{a0}% du volume et 50\u{a0}Go\u{a0}; à vous de voir sur un disque dur.",
    );
    let Some((volume, libre, total)) = &x.place else {
        c.valeur = "Place libre du disque de Windows non lue.".into();
        return c;
    };
    let part = pourcent(*libre, *total);
    let support = match ssd(r) {
        Some(true) => ", sur un SSD",
        Some(false) => ", sur un disque dur",
        None => "",
    };
    c.valeur = format!("{} libres sur {volume} ({part}\u{a0}%){support}.", format::taille(*libre));
    // Le seuil en place libre : 10 Go au moins, 10 % du volume au plus jusqu'à 50 Go.
    let minimum = PLACE_MINIMUM.max((*total / 100 * PLACE_POURCENT).min(PLACE_PLAFOND));
    c.jauge = Some(Jauge {
        part: fraction(total.saturating_sub(*libre), *total),
        seuil: Some(1.0 - fraction(minimum, *total)),
    });
    if *libre < PLACE_MINIMUM || (part < PLACE_POURCENT && *libre < PLACE_PLAFOND) {
        c.verdict = Verdict::ARegler;
        c.phrase = "Windows a besoin de place pour ses mises à jour et son fichier d'échange.".into();
        c.action = Some(Action { libelle: "Ouvrir le nettoyage", outil: "ecran:vider" });
    } else if ssd(r) == Some(false) {
        c.verdict = Verdict::AVousDeVoir;
        c.phrase = "Passer à un SSD est le plus grand gain de vitesse possible.".into();
    } else {
        c.verdict = Verdict::EnOrdre;
    }
    if ssd(r) == Some(false) && c.verdict == Verdict::ARegler {
        c.phrase.push_str(" Passer à un SSD est le plus grand gain de vitesse possible.");
    }
    c
}

fn optimisation(r: &Releve, x: &Externes) -> Constat {
    let mut c = constat(
        "optimisation",
        "Optimisation des disques",
        "Optimisation planifiée désactivée\u{a0}: à régler sur un disque dur, à vous de voir sur un SSD.",
    );
    c.action = Some(Action { libelle: "Ouvrir Optimiser les lecteurs", outil: "optimiser-lecteurs" });
    let Some((etat, derniere)) = &r.optimisation else {
        c.valeur = "État de l'optimisation planifiée non communiqué par Windows.".into();
        return c;
    };
    let date = match derniere {
        Some(d) => format!(" Dernière fois le {}.", format::date(*d, x.decalage)),
        None => " Jamais faite.".to_string(),
    };
    match etat.as_str() {
        "disabled" | "1" => {
            c.valeur = format!("L'optimisation planifiée de Windows est arrêtée.{date}");
            if ssd(r) == Some(false) {
                c.verdict = Verdict::ARegler;
                c.phrase = "Sur un disque dur, les fichiers se fragmentent avec le temps.".into();
            } else {
                c.verdict = Verdict::AVousDeVoir;
                c.phrase =
                    "Sur un SSD, l'effet est faible\u{a0}: Windows envoie déjà le TRIM à chaque suppression.".into();
            }
        }
        "ready" | "running" | "queued" | "2" | "3" | "4" => {
            c.verdict = Verdict::EnOrdre;
            c.valeur = format!("L'optimisation planifiée de Windows est active.{date}");
        }
        _ => c.valeur = "État de l'optimisation planifiée non reconnu.".into(),
    }
    c
}

/// Modes de Windows 11 (curseur « Mode d'alimentation ») et plans classiques.
const MODE_EFFICACITE: &str = "961cc777-2547-4f9d-8174-7d86181b8a7a";
const MODE_EQUILIBRE: &str = "00000000-0000-0000-0000-000000000000";
const MODE_PERFORMANCES_ACCRUES: &str = "3af9b8d9-7c97-431d-ad78-34a8bfea439f";
const MODE_PERFORMANCES: &str = "ded574b5-45a0-4f42-8737-46345c09c238";
const PLAN_EQUILIBRE: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const PLAN_PERFORMANCES: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const PLAN_ECONOMIE: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
const PLAN_OPTIMALES: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

/// (libellé de Clean, est-ce un mode d'économie) ; `None` pour un plan du fabricant ou inconnu.
/// Le curseur de Windows 11 ne compte que si le plan actif est Équilibré.
fn mode(a: &Alimentation, branche: bool) -> Option<(&'static str, bool)> {
    match a.plan.as_deref()? {
        PLAN_PERFORMANCES | PLAN_OPTIMALES => Some(("Performances", false)),
        PLAN_ECONOMIE => Some(("Économie d'énergie", true)),
        PLAN_EQUILIBRE => {
            let curseur = if branche { a.secteur.as_deref() } else { a.batterie.as_deref() };
            match curseur {
                None | Some(MODE_EQUILIBRE | MODE_PERFORMANCES_ACCRUES) => Some(("Équilibré", false)),
                Some(MODE_EFFICACITE) => Some(("Économie d'énergie", true)),
                Some(MODE_PERFORMANCES) => Some(("Performances", false)),
                Some(_) => None,
            }
        }
        _ => None,
    }
}

fn alimentation(r: &Releve) -> Constat {
    let mut c =
        constat("alimentation", "Mode d'alimentation", "À vous de voir quand le PC est branché en mode d'économie.");
    c.action = Some(Action { libelle: "Ouvrir Alimentation", outil: "alimentation" });
    let (Some(a), Some(branche)) = (&r.alimentation, r.branche) else {
        c.valeur = "Mode d'alimentation non communiqué par Windows.".into();
        return c;
    };
    let Some((nom, economie)) = mode(a, branche) else {
        c.valeur = "Mode d'alimentation du fabricant ou personnalisé\u{a0}: Clean ne sait pas le juger.".into();
        return c;
    };
    c.valeur = format!("Mode\u{a0}: {nom}, {}.", if branche { "sur secteur" } else { "sur batterie" });
    if economie && branche {
        c.verdict = Verdict::AVousDeVoir;
        c.phrase = "Branché, ce mode bride le processeur pour économiser l'énergie.".into();
    } else {
        c.verdict = Verdict::EnOrdre;
    }
    c
}

fn echange(r: &Releve) -> Constat {
    let mut c = constat(
        "echange",
        "Fichier d'échange",
        "À régler sans fichier d'échange (à vous de voir avec 32\u{a0}Go de mémoire ou plus), ou quand le pic atteint 90\u{a0}% d'une taille fixe.",
    );
    c.action = Some(Action { libelle: "Ouvrir les options de performances", outil: "options-performances" });
    let Some(fichiers) = &r.echanges else {
        c.valeur = "Fichier d'échange non communiqué par Windows.".into();
        return c;
    };
    let taille: u64 = fichiers.iter().map(|f| f.0).sum();
    let pic: u64 = fichiers.iter().map(|f| f.1).sum();
    // Taille fixe : chaque fichier réglé à la main a une taille initiale égale à sa taille
    // maximale. Une taille (0, 0) ou une taille qui peut grandir : Windows la gère.
    let fixe = r.echange_auto != Some(true)
        && r.echanges_fixes.as_ref().is_some_and(|f| !f.is_empty() && f.iter().all(|&(i, m)| i > 0 && i == m));
    if r.echange_auto == Some(true) || (!fichiers.is_empty() && !fixe) {
        c.verdict = Verdict::EnOrdre;
        c.valeur = "Géré par Windows, qui l'agrandit au besoin.".into();
    } else if fichiers.is_empty() {
        // Aucun fichier en service : on ne le dit que si la déclaration est vide aussi.
        if r.echanges_declares.as_ref().is_some_and(Vec::is_empty) {
            c.valeur = "Aucun fichier d'échange.".into();
            c.phrase =
                "Sans fichier d'échange, un programme peut se fermer d'un coup quand la mémoire est pleine.".into();
            c.verdict = if r.memoire_totale.is_some_and(|t| t >= MEMOIRE_GRANDE) {
                Verdict::AVousDeVoir
            } else {
                Verdict::ARegler
            };
        } else {
            c.valeur = "Fichier d'échange déclaré mais pas en service\u{a0}: Clean ne sait pas le juger.".into();
        }
    } else {
        c.valeur = format!("Taille fixe de {}, pic à {}.", format::taille(taille), format::taille(pic));
        c.jauge = Some(Jauge { part: fraction(pic, taille), seuil: Some(ECHANGE_PLEIN as f64 / 100.0) });
        if pourcent(pic, taille) >= ECHANGE_PLEIN {
            c.verdict = Verdict::ARegler;
            c.phrase =
                "Le fichier d'échange est presque plein à son pic\u{a0}: laissez Windows gérer sa taille.".into();
        } else {
            c.verdict = Verdict::EnOrdre;
        }
    }
    c
}

/// Un antivirus est actif quand `productState & 0xF000 == 0x1000` (Centre de sécurité Windows).
pub fn antivirus_actif(etat: u64) -> bool {
    etat & 0xF000 == 0x1000
}

fn est_defender(nom: &str) -> bool {
    nom.to_lowercase().contains("defender")
}

fn antivirus(r: &Releve, x: &Externes) -> Constat {
    let mut c = constat(
        "antivirus",
        "Antivirus",
        "À régler sans antivirus actif, ou avec plusieurs antivirus actifs\u{a0}; à vous de voir si l'un d'eux n'a plus donné signe de vie depuis 30\u{a0}jours.",
    );
    c.action = Some(Action { libelle: "Ouvrir Sécurité Windows", outil: "securite" });
    let Some(liste) = &r.antivirus else {
        c.valeur = "Antivirus non communiqués par Windows.".into();
        return c;
    };
    let actifs: Vec<&Antivirus> = liste.iter().filter(|a| antivirus_actif(a.etat)).collect();
    // Muet : actif d'après le Centre de sécurité, mais sans signe de vie depuis 30 jours (Defender
    // en mode normal, avec sa protection en temps réel, ne l'est jamais).
    let muet = |a: &Antivirus| {
        !(est_defender(&a.nom) && r.defender_actif == Some(true))
            && a.vu.is_some_and(|vu| x.maintenant.saturating_sub(vu) > ANTIVIRUS_MUET)
    };
    match actifs.as_slice() {
        [] if r.defender_actif == Some(true) => {
            c.verdict = Verdict::EnOrdre;
            c.valeur = "Antivirus actif\u{a0}: Microsoft Defender.".into();
        }
        [] => {
            c.verdict = Verdict::ARegler;
            c.valeur = "Windows ne signale aucun antivirus actif.".into();
        }
        [seul] => {
            c.verdict = Verdict::EnOrdre;
            c.valeur = format!("Antivirus actif\u{a0}: {}.", seul.nom);
        }
        plusieurs => {
            let noms: Vec<&str> = plusieurs.iter().map(|a| a.nom.as_str()).collect();
            c.valeur = format!("Windows signale {}\u{a0}antivirus actifs\u{a0}: {}.", plusieurs.len(), noms.join(", "));
            if let Some(m) = plusieurs.iter().find(|a| muet(a)) {
                c.verdict = Verdict::AVousDeVoir;
                let date = m.vu.map(|vu| format::date(vu, x.decalage)).unwrap_or_default();
                c.phrase = format!(
                    "{} n'a plus donné signe de vie depuis le {date}\u{a0}: c'est peut-être un reste de désinstallation. \
                     Vérifiez dans Programmes, ou avec l'outil de retrait de son éditeur.",
                    m.nom
                );
            } else {
                c.verdict = Verdict::ARegler;
                c.phrase = "Deux antivirus qui surveillent en même temps se gênent. Si l'un ne vous sert plus, \
                            désinstallez-le dans Programmes ou avec l'outil de retrait de son éditeur."
                    .into();
            }
        }
    }
    c
}

fn demarrage(x: &Externes) -> Constat {
    let mut c = constat(
        "demarrage",
        "Démarrage",
        "À vous de voir dès qu'un programme désactivable se lance à l'ouverture de session.",
    );
    c.action = Some(Action { libelle: "Ouvrir Démarrage", outil: "ecran:demarrage" });
    let Some(n) = x.desactivables else {
        c.valeur = "Programmes au démarrage non lus.".into();
        return c;
    };
    if n > 0 {
        c.verdict = Verdict::AVousDeVoir;
        c.valeur = format!(
            "{} {} à l'ouverture de session.",
            pluriel(n as u64, "programme désactivable", "programmes désactivables"),
            if n > 1 { "se lancent" } else { "se lance" }
        );
        c.phrase = "Ils peuvent retarder l'affichage du bureau et occuper de la mémoire toute la journée.".into();
    } else {
        c.verdict = Verdict::EnOrdre;
        c.valeur = "Aucun programme désactivable ne se lance à l'ouverture de session.".into();
    }
    c
}

/// Les points de l'écran, du plus urgent au plus calme : À régler, À vous de voir, Non lu, En ordre ;
/// à verdict égal, dans l'ordre de la spec. Sans mesure des processus (bilan), pas de point
/// « Processeur ».
pub fn constats(r: &Releve, x: &Externes) -> Vec<Constat> {
    let mut tous = vec![redemarrage(r), memoire(r)];
    if r.programmes.is_some() {
        tous.push(processeur(r));
    }
    tous.extend([disque(r, x), optimisation(r, x), alimentation(r), echange(r), antivirus(r, x), demarrage(x)]);
    tous.sort_by_key(|c| c.verdict);
    tous
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MAINTENANT: u64 = 1_796_300_000;

    fn complet() -> Value {
        json!({
            "depuis_demarrage": 3 * JOUR,
            "redemarrage_attendu": false,
            "demarrage_rapide": 1,
            "memoire_totale": 16 * GO,
            "memoire_libre": 6 * GO,
            "logiques": 4,
            "echange_auto": false,
            "echanges": {"taille": 4096, "pic": 3900},
            "echanges_fixes": [{"initiale": 0, "maximale": 0}],
            "echanges_declares": ["c:\\pagefile.sys 0 0"],
            "alimentation": {"plan": "381B4222-F694-41F0-9685-FF5BB260DF2E", "secteur": MODE_EQUILIBRE, "batterie": MODE_EFFICACITE},
            "source": "Online",
            "optimisation": {"etat": "Ready", "derniere": 1_796_000_000},
            "antivirus": [
                {"nom": "Antivirus Exemple", "etat": 0x61100, "vu": MAINTENANT - 3600},
                {"nom": "Ancien Antivirus", "etat": 0x60100, "vu": 1_700_000_000}
            ],
            "defender": {"mode": "Normal", "temps_reel": true},
            "disque_systeme": "SSD",
            "duree": 30_000_000,
            "processus": [
                {"nom": "programme-a", "cpu": 12_000_000, "memoire": 900 * 1024 * 1024},
                {"nom": "programme-a#1", "cpu": 0, "memoire": 300 * 1024 * 1024},
                {"nom": "programme-b", "cpu": 20_000_000, "memoire": 200 * 1024 * 1024},
                {"nom": "clean-app", "cpu": 90_000_000, "memoire": 100 * 1024 * 1024},
                {"nom": "WmiPrvSE#2", "cpu": 90_000_000, "memoire": 10 * 1024 * 1024},
                {"nom": "Idle", "cpu": 99_000_000, "memoire": 0}
            ]
        })
    }

    fn externes() -> Externes {
        Externes {
            place: Some(("C:".into(), 120 * GO, 500 * GO)),
            desactivables: Some(0),
            maintenant: MAINTENANT,
            decalage: 0,
        }
    }

    fn par_id<'a>(c: &'a [Constat], id: &str) -> &'a Constat {
        c.iter().find(|c| c.id == id).unwrap()
    }

    fn avec(cle: &str, v: Value) -> Value {
        let mut j = complet();
        j[cle] = v;
        j
    }

    fn verdict(j: &Value, x: &Externes, id: &str) -> Verdict {
        par_id(&constats(&depuis_json(j), x), id).verdict
    }

    #[test]
    fn tout_en_ordre() {
        let c = constats(&depuis_json(&complet()), &externes());
        assert_eq!(c.len(), 9);
        assert!(c.iter().all(|c| c.verdict == Verdict::EnOrdre), "{c:#?}");
        assert_eq!(par_id(&c, "alimentation").valeur, "Mode\u{a0}: Équilibré, sur secteur.");
        assert_eq!(par_id(&c, "antivirus").valeur, "Antivirus actif\u{a0}: Antivirus Exemple.");
        assert_eq!(par_id(&c, "disque").valeur, "120,0\u{a0}Go libres sur C: (24\u{a0}%), sur un SSD.");
        // Fichier géré par Windows sans `AutomaticManagedPagefile` (taille 0, 0) : pas une taille fixe.
        assert_eq!(par_id(&c, "echange").valeur, "Géré par Windows, qui l'agrandit au besoin.");
        // Jauges (spec 017) : mémoire et disque mesurés ; rien pour un fichier géré par Windows.
        let jauge = |id: &str| par_id(&c, id).jauge;
        assert_eq!(jauge("disque").map(|j| (j.part, j.seuil)), Some((380.0 / 500.0, Some(1.0 - 50.0 / 500.0))));
        assert!(jauge("memoire").is_some_and(|j| j.seuil == Some(0.85) && (0.0..=1.0).contains(&j.part)));
        assert_eq!(jauge("echange"), None);
        assert_eq!(jauge("redemarrage"), None);
        assert!(par_id(&c, "redemarrage").valeur.contains("3\u{a0}jours"));
        // Programmes réunis par nom, triés par mémoire ; Idle et Clean exclus.
        let p = &par_id(&c, "memoire").programmes;
        assert_eq!((p[0].nom.as_str(), p[0].processus, p[0].memoire), ("programme-a", 2, 1200 * 1024 * 1024));
        assert!(p.iter().all(|p| p.nom != "clean-app" && p.nom != "Idle"));
        // Le service WMI qui répond à la mesure : ni dans le total ni dans la liste du processeur.
        let cpu = par_id(&c, "processeur");
        assert_eq!(cpu.valeur, "Processeur occupé à 27\u{a0}% pendant la mesure.");
        assert!(cpu.programmes.iter().all(|p| p.nom != "WmiPrvSE"));
    }

    #[test]
    fn processeur_jamais_a_regler() {
        // 30 000 000 / 30 000 000 / 4 processeurs = 25 % : à vous de voir ; juste en dessous, en ordre.
        let cpu = |x: u64| {
            let mut j = complet();
            j["processus"][2]["cpu"] = json!(x);
            par_id(&constats(&depuis_json(&j), &externes()), "processeur").clone()
        };
        assert_eq!(cpu(29_999_000).verdict, Verdict::EnOrdre);
        let c = cpu(30_000_000);
        assert_eq!(c.verdict, Verdict::AVousDeVoir);
        assert!(c.phrase.starts_with("programme-b occupait 25\u{a0}%"), "{}", c.phrase);
        let c = cpu(120_000_000);
        assert_eq!(c.verdict, Verdict::AVousDeVoir, "jamais « À régler », même à 100 %");
        // Une tâche de Windows : la laisser finir.
        let mut j = complet();
        j["processus"][2]["nom"] = json!("MsMpEng");
        j["processus"][2]["cpu"] = json!(60_000_000);
        let c = constats(&depuis_json(&j), &externes());
        assert_eq!(c[0].id, "processeur", "les points à voir passent avant ceux en ordre");
        assert!(c[0].phrase.contains("laissez-la finir"));
    }

    #[test]
    fn seuils_aux_bornes() {
        let x = externes();
        // Redémarrage : 29 jours en ordre, 30 jours à vous de voir, une mise à jour en attente à régler.
        assert_eq!(verdict(&avec("depuis_demarrage", json!(30 * JOUR - 1)), &x, "redemarrage"), Verdict::EnOrdre);
        assert_eq!(verdict(&avec("depuis_demarrage", json!(30 * JOUR)), &x, "redemarrage"), Verdict::AVousDeVoir);
        assert_eq!(verdict(&avec("redemarrage_attendu", json!(true)), &x, "redemarrage"), Verdict::ARegler);
        // Mémoire : 85 % et moins de 3 Go disponibles.
        let mem = |totale: u64, libre: u64| {
            let mut j = avec("memoire_totale", json!(totale));
            j["memoire_libre"] = json!(libre);
            j
        };
        assert_eq!(verdict(&mem(16 * GO, 16 * GO * 16 / 100 + GO / 10), &x, "memoire"), Verdict::EnOrdre, "84 %");
        assert_eq!(verdict(&mem(16 * GO, 16 * GO * 15 / 100), &x, "memoire"), Verdict::ARegler, "85 %, 2,4 Go");
        assert_eq!(verdict(&mem(64 * GO, 64 * GO * 10 / 100), &x, "memoire"), Verdict::EnOrdre, "90 % mais 6,4 Go");
        assert_eq!(verdict(&mem(32 * GO, 3 * GO), &x, "memoire"), Verdict::EnOrdre, "3 Go tout juste");
        assert_eq!(verdict(&mem(32 * GO, 3 * GO - 1), &x, "memoire"), Verdict::ARegler);
        // Place : sous 10 Go, ou sous 10 % et 50 Go.
        let place = |libre: u64, total: u64| Externes { place: Some(("C:".into(), libre, total)), ..externes() };
        assert_eq!(verdict(&complet(), &place(10 * GO, 60 * GO), "disque"), Verdict::EnOrdre);
        assert_eq!(verdict(&complet(), &place(10 * GO - 1, 60 * GO), "disque"), Verdict::ARegler);
        assert_eq!(verdict(&complet(), &place(40 * GO, 1000 * GO), "disque"), Verdict::ARegler, "4 % et 40 Go");
        assert_eq!(verdict(&complet(), &place(400 * GO, 4000 * GO), "disque"), Verdict::EnOrdre, "10 % de 4 To");
        assert_eq!(verdict(&complet(), &place(60 * GO, 1000 * GO), "disque"), Verdict::EnOrdre, "6 % mais 60 Go");
        // Disque dur : à vous de voir, même avec de la place.
        let hdd = avec("disque_systeme", json!("HDD"));
        assert_eq!(verdict(&hdd, &x, "disque"), Verdict::AVousDeVoir);
        // Démarrage : jamais « À régler ».
        assert_eq!(
            verdict(&complet(), &Externes { desactivables: Some(9), ..externes() }, "demarrage"),
            Verdict::AVousDeVoir
        );
    }

    #[test]
    fn fichier_d_echange() {
        let x = externes();
        // Taille fixe (initiale = maximale) : pic à 89 % en ordre, 90 % à régler.
        let fixe = |pic: u64| {
            let mut j = avec("echanges", json!([{"taille": 1000, "pic": pic}]));
            j["echanges_fixes"] = json!([{"initiale": 1000, "maximale": 1000}]);
            j
        };
        assert_eq!(verdict(&fixe(890), &x, "echange"), Verdict::EnOrdre);
        let j = par_id(&constats(&depuis_json(&fixe(900)), &x), "echange").jauge;
        assert_eq!(j, Some(Jauge { part: 0.9, seuil: Some(0.9) }));
        assert_eq!(verdict(&fixe(900), &x, "echange"), Verdict::ARegler);
        // Taille qui peut grandir (initiale < maximale) : gérée, en ordre.
        let mut j = fixe(990);
        j["echanges_fixes"] = json!([{"initiale": 1000, "maximale": 4000}]);
        assert_eq!(verdict(&j, &x, "echange"), Verdict::EnOrdre);
        // Aucun fichier, déclaration vide : à régler ; avec 32 Go ou plus, à vous de voir.
        let mut sans = avec("echanges", json!([]));
        sans["echanges_declares"] = json!([]);
        assert_eq!(verdict(&sans, &x, "echange"), Verdict::ARegler);
        sans["memoire_totale"] = json!(32 * GO);
        sans["memoire_libre"] = json!(20 * GO);
        assert_eq!(verdict(&sans, &x, "echange"), Verdict::AVousDeVoir);
        // Aucun en service mais une déclaration (ou une déclaration illisible) : non lu.
        assert_eq!(verdict(&avec("echanges", json!([])), &x, "echange"), Verdict::NonLu);
        let mut illisible = avec("echanges", json!([]));
        illisible["echanges_declares"] = json!(null);
        assert_eq!(verdict(&illisible, &x, "echange"), Verdict::NonLu);
    }

    #[test]
    fn optimisation_selon_le_disque() {
        let x = externes();
        let arretee = |disque: &str| {
            let mut j = avec("optimisation", json!({"etat": "Disabled"}));
            j["disque_systeme"] = json!(disque);
            par_id(&constats(&depuis_json(&j), &x), "optimisation").clone()
        };
        let hdd = arretee("HDD");
        assert_eq!(hdd.verdict, Verdict::ARegler);
        assert!(hdd.valeur.ends_with("Jamais faite."));
        assert_eq!(arretee("SSD").verdict, Verdict::AVousDeVoir);
        assert!(arretee("SSD").phrase.contains("TRIM"));
        assert_eq!(arretee("Unspecified").verdict, Verdict::AVousDeVoir);
        let active = par_id(&constats(&depuis_json(&complet()), &x), "optimisation").valeur.clone();
        assert!(active.contains("Dernière fois le") && !active.contains("semaine"), "{active}");
    }

    #[test]
    fn alimentation_selon_la_source() {
        let cas = |plan: &str, secteur: &str, source: &str| {
            let mut j = complet();
            j["alimentation"] = json!({"plan": plan, "secteur": secteur, "batterie": MODE_EFFICACITE});
            j["source"] = json!(source);
            alimentation(&depuis_json(&j))
        };
        // Branché en économie : à vous de voir, jamais « À régler ».
        let c = cas(PLAN_EQUILIBRE, MODE_EFFICACITE, "Online");
        assert_eq!(
            (c.verdict, c.valeur.as_str()),
            (Verdict::AVousDeVoir, "Mode\u{a0}: Économie d'énergie, sur secteur.")
        );
        // Sur batterie en économie : l'usage prévu, en ordre.
        assert_eq!(cas(PLAN_EQUILIBRE, MODE_EQUILIBRE, "Offline").verdict, Verdict::EnOrdre);
        // Plan classique d'économie : il l'emporte sur le curseur.
        assert_eq!(cas(PLAN_ECONOMIE, MODE_PERFORMANCES, "Online").verdict, Verdict::AVousDeVoir);
        assert_eq!(cas(PLAN_PERFORMANCES, MODE_EFFICACITE, "Online").valeur, "Mode\u{a0}: Performances, sur secteur.");
        // Plan du fabricant : non lu, même avec un curseur à zéro (Windows l'ignore).
        assert_eq!(cas("64a64f24-0000-0000-0000-000000000000", MODE_EQUILIBRE, "Online").verdict, Verdict::NonLu);
        // Curseur inconnu ou source inconnue : non lu.
        assert_eq!(cas(PLAN_EQUILIBRE, "1234", "Online").verdict, Verdict::NonLu);
        assert_eq!(cas(PLAN_EQUILIBRE, MODE_EQUILIBRE, "Unknown").verdict, Verdict::NonLu);
        // Pas de « Performances » conseillé : équilibré reste en ordre, sans phrase.
        assert!(cas(PLAN_EQUILIBRE, MODE_EQUILIBRE, "Online").phrase.is_empty());
    }

    #[test]
    fn antivirus_decodes() {
        assert!(antivirus_actif(0x61100) && antivirus_actif(0x41000));
        assert!(!antivirus_actif(0x60100) && !antivirus_actif(0x62100) && !antivirus_actif(0x63100));
        let x = externes();
        let cas = |l: Value| antivirus(&depuis_json(&avec("antivirus", l)), &x);
        // Deux actifs récents : à régler, sans affirmer de double contrôle.
        let deux = cas(json!([
            {"nom": "Microsoft Defender", "etat": 0x61100, "vu": MAINTENANT},
            {"nom": "Antivirus B", "etat": 0x41000, "vu": MAINTENANT - 5 * JOUR}
        ]));
        assert_eq!(deux.verdict, Verdict::ARegler);
        assert!(deux.valeur.contains("2\u{a0}antivirus actifs\u{a0}: Microsoft Defender, Antivirus B"));
        assert!(deux.phrase.contains("se gênent") && !deux.phrase.contains("deux fois"));
        // L'un muet depuis plus de 30 jours : peut-être un reste, à vous de voir.
        let reste = cas(json!([
            {"nom": "Microsoft Defender", "etat": 0x61100, "vu": 1_700_000_000},
            {"nom": "Antivirus B", "etat": 0x41000, "vu": MAINTENANT - 40 * JOUR}
        ]));
        assert_eq!(reste.verdict, Verdict::AVousDeVoir);
        assert!(reste.phrase.starts_with("Antivirus B n'a plus donné signe de vie"), "{}", reste.phrase);
        // Aucun actif : à régler, sauf si Defender dit protéger lui-même.
        assert_eq!(cas(json!([])).verdict, Verdict::EnOrdre, "Defender en temps réel");
        let mut j = avec("antivirus", json!([]));
        j["defender"] = json!({"mode": "Passive", "temps_reel": false});
        assert_eq!(antivirus(&depuis_json(&j), &x).verdict, Verdict::ARegler);
        assert_eq!(cas(json!(null)).verdict, Verdict::NonLu);
        assert_eq!(cas(json!({"nom": "Seul", "etat": 0x61100})).verdict, Verdict::EnOrdre, "objet seul");
    }

    /// Un JSON vide ou incomplet : « Non lu » partout, jamais « En ordre ».
    #[test]
    fn rien_lu_jamais_en_ordre() {
        let c = constats(&depuis_json(&json!({})), &Externes::default());
        assert_eq!(c.len(), 8, "sans mesure des processus, pas de point Processeur");
        assert!(c.iter().all(|c| c.verdict == Verdict::NonLu), "{c:#?}");
        assert!(c.iter().all(|c| c.jauge.is_none()), "aucune jauge sans mesure");
        let mut j = complet();
        j["optimisation"] = json!({"etat": "Inconnu"});
        j["alimentation"] = json!({"plan": "", "secteur": "", "batterie": ""});
        let c = constats(&depuis_json(&j), &externes());
        for id in ["optimisation", "alimentation"] {
            assert_eq!(par_id(&c, id).verdict, Verdict::NonLu, "{id}");
        }
        // Disque de type inconnu (machine virtuelle) : la place seule décide, sans type affiché.
        let vm = avec("disque_systeme", json!("Unspecified"));
        let d = par_id(&constats(&depuis_json(&vm), &externes()), "disque").clone();
        assert_eq!((d.verdict, d.valeur.contains("SSD")), (Verdict::EnOrdre, false));
    }

    #[test]
    fn redemarrage_et_demarrage_rapide() {
        let mut j = avec("depuis_demarrage", json!(40 * JOUR));
        let c = redemarrage(&depuis_json(&j));
        assert_eq!(c.valeur, "Dernier démarrage il y a 40\u{a0}jours.");
        assert!(c.phrase.contains("«\u{a0}Redémarrer\u{a0}», si"));
        assert!(c.action.is_none(), "pas de bouton sans mise à jour en attente, jamais de bouton Redémarrer");
        j["redemarrage_attendu"] = json!(true);
        assert_eq!(redemarrage(&depuis_json(&j)).action.unwrap().outil, "windows-update-accueil");
        assert_eq!(anciennete(1800), "moins d'une heure");
        assert_eq!(anciennete(5 * 3600), "5\u{a0}heures");
        assert_eq!(anciennete(JOUR * 2), "2\u{a0}jours");
    }

    #[test]
    fn script_en_lecture_seule() {
        for avec in [false, true] {
            let s = script(avec);
            for verbe in powershell::VERBES_INTERDITS {
                assert!(!s.contains(verbe), "{verbe}");
            }
        }
    }

    #[test]
    fn lecture_reelle_en_lecture_seule() {
        let r = lire(true, &AtomicBool::new(false)).unwrap();
        assert!(r.memoire_totale.is_some() && r.depuis_demarrage.is_some());
        assert!(r.programmes.as_ref().is_some_and(|p| !p.is_empty()));
        assert!(r.echanges.is_some() && r.antivirus.is_some(), "{r:?}");
    }
}
