//! Vitesse du PC (specs 015 et 020) : ce qui ralentit vraiment un PC sous Windows 11, mesuré sans
//! droits et en lecture seule.
//!
//! La mesure ne change **aucun réglage** : chaque point dit ce qui a été mesuré, pourquoi cela
//! compte et quel outil de Windows ouvrir pour le régler. Trois gestes seulement (spec 020, lot E,
//! ADR 0010) sont proposés au clic, après confirmation, quand la mesure les justifie : voir
//! [`Geste`] et `gestes.rs`. Pas de note, pas de pourcentage
//! d'« optimisation » : quatre verdicts, dont « Non lu », qui n'est jamais présenté comme
//! « En ordre ». Chaque seuil est écrit ici et dans la spec.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{format, powershell};

/// Lecture de tout sauf les processus : chaque partie est protégée, une erreur la laisse vide
/// (« Non lu ») sans arrêter les autres. Les dates partent en secondes depuis 1970.
const SCRIPT_BASE: &str = r#"$r = @{}
function Lire($bloc) { try { & $bloc } catch { $null } }
# Les événements d'un journal ; rien (et non une erreur) quand aucun ne correspond.
function Evenements($filtre) {
  try { Get-WinEvent -FilterHashtable $filtre -ErrorAction Stop }
  catch { if (-not ([string]$_.FullyQualifiedErrorId).StartsWith('NoMatchingEventsFound')) { throw } }
}
$j30 = (Get-Date).AddDays(-30)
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
$r.efface_echange = Lire { [int](Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management').ClearPageFileAtShutdown }
$r.redemarrage_attendu = Lire { (Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired') -or (Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending') }
$sp = Lire { Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power' }
if ($sp) { $r.demarrage_rapide = [int]$sp.HiberbootEnabled; if ($null -ne $sp.FwPOSTTime) { $r.temps_bios = [int64]$sp.FwPOSTTime } }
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
if ($m) { $r.defender = @{ mode = [string]$m.AMRunningMode; temps_reel = [bool]$m.RealTimeProtectionEnabled; analyse = [int64]$m.QuickScanAge; signatures = [int64]$m.AntivirusSignatureAge } }
$r.disque_systeme = Lire {
  $n = [string](Get-Partition -DriveLetter $env:SystemDrive.TrimEnd(':')).DiskNumber
  [string](Get-PhysicalDisk | Where-Object { [string]$_.DeviceId -eq $n }).MediaType
}
$r.plantages = Lire { ,@(Evenements @{ LogName = 'Application'; ProviderName = 'Application Error', 'Application Hang'; Id = 1000, 1002; StartTime = $j30 } | Group-Object { [string]$_.Properties[0].Value } | ForEach-Object { @{ nom = [string]$_.Name; nombre = [int64]$_.Count } }) }
$r.arrets_inattendus = Lire { @(Evenements @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-Kernel-Power'; Id = 41; StartTime = $j30 }).Count }
$r.ecrans_bleus = Lire { @(Evenements @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-WER-SystemErrorReporting'; Id = 1001; StartTime = $j30 }).Count }
$r.memoire_insuffisante = Lire { @(Evenements @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-Resource-Exhaustion-Detector'; Id = 2004; StartTime = $j30 }).Count }
$r.bridages = Lire { @(Evenements @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-Kernel-Processor-Power'; Id = 37; StartTime = (Get-Date).AddDays(-7) }).Count }
$r.erreurs_disque = Lire { @(Evenements @{ LogName = 'System'; ProviderName = 'disk', 'stornvme', 'storahci', 'Ntfs', 'Microsoft-Windows-Ntfs'; Level = 1, 2, 3; StartTime = $j30 } | Where-Object { ($_.ProviderName -eq 'disk' -and $_.Id -in 7, 51, 153) -or ($_.ProviderName -in 'stornvme', 'storahci' -and $_.Id -eq 129) -or ($_.ProviderName -like '*Ntfs' -and $_.Id -in 55, 98) }).Count }
$r.type_demarrage = Lire { [int64](Get-WinEvent -FilterHashtable @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-Kernel-Boot'; Id = 27 } -MaxEvents 1 -ErrorAction Stop).Properties[0].Value }
$pm = Lire { @(Get-CimInstance Win32_PhysicalMemory) }
if ($pm) {
  $r.memoire_installee = [int64]($pm | Measure-Object Capacity -Sum).Sum
  $r.barrettes = $pm.Count
  $r.memoire_vitesse = @{ configuree = [int64]$pm[0].ConfiguredClockSpeed; annoncee = [int64]$pm[0].Speed }
}
$r.emplacements = Lire { [int64](Get-CimInstance Win32_PhysicalMemoryArray | Where-Object Use -eq 3 | Measure-Object MemoryDevices -Sum).Sum }
$pc = Lire { Get-CimInstance Win32_PerfRawData_PerfOS_Memory -Property CommittedBytes, CommitLimit, PoolNonpagedBytes }
if ($pc) { $r.validee = @{ charge = [int64]$pc.CommittedBytes; limite = [int64]$pc.CommitLimit }; $r.non_paginee = [int64]$pc.PoolNonpagedBytes }
$r.bios = Lire { (Get-CimInstance Win32_BIOS).ReleaseDate.ToString('yyyy-MM-dd') }
$r.economiseur = Lire { [string][Windows.System.Power.PowerManager, Windows.System.Power, ContentType = WindowsRuntime]::EnergySaverStatus }
$r.batterie = Lire { @(Get-CimInstance Win32_Battery).Count -gt 0 }
$r.affichage = Lire { ,@(Get-CimInstance Win32_VideoController | ForEach-Object { @{ nom = [string]$_.Name; inf = [string]$_.InfFilename; frequence = [int64]$_.CurrentRefreshRate; maximale = [int64]$_.MaxRefreshRate } }) }
$r.peripheriques = Lire { ,@(Get-CimInstance Win32_PnPEntity -Filter 'ConfigManagerErrorCode <> 0 AND ConfigManagerErrorCode <> 22' | Where-Object { $_.Present } | ForEach-Object { @{ nom = [string]$_.Name; code = [int64]$_.ConfigManagerErrorCode } }) }
$r.trim_coupe = Lire { [int](Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem').DisableDeleteNotification -eq 1 }
$r.lecteurs_injoignables = Lire { @(Get-CimInstance Win32_NetworkConnection | Where-Object { $_.ConnectionState -ne 'Connected' -or $_.Status -eq 'Unavailable' }).Count }
$r.mode_jeu = Lire { $v = (Get-ItemProperty 'HKCU:\Software\Microsoft\GameBar' -ErrorAction SilentlyContinue).AutoGameModeEnabled; $null -eq $v -or [int]$v -ne 0 }
$r.capture = Lire { [int](Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR' -ErrorAction SilentlyContinue).HistoricalCaptureEnabled -eq 1 }
$r.reseau = Lire { ,@(Get-CimInstance -Namespace root/StandardCimv2 -ClassName MSFT_NetAdapter -Filter 'ConnectorPresent = TRUE' | Where-Object { $_.MediaConnectState -eq 1 } | ForEach-Object { @{ medium = [int64]$_.NdisPhysicalMedium; debit = [int64]$_.Speed } }) }
$r.proxy = Lire { $i = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings'; [int]$i.ProxyEnable -eq 1 -or [bool]$i.AutoConfigURL }
$r.vpn = Lire { @(Get-VpnConnection -ErrorAction Stop | Where-Object ConnectionStatus -eq 'Connected').Count -gt 0 }
$r.services_tiers = Lire { @(Get-CimInstance Win32_Service -Filter "StartMode = 'Auto'" | Where-Object { $_.PathName -and $_.PathName -notmatch '\\Windows\\' }).Count }
"#;

/// Deux lectures des compteurs de chaque processus, à 3 s d'écart : le temps de processeur et le
/// jeu de travail privé (le chiffre « Mémoire » du Gestionnaire des tâches). Le PowerShell de la
/// mesure est exclu ici, Clean dans [`programmes`]. Pendant les mêmes 3 s (spec 020) : le temps
/// passé en DPC et en interruptions, l'activité de chaque disque, du processeur graphique par
/// programme, et les pages lues sur le disque pour la mémoire.
const SCRIPT_PROCESSUS: &str = r#"$lots = {
  @{
    cpu = Lire { Get-CimInstance Win32_PerfRawData_Counters_ProcessorInformation -Filter "Name = '_Total'" -Property PercentDPCTime, PercentInterruptTime, Timestamp_Sys100NS }
    disques = Lire { @(Get-CimInstance Win32_PerfRawData_PerfDisk_PhysicalDisk -Property Name, PercentIdleTime, Timestamp_Sys100NS | Where-Object Name -ne '_Total') }
    gpu = Lire { @(Get-CimInstance Win32_PerfRawData_GPUPerformanceCounters_GPUEngine -Property Name, RunningTime, Timestamp_Sys100NS) }
    pages = Lire { Get-CimInstance Win32_PerfRawData_PerfOS_Memory -Property PagesInputPersec, Timestamp_Sys100NS }
  }
}
$ea = & $lots
$a = Lire { Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property Name, IDProcess, PercentProcessorTime, Timestamp_Sys100NS }
Start-Sleep -Milliseconds 3000
$b = Lire { Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property Name, IDProcess, PercentProcessorTime, WorkingSetPrivate, Timestamp_Sys100NS }
$eb = & $lots
if ($ea.cpu -and $eb.cpu) {
  $dt = $eb.cpu.Timestamp_Sys100NS - $ea.cpu.Timestamp_Sys100NS
  if ($dt -gt 0) {
    $r.dpc = ($eb.cpu.PercentDPCTime - $ea.cpu.PercentDPCTime) / $dt * 100
    $r.interruptions = ($eb.cpu.PercentInterruptTime - $ea.cpu.PercentInterruptTime) / $dt * 100
  }
}
if ($ea.disques -and $eb.disques) {
  $r.disques = @(foreach ($x in $eb.disques) {
    $y = $ea.disques | Where-Object Name -eq $x.Name | Select-Object -First 1
    if (-not $y) { continue }
    $dt = $x.Timestamp_Sys100NS - $y.Timestamp_Sys100NS
    if ($dt -gt 0) { @{ nom = [string]$x.Name; occupe = [math]::Max(0, 100 - ($x.PercentIdleTime - $y.PercentIdleTime) / $dt * 100) } }
  })
}
if ($ea.gpu -and $eb.gpu) {
  $avant = @{}
  foreach ($x in $ea.gpu) { $avant[$x.Name] = $x }
  $parts = @{}
  foreach ($x in $eb.gpu) {
    $y = $avant[$x.Name]
    if (-not $y -or $x.Name -notmatch '^pid_(\d+)_') { continue }
    $dt = $x.Timestamp_Sys100NS - $y.Timestamp_Sys100NS
    if ($dt -le 0) { continue }
    $p = ($x.RunningTime - $y.RunningTime) / $dt * 100
    $k = [int]$Matches[1]
    if (-not $parts.ContainsKey($k) -or $parts[$k] -lt $p) { $parts[$k] = $p }
  }
  $haut = $parts.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 1
  if ($haut) { $r.gpu = @{ nom = [string](Get-Process -Id $haut.Key -ErrorAction SilentlyContinue).Name; part = [double]$haut.Value } }
}
if ($ea.pages -and $eb.pages) {
  $dt = $eb.pages.Timestamp_Sys100NS - $ea.pages.Timestamp_Sys100NS
  if ($dt -gt 0) { $r.pages_lues = ($eb.pages.PagesInputPersec - $ea.pages.PagesInputPersec) / ($dt / 10000000) }
}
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

// --- Seuils de la spec 020 -----------------------------------------------------------------------

/// Plantages : à vous de voir dès qu'un programme plante ou se fige 3 fois en 30 jours.
pub const PLANTAGES_PROGRAMME: u64 = 3;
/// Arrêts inattendus de Windows : à vous de voir à partir de 3 en 30 jours (un écran bleu suffit).
pub const ARRETS_INATTENDUS: u64 = 3;
/// Mémoire réservée par les programmes : à régler à partir de 90 % de ce que Windows peut donner.
pub const VALIDEE_PLEINE: u64 = 90;
/// Mémoire non paginée (pilotes) : à vous de voir à partir de 10 % de la mémoire.
pub const NON_PAGINEE: u64 = 10;
/// Pages lues sur le disque pour la mémoire : à vous de voir à partir de 1 000 par seconde.
pub const PAGES_SOUTENUES: f64 = 1000.0;
/// Mémoire installée mais invisible pour Windows : à vous de voir à partir de 25 %.
pub const MEMOIRE_CACHEE: u64 = 25;
/// Bridage du processeur : à vous de voir à partir de 5 signalements en 7 jours, PC branché.
pub const BRIDAGES: u64 = 5;
/// Écran : un écart de fréquence ne compte que si l'écran accepte 75 Hz ou plus.
pub const FREQUENCE_RAPIDE: u64 = 75;
/// Temps passé dans le BIOS : à vous de voir à partir de 15 s.
pub const TEMPS_BIOS: u64 = 15_000;
/// DPC ou interruptions : à vous de voir à partir de 5 % du processeur.
pub const DPC_ELEVES: f64 = 5.0;
/// Disque occupé pendant la mesure : à vous de voir à partir de 90 %.
pub const DISQUE_OCCUPE: f64 = 90.0;
/// Processeur graphique : à vous de voir à partir de 50 % pour un programme.
pub const GPU_OCCUPE: f64 = 50.0;
/// Microsoft Defender : analyse rapide à vous de voir après 14 jours, définitions à régler après 7.
pub const ANALYSE_ANCIENNE: u64 = 14;
pub const SIGNATURES_ANCIENNES: u64 = 7;
/// Réseau filaire : à vous de voir à 100 Mb/s ou moins.
pub const LIEN_LENT: u64 = 100_000_000;
/// « Jamais » pour Defender (âge en jours quand aucune analyse n'a eu lieu).
const JAMAIS: u64 = u32::MAX as u64;

/// Sous-groupe « Gestion de l'alimentation du processeur », son état maximal et son mode boost.
pub const SOUS_GROUPE_PROCESSEUR: &str = "54533251-82be-4824-96c1-47b60b740d00";
pub const ETAT_MAXIMAL: &str = "bc5038f7-23e0-4960-96da-33abaf5935ec";
pub const MODE_BOOST: &str = "be337238-0d82-4146-a960-4f3749d470c7";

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

/// Une carte graphique et l'écran qu'elle anime.
#[derive(Debug, Clone, PartialEq)]
pub struct Affichage {
    pub nom: String,
    /// Le pilote d'affichage de base de Microsoft (aucune accélération graphique).
    pub base: bool,
    /// Fréquence actuelle et maximale, en Hz ; 0 sans écran.
    pub frequence: u64,
    pub maximale: u64,
}

/// Une connexion réseau reliée : filaire ou non, et son débit en bits par seconde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lien {
    pub filaire: bool,
    pub sans_fil: bool,
    pub debit: u64,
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
    // --- Spec 020 ---
    /// Plantages (1000) et blocages (1002) de programmes sur 30 jours : (programme, nombre), du
    /// plus fréquent au moins fréquent.
    pub plantages: Option<Vec<(String, u64)>>,
    /// Arrêts inattendus (Kernel-Power 41) et écrans bleus (1001) sur 30 jours.
    pub arrets_inattendus: Option<u64>,
    pub ecrans_bleus: Option<u64>,
    /// Programmes fermés faute de mémoire (2004) sur 30 jours.
    pub memoire_insuffisante: Option<u64>,
    /// Mémoire réservée par les programmes et ce que Windows peut donner (mémoire et fichier
    /// d'échange), en octets.
    pub validee: Option<(u64, u64)>,
    pub non_paginee: Option<u64>,
    /// Pages lues sur le disque pour la mémoire, par seconde, pendant la mesure.
    pub pages_lues: Option<f64>,
    pub memoire_installee: Option<u64>,
    /// (emplacements, barrettes).
    pub emplacements: Option<(u64, u64)>,
    /// Vitesse configurée et annoncée de la mémoire, en MT/s.
    pub memoire_vitesse: Option<(u64, u64)>,
    /// Date du BIOS, `AAAA-MM-JJ`.
    pub bios: Option<String>,
    /// État maximal du processeur (%) et mode boost sur secteur : plan actif, plan Équilibré.
    pub plan_processeur: Option<(u32, u32)>,
    pub equilibre_processeur: Option<(u32, u32)>,
    pub economiseur: Option<bool>,
    pub batterie: Option<bool>,
    /// Signalements de bridage du processeur par le micrologiciel (Kernel-Processor-Power 37), 7 jours.
    pub bridages: Option<u64>,
    pub affichage: Option<Vec<Affichage>>,
    /// Périphériques présents en erreur : (nom, code du Gestionnaire de périphériques).
    pub peripheriques: Option<Vec<(String, u64)>>,
    pub erreurs_disque: Option<u64>,
    pub trim_coupe: Option<bool>,
    /// Temps passé dans le BIOS au dernier démarrage, en millisecondes.
    pub temps_bios: Option<u64>,
    /// 0 : à froid, 1 : démarrage rapide, 2 : sortie de veille prolongée.
    pub type_demarrage: Option<u64>,
    pub efface_echange: Option<bool>,
    pub lecteurs_injoignables: Option<u64>,
    /// Part du processeur en DPC et en interruptions pendant la mesure, en %.
    pub dpc: Option<f64>,
    pub interruptions: Option<f64>,
    /// Le disque le plus occupé pendant la mesure, et sa part, en %.
    pub disque_occupe: Option<(String, f64)>,
    /// Le programme qui occupait le plus le processeur graphique, et sa part, en %.
    pub gpu: Option<(String, f64)>,
    pub mode_jeu: Option<bool>,
    pub capture: Option<bool>,
    /// Âge en jours de la dernière analyse rapide et des définitions de Microsoft Defender.
    pub defender_analyse: Option<u64>,
    pub defender_signatures: Option<u64>,
    pub reseau: Option<Vec<Lien>>,
    pub proxy: Option<bool>,
    pub vpn: Option<bool>,
    pub services_tiers: Option<u64>,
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

fn decimal(v: &Value, cle: &str) -> Option<f64> {
    v.get(cle).and_then(Value::as_f64).filter(|x| x.is_finite())
}

fn booleen(v: &Value, cle: &str) -> Option<bool> {
    v.get(cle).and_then(Value::as_bool)
}

/// (état maximal, mode boost) d'un objet `{maximal, boost}`.
fn plan_processeur(v: &Value, cle: &str) -> Option<(u32, u32)> {
    let p = v.get(cle)?;
    Some((u32::try_from(entier(p, "maximal")?).ok()?, u32::try_from(entier(p, "boost")?).ok()?))
}

/// Une liste de `{nom, <nombre>}` en (nom, nombre), sans nom vide.
fn noms_et_nombres(v: &Value, cle: &str, champ: &str) -> Option<Vec<(String, u64)>> {
    liste(v, cle).map(|l| {
        l.iter()
            .filter_map(|e| Some((e.get("nom")?.as_str()?.trim().to_string(), entier(e, champ)?)))
            .filter(|(n, _)| !n.is_empty())
            .collect()
    })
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
        plantages: noms_et_nombres(v, "plantages", "nombre").map(|mut p| {
            p.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            p
        }),
        arrets_inattendus: entier(v, "arrets_inattendus"),
        ecrans_bleus: entier(v, "ecrans_bleus"),
        memoire_insuffisante: entier(v, "memoire_insuffisante"),
        validee: v.get("validee").and_then(|x| Some((entier(x, "charge")?, entier(x, "limite").filter(|&l| l > 0)?))),
        non_paginee: entier(v, "non_paginee"),
        pages_lues: decimal(v, "pages_lues"),
        memoire_installee: entier(v, "memoire_installee").filter(|&m| m > 0),
        emplacements: entier(v, "emplacements").filter(|&e| e > 0).zip(entier(v, "barrettes")),
        memoire_vitesse: v.get("memoire_vitesse").and_then(|x| {
            Some((entier(x, "configuree").filter(|&c| c > 0)?, entier(x, "annoncee").filter(|&a| a > 0)?))
        }),
        bios: v.get("bios").and_then(Value::as_str).filter(|d| d.len() == 10).map(str::to_string),
        plan_processeur: plan_processeur(v, "plan_processeur"),
        equilibre_processeur: plan_processeur(v, "equilibre_processeur"),
        economiseur: texte(v, "economiseur").and_then(|s| match s.as_str() {
            "on" => Some(true),
            "off" | "disabled" => Some(false),
            _ => None,
        }),
        batterie: booleen(v, "batterie"),
        bridages: entier(v, "bridages"),
        affichage: liste(v, "affichage").map(|l| {
            l.iter()
                .filter_map(|a| {
                    let nom = a.get("nom")?.as_str()?.trim().to_string();
                    let inf = texte(a, "inf").unwrap_or_default();
                    Some(Affichage {
                        nom,
                        base: inf == "display.inf" || inf == "basicdisplay.inf",
                        frequence: entier(a, "frequence").unwrap_or(0),
                        maximale: entier(a, "maximale").unwrap_or(0),
                    })
                })
                .collect()
        }),
        peripheriques: noms_et_nombres(v, "peripheriques", "code"),
        erreurs_disque: entier(v, "erreurs_disque"),
        trim_coupe: booleen(v, "trim_coupe"),
        temps_bios: entier(v, "temps_bios").filter(|&t| t > 0),
        type_demarrage: entier(v, "type_demarrage"),
        efface_echange: entier(v, "efface_echange").map(|x| x == 1),
        lecteurs_injoignables: entier(v, "lecteurs_injoignables"),
        dpc: decimal(v, "dpc").map(|x| x.max(0.0)),
        interruptions: decimal(v, "interruptions").map(|x| x.max(0.0)),
        disque_occupe: liste(v, "disques").and_then(|l| {
            l.iter()
                .filter_map(|d| {
                    Some((d.get("nom")?.as_str()?.trim().to_string(), decimal(d, "occupe")?.clamp(0.0, 100.0)))
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))
        }),
        gpu: v
            .get("gpu")
            .and_then(|g| Some((g.get("nom")?.as_str()?.trim().to_string(), decimal(g, "part")?.clamp(0.0, 100.0))))
            .filter(|(n, _)| !n.is_empty()),
        mode_jeu: booleen(v, "mode_jeu"),
        capture: booleen(v, "capture"),
        defender_analyse: v.get("defender").and_then(|d| entier(d, "analyse")),
        defender_signatures: v.get("defender").and_then(|d| entier(d, "signatures")),
        reseau: liste(v, "reseau").map(|l| {
            l.iter()
                .filter_map(|e| {
                    let medium = entier(e, "medium")?;
                    // NdisPhysicalMedium : 14 pour Ethernet (802.3), 9 pour le Wi-Fi (802.11).
                    Some(Lien { filaire: medium == 14, sans_fil: medium == 9, debit: entier(e, "debit")? })
                })
                .collect()
        }),
        proxy: booleen(v, "proxy"),
        vpn: booleen(v, "vpn"),
        services_tiers: entier(v, "services_tiers"),
    }
}

/// (état maximal en pour cent, mode boost) d'un plan, sur secteur.
type Processeur = (u32, u32);

/// (état maximal, mode boost) sur secteur du plan actif et du plan Équilibré, lus par l'API de
/// Windows (sans droits ; `powercfg` reste interdit dans les scripts).
fn plans_processeur() -> (Option<Processeur>, Option<Processeur>) {
    use windows::core::GUID;
    let sous_groupe = GUID::from_u128(0x54533251_82be_4824_96c1_47b60b740d00);
    let maximal = GUID::from_u128(0xbc5038f7_23e0_4960_96da_33abaf5935ec);
    let boost = GUID::from_u128(0xbe337238_0d82_4146_a960_4f3749d470c7);
    let equilibre = GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);
    let lire = |plan: &GUID| {
        Some((
            crate::win::alimentation::valeur_secteur(plan, &sous_groupe, &maximal)?,
            crate::win::alimentation::valeur_secteur(plan, &sous_groupe, &boost)?,
        ))
    };
    (crate::win::alimentation::plan_actif().and_then(|p| lire(&p)), lire(&equilibre))
}

/// Mesure ce PC (quelques secondes, lecture seule, sans droits). `processus` : avec la mesure de
/// 3 s du processeur et de la mémoire de chaque programme.
pub fn lire(processus: bool, annule: &AtomicBool) -> Result<Releve, String> {
    let json = powershell::lire(&script(processus), Duration::from_secs(90), annule).map_err(|e| e.to_string())?;
    let mut r = depuis_json(&json);
    (r.plan_processeur, r.equilibre_processeur) = plans_processeur();
    Ok(r)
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

/// Un geste que Clean fait lui-même (spec 020, lot E, ADR 0010) : proposé seulement quand la
/// mesure le justifie, fait au clic après confirmation, noté au journal. Rien d'autre n'est réglé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Geste {
    /// Activer le plan Équilibré livré avec Windows (`PowerSetActiveScheme`, sans droits).
    PlanEquilibre,
    /// Réactiver TRIM (`fsutil behavior set DisableDeleteNotify NTFS 0`, droits administrateur).
    ReactiverTrim,
    /// Lancer une analyse rapide de Microsoft Defender (`MpCmdRun.exe -Scan -ScanType 1`).
    AnalyseDefender,
}

impl Geste {
    pub const TOUS: [Geste; 3] = [Geste::PlanEquilibre, Geste::ReactiverTrim, Geste::AnalyseDefender];

    pub fn libelle(self) -> &'static str {
        match self {
            Geste::PlanEquilibre => "Revenir au plan Équilibré",
            Geste::ReactiverTrim => "Réactiver TRIM…",
            Geste::AnalyseDefender => "Lancer une analyse rapide",
        }
    }

    /// Le nom de la ligne du journal.
    pub fn nom(self) -> &'static str {
        match self {
            Geste::PlanEquilibre => "Plan d'alimentation",
            Geste::ReactiverTrim => "TRIM du SSD",
            Geste::AnalyseDefender => "Analyse de Microsoft Defender",
        }
    }

    /// L'identifiant envoyé par la fenêtre (`plan-equilibre`…).
    pub fn id(self) -> &'static str {
        match self {
            Geste::PlanEquilibre => "plan-equilibre",
            Geste::ReactiverTrim => "reactiver-trim",
            Geste::AnalyseDefender => "analyse-defender",
        }
    }

    /// Ce que dit la confirmation, avant le geste.
    pub fn confirmation(self) -> &'static str {
        match self {
            Geste::PlanEquilibre => {
                "Clean active le plan Équilibré, livré avec Windows. Votre plan actuel reste installé\u{a0}: \
                 vous pouvez le reprendre dans les options d'alimentation."
            }
            Geste::ReactiverTrim => {
                "Windows signale de nouveau au SSD les blocs libérés, ce qui l'aide à garder sa vitesse. \
                 Rien n'est effacé, et TRIM peut être coupé de nouveau (la même commande, avec 1 au lieu de 0)."
            }
            Geste::AnalyseDefender => {
                "Microsoft Defender analyse les emplacements où se cachent le plus souvent les logiciels malveillants, \
                 en arrière-plan (quelques minutes). Sécurité Windows donne le résultat."
            }
        }
    }

    /// Vrai si Windows demande les droits administrateur (invite UAC).
    pub fn droits(self) -> bool {
        matches!(self, Geste::ReactiverTrim)
    }

    /// La commande lancée, montrée repliée dans la confirmation (spec 022) ; aucune pour un appel direct.
    pub fn commande(self) -> Option<&'static str> {
        match self {
            Geste::ReactiverTrim => Some("fsutil behavior set DisableDeleteNotify NTFS 0"),
            Geste::AnalyseDefender => Some("MpCmdRun.exe -Scan -ScanType 1"),
            Geste::PlanEquilibre => None,
        }
    }
}

/// Un geste tel que la fenêtre le montre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GesteVue {
    pub id: Geste,
    pub libelle: &'static str,
    pub confirmation: &'static str,
    pub droits: bool,
    pub commande: Option<&'static str>,
}

impl From<Geste> for GesteVue {
    fn from(g: Geste) -> Self {
        GesteVue {
            id: g,
            libelle: g.libelle(),
            confirmation: g.confirmation(),
            droits: g.droits(),
            commande: g.commande(),
        }
    }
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
    /// Le geste que Clean peut faire lui-même (spec 020, lot E), quand la mesure le justifie.
    pub geste: Option<GesteVue>,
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
        geste: None,
    }
}

/// Le plus sévère de deux verdicts (« À régler » avant « À vous de voir »).
fn pire(a: Verdict, b: Verdict) -> Verdict {
    a.min(b)
}

/// Une part en %, à la virgule sous 10 (« 0,7 % »), entière au-delà.
fn part(x: f64) -> String {
    if x < 9.95 {
        format!("{}\u{a0}%", format!("{x:.1}").replace('.', ","))
    } else {
        format!("{}\u{a0}%", x.round() as u64)
    }
}

/// Un débit réseau lisible (« 866,7 Mb/s », « 1 Gb/s »).
fn debit(bits: u64) -> String {
    let (valeur, unite) = if bits >= 1_000_000_000 { (bits as f64 / 1e9, "Gb/s") } else { (bits as f64 / 1e6, "Mb/s") };
    let texte = format!("{valeur:.1}").replace('.', ",");
    format!("{}\u{a0}{unite}", texte.strip_suffix(",0").unwrap_or(&texte))
}

/// `AAAA-MM-JJ` en `JJ/MM/AAAA`.
fn date_iso(d: &str) -> String {
    d.split('-').rev().collect::<Vec<_>>().join("/")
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
        "À régler à partir de 85\u{a0}% de mémoire occupée et moins de 3\u{a0}Go disponibles, ou quand la mémoire réservée par les programmes atteint 90\u{a0}% de ce que Windows peut donner\u{a0}; à vous de voir quand Windows a fermé un programme faute de mémoire en 30\u{a0}jours, lit plus de 1\u{a0}000\u{a0}pages par seconde sur le disque pendant la mesure, ou quand les pilotes occupent plus de 10\u{a0}% de la mémoire.",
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
    let mut phrases = vec![std::mem::take(&mut c.phrase)];
    if let Some((charge, limite)) = r.validee {
        c.valeur.push_str(&format!(
            " Mémoire réservée par les programmes, fichier d'échange compris\u{a0}: {} sur {}.",
            format::taille(charge),
            format::taille(limite)
        ));
        if pourcent(charge, limite) >= VALIDEE_PLEINE {
            c.verdict = Verdict::ARegler;
            phrases.push(
                "Les programmes ont réservé presque toute la mémoire que Windows peut donner\u{a0}: au-delà, des programmes se ferment. Fermez ceux dont vous n'avez pas besoin\u{a0}; laissez Windows gérer la taille du fichier d'échange."
                    .into(),
            );
        }
    }
    if let Some(n) = r.memoire_insuffisante.filter(|&n| n > 0) {
        c.verdict = pire(c.verdict, Verdict::AVousDeVoir);
        phrases.push(format!(
            "Windows a manqué de mémoire {} en 30\u{a0}jours et a fermé des programmes.",
            pluriel(n, "fois", "fois")
        ));
    }
    if let Some(pages) = r.pages_lues.filter(|&p| p >= PAGES_SOUTENUES) {
        c.verdict = pire(c.verdict, Verdict::AVousDeVoir);
        phrases.push(format!(
            "Windows lisait {}\u{a0}pages par seconde sur le disque pour la mémoire pendant la mesure\u{a0}: la mémoire est trop juste pour ce que vous faites.",
            format::nombre(pages.round() as u64)
        ));
    }
    if let Some(np) = r.non_paginee.filter(|&np| pourcent(np, totale) >= NON_PAGINEE) {
        c.verdict = pire(c.verdict, Verdict::AVousDeVoir);
        phrases.push(format!(
            "Les pilotes occupent {} de mémoire qui ne peut pas aller sur le disque\u{a0}: un pilote qui fuit en est souvent la cause. Un redémarrage la libère, une mise à jour des pilotes la corrige.",
            format::taille(np)
        ));
    }
    // La machine de WSL (Vmmem) : sa part se règle dans `.wslconfig`.
    if let Some(wsl) = r
        .programmes
        .as_ref()
        .and_then(|p| p.iter().find(|p| p.nom.eq_ignore_ascii_case("vmmemwsl") || p.nom.eq_ignore_ascii_case("vmmem")))
        && pourcent(wsl.memoire, totale) >= 25
    {
        phrases.push(format!(
            "La machine de WSL occupe {}\u{a0}: sa part se règle dans le fichier .wslconfig de votre dossier personnel (memory=…).",
            format::taille(wsl.memoire)
        ));
    }
    c.phrase = phrases.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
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
    let mut c = optimisation_planifiee(r, x);
    if ssd(r) == Some(true) && r.trim_coupe == Some(true) {
        c.verdict = Verdict::ARegler;
        c.valeur.push_str(" TRIM est coupé.");
        c.phrase =
            "Sans TRIM, Windows ne dit plus au SSD quels blocs sont libres\u{a0}: il ralentit avec le temps.".into();
        c.geste = Some(Geste::ReactiverTrim.into());
    }
    c
}

fn optimisation_planifiee(r: &Releve, x: &Externes) -> Constat {
    let mut c = constat(
        "optimisation",
        "Optimisation des disques",
        "Optimisation planifiée désactivée\u{a0}: à régler sur un disque dur, à vous de voir sur un SSD\u{a0}; TRIM coupé sur le SSD de Windows\u{a0}: à régler.",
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
pub(crate) const PLAN_EQUILIBRE: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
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

/// Le plan bride-t-il le processeur sur secteur (état maximal sous 100 %, ou boost coupé) ?
fn bride(p: (u32, u32)) -> bool {
    p.0 < 100 || p.1 == 0
}

fn alimentation(r: &Releve) -> Constat {
    let mut c = constat(
        "alimentation",
        "Mode d'alimentation",
        "À régler quand le plan actif bride le processeur sur secteur (état maximal sous 100\u{a0}%, ou boost coupé)\u{a0}; à vous de voir quand le PC est branché en mode d'économie ou avec l'économiseur d'énergie.",
    );
    c.action = Some(Action { libelle: "Ouvrir Alimentation", outil: "alimentation" });
    let (Some(a), Some(branche)) = (&r.alimentation, r.branche) else {
        c.valeur = "Mode d'alimentation non communiqué par Windows.".into();
        return c;
    };
    if a.plan.is_none() {
        c.valeur = "Mode d'alimentation non communiqué par Windows.".into();
        return c;
    }
    let source = if branche { "sur secteur" } else { "sur batterie" };
    let mode = mode(a, branche);
    c.valeur = match mode {
        Some((nom, _)) => format!("Mode\u{a0}: {nom}, {source}."),
        None => format!("Plan du fabricant ou personnalisé, {source}."),
    };
    let mut phrases = Vec::new();
    if let Some(p) = r.plan_processeur.filter(|&p| bride(p)) {
        c.verdict = Verdict::ARegler;
        let detail = match (p.0 < 100, p.1 == 0) {
            (true, true) => format!("état maximal à {}\u{a0}%, boost coupé", p.0),
            (true, false) => format!("état maximal à {}\u{a0}%", p.0),
            _ => "boost coupé".to_string(),
        };
        phrases.push(format!(
            "Le plan actif limite le processeur sur secteur ({detail})\u{a0}: c'est souvent un reste d'un «\u{a0}optimiseur\u{a0}» de batterie."
        ));
        let deja_equilibre = a.plan.as_deref() == Some(PLAN_EQUILIBRE);
        if !deja_equilibre && r.equilibre_processeur.is_some_and(|e| !bride(e)) {
            phrases.push("Le plan Équilibré, livré avec Windows, ne le bride pas.".into());
            c.geste = Some(Geste::PlanEquilibre.into());
        } else {
            phrases.push(
                "Dans les options d'alimentation, «\u{a0}Modifier les paramètres du mode\u{a0}» puis «\u{a0}Rétablir les paramètres par défaut de ce mode\u{a0}»."
                    .into(),
            );
            c.action = Some(Action { libelle: "Ouvrir les options d'alimentation", outil: "options-alimentation" });
        }
    } else if mode.is_none() {
        c.valeur.push_str(" Il ne bride pas le processeur sur secteur.");
        if r.plan_processeur.is_none() {
            c.valeur = "Mode d'alimentation du fabricant ou personnalisé\u{a0}: Clean ne sait pas le juger.".into();
        }
    }
    if let Some((_, true)) = mode.filter(|_| branche) {
        c.verdict = pire(c.verdict, Verdict::AVousDeVoir);
        phrases.push("Branché, ce mode bride le processeur pour économiser l'énergie.".into());
        if a.plan.as_deref() == Some(PLAN_ECONOMIE) && r.equilibre_processeur.is_some_and(|e| !bride(e)) {
            c.geste = Some(Geste::PlanEquilibre.into());
        }
    }
    if branche && r.economiseur == Some(true) {
        c.verdict = pire(c.verdict, Verdict::AVousDeVoir);
        phrases.push(
            "L'économiseur d'énergie est actif sur secteur\u{a0}: il réduit le travail en arrière-plan et la luminosité."
                .into(),
        );
    }
    if c.verdict == Verdict::NonLu && (mode.is_some() || r.plan_processeur.is_some()) {
        c.verdict = Verdict::EnOrdre;
    }
    c.phrase = phrases.join(" ");
    c
}

fn bridage(r: &Releve) -> Constat {
    let mut c = constat(
        "bridage",
        "Bridage du processeur",
        "À vous de voir à partir de 5\u{a0}signalements en 7\u{a0}jours, PC branché. Clean n'affirme jamais une surchauffe\u{a0}: Windows ne donne pas la température de façon fiable.",
    );
    let Some(n) = r.bridages else {
        c.valeur = "Bridages du processeur non communiqués par Windows.".into();
        return c;
    };
    c.valeur = if n == 0 {
        "Aucun bridage du processeur signalé en 7\u{a0}jours.".into()
    } else {
        format!(
            "{} de bridage du processeur par le micrologiciel en 7\u{a0}jours.",
            pluriel(n, "signalement", "signalements")
        )
    };
    if n >= BRIDAGES && r.branche != Some(false) {
        c.verdict = Verdict::AVousDeVoir;
        c.phrase = "Le micrologiciel limite la vitesse du processeur, souvent à cause de la chaleur ou d'un chargeur trop faible\u{a0}: dégagez les aérations, choisissez le mode de refroidissement «\u{a0}performances\u{a0}» de l'outil du fabricant, branchez le chargeur d'origine."
            .into();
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
        "À régler sans antivirus actif, avec plusieurs antivirus actifs, ou avec des définitions de Microsoft Defender de plus de 7\u{a0}jours\u{a0}; à vous de voir si l'un d'eux n'a plus donné signe de vie depuis 30\u{a0}jours, ou sans analyse rapide de Defender depuis 14\u{a0}jours.",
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
    // Microsoft Defender, quand c'est lui qui protège : ses définitions et sa dernière analyse.
    let defender =
        r.defender_actif == Some(true) && (actifs.is_empty() || (actifs.len() == 1 && est_defender(&actifs[0].nom)));
    if defender && c.verdict != Verdict::ARegler {
        if let Some(j) = r.defender_signatures.filter(|j| (SIGNATURES_ANCIENNES..JAMAIS).contains(j)) {
            c.verdict = Verdict::ARegler;
            c.phrase = format!(
                "Les définitions de virus de Microsoft Defender ont {}\u{a0}: Windows Update les met à jour.",
                pluriel(j, "jour", "jours")
            );
            c.action = Some(Action { libelle: "Ouvrir Windows Update", outil: "windows-update-accueil" });
        } else if let Some(j) = r.defender_analyse.filter(|&j| j >= ANALYSE_ANCIENNE) {
            c.verdict = pire(c.verdict, Verdict::AVousDeVoir);
            c.phrase = if j >= JAMAIS {
                "Microsoft Defender n'a jamais fait d'analyse rapide.".into()
            } else {
                format!("Dernière analyse rapide de Microsoft Defender il y a {}.", pluriel(j, "jour", "jours"))
            };
            c.geste = Some(Geste::AnalyseDefender.into());
        }
    }
    c
}

fn demarrage(r: &Releve, x: &Externes) -> Constat {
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
    if let Some(s) = r.services_tiers.filter(|&s| s > 0) {
        let services = format!(
            "{} d'autres éditeurs {} aussi avec Windows\u{a0}; Clean ne coupe jamais un service.",
            pluriel(s, "service", "services"),
            if s > 1 { "démarrent" } else { "démarre" }
        );
        c.phrase = if c.phrase.is_empty() { services } else { format!("{} {services}", c.phrase) };
    }
    c
}

fn plantages(r: &Releve) -> Constat {
    let mut c = constat(
        "plantages",
        "Plantages et blocages",
        "À vous de voir dès qu'un programme plante ou se fige 3\u{a0}fois en 30\u{a0}jours, dès qu'un écran bleu est noté, ou à partir de 3\u{a0}arrêts inattendus.",
    );
    c.action = Some(Action { libelle: "Ouvrir le Moniteur de fiabilité", outil: "fiabilite" });
    let Some(p) = &r.plantages else {
        c.valeur = "Journal des plantages non lu.".into();
        return c;
    };
    let total: u64 = p.iter().map(|x| x.1).sum();
    let mut valeur = if total == 0 {
        "Aucun plantage ni blocage de programme en 30\u{a0}jours.".to_string()
    } else {
        format!("{} de programmes en 30\u{a0}jours.", pluriel(total, "plantage ou blocage", "plantages ou blocages"))
    };
    let bleus = r.ecrans_bleus.unwrap_or(0);
    let arrets = r.arrets_inattendus.unwrap_or(0);
    if bleus > 0 || arrets > 0 {
        let mut windows = Vec::new();
        if bleus > 0 {
            windows.push(pluriel(bleus, "écran bleu", "écrans bleus"));
        }
        if arrets > 0 {
            windows.push(pluriel(arrets, "arrêt inattendu", "arrêts inattendus"));
        }
        valeur.push_str(&format!(" Windows\u{a0}: {}.", windows.join(", ")));
    }
    c.valeur = valeur;
    let mut phrases = Vec::new();
    if bleus > 0 {
        phrases.push(
            "Un écran bleu vient le plus souvent d'un pilote ou du matériel\u{a0}: le Moniteur de fiabilité dit lequel\u{a0}; les pilotes se mettent à jour par Windows Update.".to_string(),
        );
    }
    if arrets >= ARRETS_INATTENDUS {
        phrases.push(
            "Un arrêt inattendu vient d'une coupure de courant, du bouton d'alimentation maintenu, d'une batterie vide ou d'un plantage.".to_string(),
        );
    }
    let frequents: Vec<String> = p
        .iter()
        .filter(|x| x.1 >= PLANTAGES_PROGRAMME)
        .take(3)
        .map(|(nom, n)| format!("{nom} ({})", format::nombre(*n)))
        .collect();
    if !frequents.is_empty() {
        phrases.push(format!(
            "Le plus souvent\u{a0}: {}. Une mise à jour ou une réinstallation du programme règle souvent le problème.",
            frequents.join(", ")
        ));
    }
    c.verdict = if phrases.is_empty() { Verdict::EnOrdre } else { Verdict::AVousDeVoir };
    c.phrase = phrases.join(" ");
    c
}

fn materiel(r: &Releve) -> Constat {
    let mut c = constat(
        "materiel",
        "Mémoire installée et BIOS",
        "À vous de voir quand plus de 25\u{a0}% de la mémoire installée échappe à Windows. Vitesse de la mémoire et date du BIOS montrées sans verdict\u{a0}: Windows ne permet pas d'en juger.",
    );
    let Some(installee) = r.memoire_installee else {
        c.valeur = "Mémoire installée non communiquée par Windows.".into();
        return c;
    };
    let mut morceaux = vec![format!("{} installés", format::taille(installee))];
    if let Some((emplacements, barrettes)) = r.emplacements.filter(|&(e, b)| b > 0 && b <= e) {
        morceaux.push(format!(
            "{} pour {}",
            pluriel(barrettes, "barrette", "barrettes"),
            pluriel(emplacements, "emplacement", "emplacements")
        ));
    }
    if let Some((configuree, annoncee)) = r.memoire_vitesse {
        morceaux.push(if configuree < annoncee {
            format!("à {}\u{a0}MT/s ({} annoncés)", format::nombre(configuree), format::nombre(annoncee))
        } else {
            format!("à {}\u{a0}MT/s", format::nombre(configuree))
        });
    }
    c.valeur = format!("{}.", morceaux.join(", "));
    if let Some(bios) = &r.bios {
        c.valeur.push_str(&format!(" BIOS du {}.", date_iso(bios)));
    }
    let visible = r.memoire_totale.unwrap_or(installee);
    let cachee = installee.saturating_sub(visible);
    if pourcent(cachee, installee) >= MEMOIRE_CACHEE {
        c.verdict = Verdict::AVousDeVoir;
        c.phrase = format!(
            "{} de mémoire échappent à Windows\u{a0}: l'option «\u{a0}Mémoire maximale\u{a0}» de msconfig (onglet Démarrage, Options avancées) ou le BIOS la réserve. Si ce n'est pas voulu, décochez cette option.",
            format::taille(cachee)
        );
        c.action = Some(Action { libelle: "Ouvrir la configuration du système", outil: "msconfig" });
    } else {
        c.verdict = Verdict::EnOrdre;
        if let Some((e, b)) = r.emplacements.filter(|&(e, b)| b > 0 && b < e)
            && r.memoire_totale.is_some_and(|t| t <= MEMOIRE_MODESTE)
        {
            c.phrase = format!(
                "{}\u{a0}: une barrette identique à la vôtre augmente la mémoire, et souvent sa vitesse (double canal).",
                pluriel(e - b, "emplacement libre", "emplacements libres")
            );
        }
    }
    c
}

fn affichage(r: &Releve) -> Constat {
    let mut c = constat(
        "affichage",
        "Carte graphique et écran",
        "À régler avec le pilote d'affichage de base de Microsoft\u{a0}; à vous de voir quand un écran qui accepte 75\u{a0}Hz ou plus tourne en dessous.",
    );
    let Some(cartes) = r.affichage.as_ref().filter(|c| !c.is_empty()) else {
        c.valeur = "Cartes graphiques non communiquées par Windows.".into();
        return c;
    };
    if let Some(base) = cartes.iter().find(|a| a.base) {
        c.verdict = Verdict::ARegler;
        c.valeur = format!("{}\u{a0}: pilote d'affichage de base de Microsoft.", base.nom);
        c.phrase = "Sans le pilote de la carte graphique, Windows dessine tout au processeur\u{a0}: installez-le par les mises à jour facultatives de Windows Update, ou depuis le site du fabricant du PC."
            .into();
        c.action =
            Some(Action { libelle: "Ouvrir les mises à jour facultatives", outil: "mises-a-jour-facultatives" });
        return c;
    }
    // Une carte sans écran (le processeur graphique d'un portable qui calcule pour l'autre) annonce
    // parfois une fréquence, mais pas de maximale : elle est nommée sans fréquence.
    let ecran = |a: &Affichage| a.frequence > 0 && a.maximale > 0;
    let ecrans: Vec<&Affichage> = cartes.iter().filter(|a| ecran(a)).collect();
    c.valeur = format!(
        "{}.",
        ecrans
            .iter()
            .map(|a| format!("{}, écran à {}\u{a0}Hz", a.nom, a.frequence))
            .chain(cartes.iter().filter(|a| !ecran(a)).map(|a| a.nom.clone()))
            .collect::<Vec<_>>()
            .join(" ; ")
    );
    c.verdict = Verdict::EnOrdre;
    if let Some(lent) = ecrans.iter().find(|a| a.maximale >= FREQUENCE_RAPIDE && a.frequence < a.maximale) {
        c.verdict = Verdict::AVousDeVoir;
        c.phrase = format!(
            "L'écran relié à {} tourne à {}\u{a0}Hz alors que la carte annonce {}\u{a0}Hz\u{a0}: si votre écran l'accepte, choisissez la fréquence la plus haute dans les paramètres d'affichage avancés.",
            lent.nom, lent.frequence, lent.maximale
        );
        c.action = Some(Action { libelle: "Ouvrir l'affichage avancé", outil: "affichage-avance" });
    }
    c
}

/// Ce que veut dire un code d'erreur du Gestionnaire de périphériques, pour les plus courants.
fn code_peripherique(code: u64) -> &'static str {
    match code {
        1 | 18 | 28 => "pilote absent ou mal installé",
        3 => "pilote endommagé ou mémoire insuffisante",
        10 => "ne peut pas démarrer",
        12 => "ressources insuffisantes",
        14 | 21 => "redémarrage nécessaire",
        19 => "configuration endommagée",
        31 | 39 | 41 => "pilote introuvable ou refusé",
        43 => "a signalé un problème et a été arrêté",
        52 => "pilote non signé",
        _ => "erreur",
    }
}

fn peripheriques(r: &Releve) -> Constat {
    let mut c = constat(
        "peripheriques",
        "Périphériques",
        "À vous de voir dès qu'un périphérique branché signale une erreur à Windows (sauf un périphérique désactivé par vous).",
    );
    c.action =
        Some(Action { libelle: "Ouvrir le Gestionnaire de périphériques", outil: "gestionnaire-peripheriques" });
    let Some(liste) = &r.peripheriques else {
        c.valeur = "État des périphériques non communiqué par Windows.".into();
        return c;
    };
    if liste.is_empty() {
        c.verdict = Verdict::EnOrdre;
        c.valeur = "Aucun périphérique en erreur.".into();
        c.action = None;
        return c;
    }
    c.verdict = Verdict::AVousDeVoir;
    c.valeur = format!(
        "{}\u{a0}: {}.",
        pluriel(liste.len() as u64, "périphérique en erreur", "périphériques en erreur"),
        liste
            .iter()
            .take(4)
            .map(|(nom, code)| format!("{nom} ({})", code_peripherique(*code)))
            .collect::<Vec<_>>()
            .join(", ")
    );
    c.phrase = "Une mise à jour du pilote par Windows Update corrige souvent l'erreur\u{a0}; le Gestionnaire de périphériques en dit plus."
        .into();
    c
}

fn erreurs_disque(r: &Releve) -> Constat {
    let mut c = constat(
        "erreurs-disque",
        "Erreurs des disques",
        "À vous de voir dès qu'une erreur ou un réessai de disque est noté par Windows en 30\u{a0}jours.",
    );
    let Some(n) = r.erreurs_disque else {
        c.valeur = "Journal des disques non lu.".into();
        return c;
    };
    if n == 0 {
        c.verdict = Verdict::EnOrdre;
        c.valeur = "Aucune erreur de disque notée en 30\u{a0}jours.".into();
    } else {
        c.verdict = Verdict::AVousDeVoir;
        c.valeur = format!(
            "{} en 30\u{a0}jours.",
            pluriel(n, "erreur ou réessai de disque noté", "erreurs ou réessais de disque notés")
        );
        c.phrase = "Sauvegardez vos fichiers\u{a0}: des erreurs répétées annoncent souvent un disque qui faiblit, et chaque réessai fige le PC quelques secondes. L'état de chaque disque est dans les Paramètres."
            .into();
        c.action = Some(Action { libelle: "Ouvrir Disques et volumes", outil: "disques-volumes" });
    }
    c
}

fn demarrage_windows(r: &Releve) -> Constat {
    let mut c = constat(
        "demarrage-windows",
        "Démarrage et arrêt de Windows",
        "À régler quand le fichier d'échange est effacé à chaque arrêt\u{a0}; à vous de voir à partir de 15\u{a0}s passées dans le BIOS, ou avec un lecteur réseau injoignable.",
    );
    if r.temps_bios.is_none() && r.type_demarrage.is_none() && r.efface_echange.is_none() {
        c.valeur = "Démarrage de Windows non communiqué.".into();
        return c;
    }
    let mut morceaux = Vec::new();
    match r.type_demarrage {
        Some(0) => morceaux.push("Dernier démarrage à froid".to_string()),
        Some(1) => morceaux.push("Dernier démarrage par le démarrage rapide".to_string()),
        Some(2) => morceaux.push("Dernier démarrage en sortie de veille prolongée".to_string()),
        _ => {}
    }
    if let Some(ms) = r.temps_bios {
        morceaux.push(format!("{}\u{a0}s dans le BIOS", format!("{:.1}", ms as f64 / 1000.0).replace('.', ",")));
    }
    c.valeur = if morceaux.is_empty() { String::new() } else { format!("{}.", morceaux.join(", ")) };
    c.verdict = Verdict::EnOrdre;
    let mut phrases = Vec::new();
    if r.efface_echange == Some(true) {
        c.verdict = Verdict::ARegler;
        phrases.push("Windows efface le fichier d'échange à chaque arrêt, ce qui allonge l'arrêt de plusieurs minutes\u{a0}: c'est souvent un reste d'un «\u{a0}optimiseur\u{a0}». Le réglage est dans la stratégie de sécurité locale («\u{a0}Arrêt\u{a0}: effacer le fichier d'échange de mémoire virtuelle\u{a0}»).".to_string());
    }
    if let Some(ms) = r.temps_bios.filter(|&ms| ms >= TEMPS_BIOS) {
        c.verdict = pire(c.verdict, Verdict::AVousDeVoir);
        phrases.push(format!(
            "Le BIOS met {}\u{a0}s avant de lancer Windows\u{a0}: l'option «\u{a0}Fast Boot\u{a0}» du BIOS et des périphériques USB débranchés le raccourcissent.",
            ms / 1000
        ));
    }
    if let Some(n) = r.lecteurs_injoignables.filter(|&n| n > 0) {
        c.verdict = pire(c.verdict, Verdict::AVousDeVoir);
        phrases.push(format!(
            "{}\u{a0}: l'Explorateur les attend à l'ouverture. Déconnectez ceux qui ne servent plus (clic droit, Déconnecter).",
            pluriel(n, "lecteur réseau injoignable", "lecteurs réseau injoignables")
        ));
    }
    c.phrase = phrases.join(" ");
    c
}

fn activite(r: &Releve) -> Constat {
    let mut c = constat(
        "activite",
        "Pilotes, disques et graphismes",
        "Mesuré pendant 3\u{a0}secondes\u{a0}: jamais «\u{a0}À régler\u{a0}»\u{a0}; à vous de voir à partir de 5\u{a0}% du processeur en DPC ou en interruptions, 90\u{a0}% d'activité pour un disque, 50\u{a0}% du processeur graphique pour un programme.",
    );
    if r.dpc.is_none() && r.disque_occupe.is_none() && r.gpu.is_none() {
        c.valeur = "Activité des pilotes, des disques et du processeur graphique non communiquée.".into();
        return c;
    }
    let mut morceaux = Vec::new();
    let mut phrases = Vec::new();
    c.verdict = Verdict::EnOrdre;
    if let (Some(dpc), Some(int)) = (r.dpc, r.interruptions) {
        morceaux.push(format!("Pilotes (DPC et interruptions)\u{a0}: {} du processeur", part(dpc + int)));
        if dpc >= DPC_ELEVES || int >= DPC_ELEVES {
            c.verdict = Verdict::AVousDeVoir;
            phrases.push("Autant de temps passé dans les pilotes vient souvent d'un pilote réseau, son ou de stockage\u{a0}: saccades, son qui grésille. Mettez les pilotes à jour par Windows Update.".to_string());
        }
    }
    if let Some((nom, occupe)) = &r.disque_occupe {
        morceaux.push(format!("disque le plus actif ({nom})\u{a0}: {}", part(*occupe)));
        if *occupe >= DISQUE_OCCUPE {
            c.verdict = Verdict::AVousDeVoir;
            phrases.push("Le disque était presque toujours occupé\u{a0}: l'onglet Disque du Moniteur de ressources dit quel programme le lit ou l'écrit.".to_string());
            c.action = Some(Action { libelle: "Ouvrir le Moniteur de ressources", outil: "moniteur-ressources" });
        }
    }
    if let Some((nom, gpu)) = &r.gpu {
        morceaux.push(format!("processeur graphique\u{a0}: {nom} à {}", part(*gpu)));
        if *gpu >= GPU_OCCUPE {
            c.verdict = Verdict::AVousDeVoir;
            phrases.push(format!(
                "{nom} occupait le processeur graphique\u{a0}: normal pour un jeu ou un montage vidéo, pas pour un fond d'écran animé."
            ));
        }
    }
    let texte = morceaux.join(", ");
    let mut lettres = texte.chars();
    c.valeur = match lettres.next() {
        Some(p) => format!("{}{}.", p.to_uppercase(), lettres.as_str()),
        None => String::new(),
    };
    c.phrase = phrases.join(" ");
    c
}

fn jeux(r: &Releve) -> Constat {
    let mut c = constat(
        "jeux",
        "Jeux",
        "À vous de voir quand le Mode Jeu est coupé, ou quand la Game Bar enregistre en continu.",
    );
    if r.mode_jeu.is_none() && r.capture.is_none() {
        c.valeur = "Réglages des jeux non lus.".into();
        return c;
    }
    let mut morceaux = Vec::new();
    if let Some(m) = r.mode_jeu {
        morceaux.push(if m { "Mode Jeu actif" } else { "Mode Jeu coupé" });
    }
    if let Some(e) = r.capture {
        morceaux.push(if e { "enregistrement en continu actif" } else { "pas d'enregistrement en continu" });
    }
    c.valeur = format!("{}.", morceaux.join(", "));
    c.verdict = Verdict::EnOrdre;
    let mut phrases = Vec::new();
    if r.capture == Some(true) {
        c.verdict = Verdict::AVousDeVoir;
        phrases.push("La Game Bar garde en continu les dernières minutes de jeu, ce qui coûte des images par seconde.");
        c.action = Some(Action { libelle: "Ouvrir Captures", outil: "captures" });
    }
    if r.mode_jeu == Some(false) {
        c.verdict = Verdict::AVousDeVoir;
        phrases.push(
            "Le Mode Jeu donne la priorité au jeu en cours et retarde les mises à jour de Windows pendant la partie.",
        );
        c.action = Some(Action { libelle: "Ouvrir Mode Jeu", outil: "mode-jeu" });
    }
    c.phrase = phrases.join(" ");
    c
}

fn reseau(r: &Releve) -> Constat {
    let mut c = constat(
        "reseau",
        "Réseau",
        "À vous de voir avec un câble Ethernet relié à 100\u{a0}Mb/s ou moins, ou avec un proxy réglé. Clean ne lit que les réglages de ce PC\u{a0}: aucun test de débit.",
    );
    let Some(liens) = &r.reseau else {
        c.valeur = "Connexions réseau non communiquées par Windows.".into();
        return c;
    };
    let mut morceaux: Vec<String> = liens
        .iter()
        .map(|l| {
            let nom = if l.filaire {
                "Câble Ethernet"
            } else if l.sans_fil {
                "Wi-Fi"
            } else {
                "Connexion"
            };
            format!("{nom} relié à {}", debit(l.debit))
        })
        .collect();
    if morceaux.is_empty() {
        morceaux.push("Aucune connexion réseau reliée".into());
    }
    if r.vpn == Some(true) {
        morceaux.push("VPN de Windows connecté".into());
    }
    if r.proxy == Some(true) {
        morceaux.push("proxy réglé".into());
    }
    c.valeur = format!("{}.", morceaux.join(", "));
    c.verdict = Verdict::EnOrdre;
    let mut phrases = Vec::new();
    if let Some(l) = liens.iter().find(|l| l.filaire && l.debit > 0 && l.debit <= LIEN_LENT) {
        c.verdict = Verdict::AVousDeVoir;
        phrases.push(format!(
            "Le câble Ethernet n'est relié qu'à {}\u{a0}: un câble abîmé ou ancien, ou une prise limitée, bride la connexion.",
            debit(l.debit)
        ));
    }
    if r.proxy == Some(true) {
        c.verdict = Verdict::AVousDeVoir;
        phrases.push("Un proxy fait passer la navigation par un autre ordinateur\u{a0}: si vous ne l'avez pas réglé vous-même, un logiciel indésirable l'a peut-être fait.".to_string());
        c.action = Some(Action { libelle: "Ouvrir Proxy", outil: "proxy" });
    }
    c.phrase = phrases.join(" ");
    c
}

/// Les points de l'écran, du plus urgent au plus calme : À régler, À vous de voir, Non lu, En ordre ;
/// à verdict égal, dans l'ordre des specs 015 et 020. Sans mesure des processus (bilan), pas de
/// points « Processeur » ni « Pilotes, disques et graphismes ».
pub fn constats(r: &Releve, x: &Externes) -> Vec<Constat> {
    let mut tous = vec![redemarrage(r), memoire(r)];
    if r.programmes.is_some() {
        tous.extend([processeur(r), activite(r)]);
    }
    tous.extend([
        disque(r, x),
        optimisation(r, x),
        alimentation(r),
        bridage(r),
        echange(r),
        antivirus(r, x),
        demarrage(r, x),
        plantages(r),
        materiel(r),
        affichage(r),
        peripheriques(r),
        erreurs_disque(r),
        demarrage_windows(r),
        jeux(r),
        reseau(r),
    ]);
    tous.sort_by_key(|c| c.verdict);
    tous
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MAINTENANT: u64 = 1_796_300_000;

    fn complet() -> Value {
        let mut j = json!({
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
            "defender": {"mode": "Normal", "temps_reel": true, "analyse": 2, "signatures": 0},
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
        });
        let plus = json!({
            "plantages": [{"nom": "programme-a.exe", "nombre": 2}, {"nom": "programme-b.exe", "nombre": 1}],
            "arrets_inattendus": 1,
            "ecrans_bleus": 0,
            "memoire_insuffisante": 0,
            "validee": {"charge": 8 * GO, "limite": 20 * GO},
            "non_paginee": 300 * 1024 * 1024,
            "pages_lues": 12.5,
            "memoire_installee": 16 * GO,
            "emplacements": 2,
            "barrettes": 2,
            "memoire_vitesse": {"configuree": 5600, "annoncee": 5600},
            "bios": "2025-11-20",
            "plan_processeur": {"maximal": 100, "boost": 2},
            "equilibre_processeur": {"maximal": 100, "boost": 2},
            "economiseur": "Off",
            "batterie": true,
            "bridages": 0,
            "affichage": [{"nom": "Carte Exemple", "inf": "oem12.inf", "frequence": 144, "maximale": 144}, {"nom": "Carte Seconde", "inf": "oem3.inf", "frequence": 0, "maximale": 0}],
            "peripheriques": [],
            "erreurs_disque": 0,
            "trim_coupe": false,
            "temps_bios": 4200,
            "type_demarrage": 0,
            "efface_echange": 0,
            "lecteurs_injoignables": 0,
            "dpc": 0.4,
            "interruptions": 0.3,
            "disques": [{"nom": "0 C:", "occupe": 4.0}, {"nom": "1 D:", "occupe": 1.0}],
            "gpu": {"nom": "programme-a", "part": 3.5},
            "mode_jeu": true,
            "capture": false,
            "reseau": [{"medium": 9, "debit": 866_700_000}],
            "proxy": false,
            "vpn": false,
            "services_tiers": 12,
        });
        for (cle, valeur) in plus.as_object().unwrap() {
            j[cle] = valeur.clone();
        }
        j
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
        assert_eq!(c.len(), 19);
        assert!(c.iter().all(|c| c.geste.is_none()), "aucun geste quand tout est en ordre");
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
            // Sans la lecture du plan par l'API (spec 020) : le mode seul décide.
            j.as_object_mut().unwrap().remove("plan_processeur");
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
        assert_eq!(c.len(), 17, "sans mesure des processus, ni Processeur ni Pilotes, disques et graphismes");
        assert!(c.iter().all(|c| c.geste.is_none()), "aucun geste sans mesure");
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
    fn valeurs_lisibles_de_la_spec_020() {
        let c = constats(&depuis_json(&complet()), &externes());
        let valeur = |id: &str| par_id(&c, id).valeur.clone();
        assert_eq!(
            valeur("plantages"),
            "3\u{a0}plantages ou blocages de programmes en 30\u{a0}jours. Windows\u{a0}: 1\u{a0}arrêt inattendu."
        );
        assert_eq!(
            valeur("materiel"),
            "16,0\u{a0}Go installés, 2\u{a0}barrettes pour 2\u{a0}emplacements, à 5\u{202f}600\u{a0}MT/s. BIOS du 20/11/2025."
        );
        assert_eq!(valeur("affichage"), "Carte Exemple, écran à 144\u{a0}Hz ; Carte Seconde.");
        assert_eq!(valeur("reseau"), "Wi-Fi relié à 866,7\u{a0}Mb/s.");
        assert_eq!(valeur("jeux"), "Mode Jeu actif, pas d'enregistrement en continu.");
        assert_eq!(valeur("demarrage-windows"), "Dernier démarrage à froid, 4,2\u{a0}s dans le BIOS.");
        assert_eq!(
            valeur("activite"),
            "Pilotes (DPC et interruptions)\u{a0}: 0,7\u{a0}% du processeur, disque le plus actif (0 C:)\u{a0}: 4,0\u{a0}%, processeur graphique\u{a0}: programme-a à 3,5\u{a0}%."
        );
        assert!(valeur("memoire").contains("fichier d'échange compris\u{a0}: 8,0\u{a0}Go sur 20,0\u{a0}Go."));
        assert!(par_id(&c, "demarrage").phrase.starts_with("12\u{a0}services d'autres éditeurs démarrent aussi"));
        assert_eq!(
            (part(0.04), part(9.94), part(12.4)),
            ("0,0\u{a0}%".into(), "9,9\u{a0}%".into(), "12\u{a0}%".into())
        );
        assert_eq!(
            (debit(1_000_000_000), debit(100_000_000), debit(2_500_000_000)),
            ("1\u{a0}Gb/s".into(), "100\u{a0}Mb/s".into(), "2,5\u{a0}Gb/s".into())
        );
    }

    #[test]
    fn plantages_et_arrets_aux_bornes() {
        let x = externes();
        let mut j = complet();
        assert_eq!(verdict(&j, &x, "plantages"), Verdict::EnOrdre);
        j["plantages"][0]["nombre"] = json!(3);
        let c = par_id(&constats(&depuis_json(&j), &x), "plantages").clone();
        assert_eq!(c.verdict, Verdict::AVousDeVoir);
        assert!(c.phrase.contains("Le plus souvent\u{a0}: programme-a.exe (3)."), "{}", c.phrase);
        assert_eq!(c.action.unwrap().outil, "fiabilite");
        let mut j = complet();
        j["arrets_inattendus"] = json!(2);
        assert_eq!(verdict(&j, &x, "plantages"), Verdict::EnOrdre);
        j["arrets_inattendus"] = json!(3);
        assert_eq!(verdict(&j, &x, "plantages"), Verdict::AVousDeVoir);
        let j = avec("ecrans_bleus", json!(1));
        let c = par_id(&constats(&depuis_json(&j), &x), "plantages").clone();
        assert_eq!(c.verdict, Verdict::AVousDeVoir, "un écran bleu suffit");
        assert!(c.valeur.ends_with("Windows\u{a0}: 1\u{a0}écran bleu, 1\u{a0}arrêt inattendu."), "{}", c.valeur);
        // Aucun plantage : en ordre, phrase vide.
        let j = avec("plantages", json!([]));
        assert_eq!(
            par_id(&constats(&depuis_json(&j), &x), "plantages").valeur,
            "Aucun plantage ni blocage de programme en 30\u{a0}jours. Windows\u{a0}: 1\u{a0}arrêt inattendu."
        );
    }

    #[test]
    fn memoire_reservee_manques_et_pilotes() {
        let x = externes();
        let c = |cle: &str, v: Value| par_id(&constats(&depuis_json(&avec(cle, v)), &x), "memoire").clone();
        // Réservée : 89 % en ordre, 90 % à régler.
        assert_eq!(c("validee", json!({"charge": 89, "limite": 100})).verdict, Verdict::EnOrdre);
        let m = c("validee", json!({"charge": 90, "limite": 100}));
        assert_eq!(m.verdict, Verdict::ARegler);
        assert!(m.phrase.contains("presque toute la mémoire"));
        // Windows a manqué de mémoire : à vous de voir.
        let m = c("memoire_insuffisante", json!(2));
        assert_eq!(m.verdict, Verdict::AVousDeVoir);
        assert!(m.phrase.contains("manqué de mémoire 2\u{a0}fois en 30\u{a0}jours"));
        // Pages lues : 999 en ordre, 1 000 à vous de voir.
        assert_eq!(c("pages_lues", json!(999.4)).verdict, Verdict::EnOrdre);
        assert_eq!(c("pages_lues", json!(1000.0)).verdict, Verdict::AVousDeVoir);
        // Pilotes : 10 % de 16 Go, à vous de voir.
        assert_eq!(c("non_paginee", json!(GO)).verdict, Verdict::EnOrdre);
        let m = c("non_paginee", json!(16 * GO / 10));
        assert_eq!(m.verdict, Verdict::AVousDeVoir);
        assert!(m.phrase.contains("un pilote qui fuit"));
        // La machine de WSL : une phrase, sans changer le verdict.
        let mut j = complet();
        j["processus"][0]["nom"] = json!("VmmemWSL");
        j["processus"][0]["memoire"] = json!(5 * GO);
        let m = par_id(&constats(&depuis_json(&j), &x), "memoire").clone();
        assert_eq!(m.verdict, Verdict::EnOrdre);
        assert!(m.phrase.contains(".wslconfig"), "{}", m.phrase);
    }

    #[test]
    fn plan_bride_et_geste_du_plan_equilibre() {
        let cas = |plan: &str, processeur: Value, equilibre: Value| {
            let mut j = complet();
            j["alimentation"] = json!({"plan": plan, "secteur": MODE_EQUILIBRE, "batterie": MODE_EQUILIBRE});
            j["plan_processeur"] = processeur;
            j["equilibre_processeur"] = equilibre;
            alimentation(&depuis_json(&j))
        };
        let sain = json!({"maximal": 100, "boost": 2});
        // Plan du fabricant bridé à 50 % : à régler, le plan Équilibré proposé.
        let c = cas("64a64f24-0000-0000-0000-000000000000", json!({"maximal": 50, "boost": 2}), sain.clone());
        assert_eq!(c.verdict, Verdict::ARegler);
        assert!(c.phrase.contains("(état maximal à 50\u{a0}%)"), "{}", c.phrase);
        assert_eq!(c.geste.as_ref().map(|g| g.id), Some(Geste::PlanEquilibre));
        // Boost coupé : bridé aussi.
        let c = cas(PLAN_PERFORMANCES, json!({"maximal": 100, "boost": 0}), sain.clone());
        assert_eq!((c.verdict, c.geste.map(|g| g.id)), (Verdict::ARegler, Some(Geste::PlanEquilibre)));
        // Équilibré lui-même bridé : pas de geste, les options d'alimentation.
        let c = cas(PLAN_EQUILIBRE, json!({"maximal": 80, "boost": 0}), json!({"maximal": 80, "boost": 0}));
        assert_eq!(c.verdict, Verdict::ARegler);
        assert!(c.geste.is_none());
        assert_eq!(c.action.unwrap().outil, "options-alimentation");
        // Plan du fabricant qui ne bride pas : en ordre, et dit.
        let c = cas("64a64f24-0000-0000-0000-000000000000", sain.clone(), sain.clone());
        assert_eq!(c.verdict, Verdict::EnOrdre);
        assert_eq!(
            c.valeur,
            "Plan du fabricant ou personnalisé, sur secteur. Il ne bride pas le processeur sur secteur."
        );
        // Plan Économie d'énergie branché : à vous de voir, le plan Équilibré proposé.
        let c = cas(PLAN_ECONOMIE, json!({"maximal": 100, "boost": 1}), sain.clone());
        assert_eq!((c.verdict, c.geste.map(|g| g.id)), (Verdict::AVousDeVoir, Some(Geste::PlanEquilibre)));
        // Économiseur d'énergie sur secteur : à vous de voir ; sur batterie, normal.
        let mut j = avec("economiseur", json!("On"));
        assert_eq!(alimentation(&depuis_json(&j)).verdict, Verdict::AVousDeVoir);
        j["source"] = json!("Offline");
        assert_eq!(alimentation(&depuis_json(&j)).verdict, Verdict::EnOrdre);
    }

    #[test]
    fn bridage_du_processeur() {
        let x = externes();
        assert_eq!(verdict(&avec("bridages", json!(4)), &x, "bridage"), Verdict::EnOrdre);
        assert_eq!(verdict(&avec("bridages", json!(5)), &x, "bridage"), Verdict::AVousDeVoir);
        let mut j = avec("bridages", json!(40));
        j["source"] = json!("Offline");
        assert_eq!(verdict(&j, &x, "bridage"), Verdict::EnOrdre, "sur batterie, le bridage est attendu");
    }

    #[test]
    fn trim_coupe_sur_le_ssd() {
        let x = externes();
        let j = avec("trim_coupe", json!(true));
        let c = par_id(&constats(&depuis_json(&j), &x), "optimisation").clone();
        assert_eq!((c.verdict, c.geste.map(|g| g.id)), (Verdict::ARegler, Some(Geste::ReactiverTrim)));
        assert!(c.valeur.ends_with("TRIM est coupé."));
        // Sur un disque dur, TRIM ne compte pas.
        let mut j = avec("trim_coupe", json!(true));
        j["disque_systeme"] = json!("HDD");
        let c = par_id(&constats(&depuis_json(&j), &x), "optimisation").clone();
        assert!(c.geste.is_none() && !c.valeur.contains("TRIM"));
    }

    #[test]
    fn microsoft_defender_ancien() {
        let x = externes();
        let defender = |analyse: u64, signatures: u64| {
            let mut j = complet();
            j["antivirus"] = json!([]);
            j["defender"] = json!({"mode": "Normal", "temps_reel": true, "analyse": analyse, "signatures": signatures});
            par_id(&constats(&depuis_json(&j), &x), "antivirus").clone()
        };
        assert_eq!(defender(13, 6).verdict, Verdict::EnOrdre);
        let c = defender(14, 0);
        assert_eq!((c.verdict, c.geste.map(|g| g.id)), (Verdict::AVousDeVoir, Some(Geste::AnalyseDefender)));
        assert!(c.phrase.contains("il y a 14\u{a0}jours"));
        assert_eq!(defender(u32::MAX as u64, 0).phrase, "Microsoft Defender n'a jamais fait d'analyse rapide.");
        let c = defender(2, 7);
        assert_eq!((c.verdict, c.geste.is_none()), (Verdict::ARegler, true));
        assert_eq!(c.action.unwrap().outil, "windows-update-accueil");
        // Un autre antivirus protège : Defender n'est pas jugé.
        let mut j = complet();
        j["defender"] = json!({"mode": "Passive", "temps_reel": false, "analyse": 400, "signatures": 400});
        assert_eq!(verdict(&j, &x, "antivirus"), Verdict::EnOrdre);
    }

    #[test]
    fn materiel_affichage_et_peripheriques() {
        let x = externes();
        // Mémoire cachée : 24 % en ordre, 25 % à vous de voir avec msconfig.
        let mut j = complet();
        j["memoire_installee"] = json!(16 * GO);
        j["memoire_totale"] = json!(12 * GO + GO / 10);
        assert_eq!(verdict(&j, &x, "materiel"), Verdict::EnOrdre);
        j["memoire_totale"] = json!(12 * GO);
        let c = par_id(&constats(&depuis_json(&j), &x), "materiel").clone();
        assert_eq!((c.verdict, c.action.unwrap().outil), (Verdict::AVousDeVoir, "msconfig"));
        // Emplacement libre et mémoire modeste : un conseil, sans verdict.
        let mut j = complet();
        j["barrettes"] = json!(1);
        j["memoire_totale"] = json!(8 * GO);
        j["memoire_installee"] = json!(8 * GO);
        let c = par_id(&constats(&depuis_json(&j), &x), "materiel").clone();
        assert_eq!(c.verdict, Verdict::EnOrdre);
        assert!(c.phrase.starts_with("1\u{a0}emplacement libre"), "{}", c.phrase);
        // Vitesse sous l'annonce : montrée, jamais jugée.
        let j = avec("memoire_vitesse", json!({"configuree": 4800, "annoncee": 6000}));
        let c = par_id(&constats(&depuis_json(&j), &x), "materiel").clone();
        assert_eq!(c.verdict, Verdict::EnOrdre);
        assert!(c.valeur.contains("à 4\u{202f}800\u{a0}MT/s (6\u{202f}000 annoncés)"), "{}", c.valeur);
        // Pilote d'affichage de base : à régler.
        let j =
            avec("affichage", json!([{"nom": "Carte de base", "inf": "display.inf", "frequence": 60, "maximale": 60}]));
        let c = par_id(&constats(&depuis_json(&j), &x), "affichage").clone();
        assert_eq!((c.verdict, c.action.unwrap().outil), (Verdict::ARegler, "mises-a-jour-facultatives"));
        // Écran à 60 Hz sur 144 : à vous de voir ; 60 sur 60 : en ordre.
        let j = avec("affichage", json!([{"nom": "Carte", "inf": "oem1.inf", "frequence": 60, "maximale": 144}]));
        assert_eq!(verdict(&j, &x, "affichage"), Verdict::AVousDeVoir);
        let j = avec("affichage", json!([{"nom": "Carte", "inf": "oem1.inf", "frequence": 60, "maximale": 70}]));
        assert_eq!(verdict(&j, &x, "affichage"), Verdict::EnOrdre, "sous 75 Hz, l'écart ne compte pas");
        // Périphérique en erreur.
        let j = avec("peripheriques", json!([{"nom": "Lecteur Exemple", "code": 28}]));
        let c = par_id(&constats(&depuis_json(&j), &x), "peripheriques").clone();
        assert_eq!(c.verdict, Verdict::AVousDeVoir);
        assert_eq!(c.valeur, "1\u{a0}périphérique en erreur\u{a0}: Lecteur Exemple (pilote absent ou mal installé).");
        assert_eq!(c.action.unwrap().outil, "gestionnaire-peripheriques");
    }

    #[test]
    fn disques_demarrage_activite_jeux_reseau() {
        let x = externes();
        let un = |cle: &str, v: Value, id: &str| par_id(&constats(&depuis_json(&avec(cle, v)), &x), id).clone();
        let c = un("erreurs_disque", json!(2), "erreurs-disque");
        assert_eq!((c.verdict, c.action.unwrap().outil), (Verdict::AVousDeVoir, "disques-volumes"));
        assert!(c.phrase.starts_with("Sauvegardez"));
        // Démarrage de Windows.
        assert_eq!(un("efface_echange", json!(1), "demarrage-windows").verdict, Verdict::ARegler);
        assert_eq!(un("temps_bios", json!(14_999), "demarrage-windows").verdict, Verdict::EnOrdre);
        assert_eq!(un("temps_bios", json!(15_000), "demarrage-windows").verdict, Verdict::AVousDeVoir);
        assert_eq!(un("lecteurs_injoignables", json!(1), "demarrage-windows").verdict, Verdict::AVousDeVoir);
        assert!(
            un("type_demarrage", json!(1), "demarrage-windows")
                .valeur
                .starts_with("Dernier démarrage par le démarrage rapide")
        );
        // Activité pendant la mesure : jamais « À régler ».
        assert_eq!(un("dpc", json!(4.9), "activite").verdict, Verdict::EnOrdre);
        assert_eq!(un("dpc", json!(5.0), "activite").verdict, Verdict::AVousDeVoir);
        assert_eq!(un("interruptions", json!(30.0), "activite").verdict, Verdict::AVousDeVoir);
        let c = un("disques", json!([{"nom": "0 C:", "occupe": 100.0}]), "activite");
        assert_eq!((c.verdict, c.action.unwrap().outil), (Verdict::AVousDeVoir, "moniteur-ressources"));
        assert_eq!(un("gpu", json!({"nom": "fond-anime", "part": 50.0}), "activite").verdict, Verdict::AVousDeVoir);
        // Jeux.
        let c = un("mode_jeu", json!(false), "jeux");
        assert_eq!((c.verdict, c.action.unwrap().outil), (Verdict::AVousDeVoir, "mode-jeu"));
        let c = un("capture", json!(true), "jeux");
        assert_eq!((c.verdict, c.action.unwrap().outil), (Verdict::AVousDeVoir, "captures"));
        // Réseau.
        let c = un("reseau", json!([{"medium": 14, "debit": 100_000_000}]), "reseau");
        assert_eq!(c.verdict, Verdict::AVousDeVoir);
        assert_eq!(c.valeur, "Câble Ethernet relié à 100\u{a0}Mb/s.");
        assert_eq!(un("reseau", json!([{"medium": 14, "debit": 1_000_000_000}]), "reseau").verdict, Verdict::EnOrdre);
        let c = un("proxy", json!(true), "reseau");
        assert_eq!((c.verdict, c.action.unwrap().outil), (Verdict::AVousDeVoir, "proxy"));
        assert_eq!(un("reseau", json!([]), "reseau").valeur, "Aucune connexion réseau reliée.");
    }

    #[test]
    fn gestes_nommes_et_bornes() {
        for g in Geste::TOUS {
            let v = GesteVue::from(g);
            assert!(!v.libelle.is_empty() && v.libelle.chars().count() <= 30, "{}", v.libelle);
            assert!(!v.libelle.starts_with("Ce qu"), "{}", v.libelle);
            assert!(v.confirmation.len() > 40);
            // L'invite UAC est dite par la fenêtre, une fois ; la commande est à part (spec 022).
            assert!(!v.confirmation.contains("droits administrateur"), "{}", v.confirmation);
            assert!(!v.confirmation.contains("fsutil"), "{}", v.confirmation);
        }
        assert_eq!(Geste::ReactiverTrim.commande(), Some("fsutil behavior set DisableDeleteNotify NTFS 0"));
        assert_eq!(serde_json::to_value(Geste::PlanEquilibre).unwrap(), json!("plan-equilibre"));
        assert_eq!(serde_json::from_value::<Geste>(json!("reactiver-trim")).unwrap(), Geste::ReactiverTrim);
        assert!(serde_json::from_value::<Geste>(json!("autre")).is_err());
        assert_eq!(Geste::TOUS.iter().filter(|g| g.droits()).count(), 1, "seul TRIM demande les droits");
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
        // Spec 020 : un journal sans événement rend 0, pas « non lu ».
        assert!(r.plantages.is_some() && r.erreurs_disque.is_some() && r.bridages.is_some(), "{r:?}");
        assert!(r.memoire_installee.is_some() && r.validee.is_some() && r.dpc.is_some(), "{r:?}");
        assert!(r.equilibre_processeur.is_some(), "plan Équilibré lu par l'API");
    }
}
