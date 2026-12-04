//! Pilotes proposés par Windows Update, en lecture seule (spec 013, ADR 0006).
//!
//! Clean demande à l'agent Windows Update ce qu'il propose (`IUpdateSearcher`, sans droits), par
//! un script PowerShell constant, et le compare au pilote installé pour le même périphérique. Il
//! n'installe, ne télécharge et ne masque **rien** : l'installation se fait dans Windows Update.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::Serialize;

use crate::powershell::{self, ErreurScript};

/// Page de Windows Update où s'installent les pilotes proposés.
pub const PAGE_WINDOWS_UPDATE: &str = "ms-settings:windowsupdate-optionalupdates";

/// Script de recherche : `IUpdateSearcher` seulement, puis les pilotes installés (WMI) quand
/// Windows Update propose quelque chose.
pub const SCRIPT_RECHERCHE: &str = r#"try {
  $session = New-Object -ComObject Microsoft.Update.Session
  $session.ClientApplicationID = 'Clean'
  $resultat = $session.CreateUpdateSearcher().Search("IsInstalled=0 and Type='Driver' and IsHidden=0")
} catch {
  ConvertTo-Json -InputObject @{ erreur = ('0x{0:X8}' -f $_.Exception.HResult) } -Compress
  exit 0
}
$pilotes = @(foreach ($u in $resultat.Updates) {
  [pscustomobject]@{
    titre = [string]$u.Title
    classe = [string]$u.DriverClass
    fabricant = [string]$u.DriverManufacturer
    modele = [string]$u.DriverModel
    materiel = [string]$u.DriverHardwareID
    date = if ($u.DriverVerDate) { ([datetime]$u.DriverVerDate).ToString('yyyy-MM-dd') } else { '' }
    taille = [int64]$u.MaxDownloadSize
  }
})
$appareils = @()
if ($pilotes.Count -gt 0) {
  $signes = @{}
  foreach ($d in @(Get-CimInstance Win32_PnPSignedDriver)) {
    if ($d.DeviceID) { $signes[[string]$d.DeviceID] = $d }
  }
  $appareils = @(foreach ($e in @(Get-CimInstance Win32_PnPEntity)) {
    $d = $signes[[string]$e.PNPDeviceID]
    if (-not $d) { continue }
    [pscustomobject]@{
      nom = [string]$e.Name
      ids = @(@($e.HardwareID) + @($e.CompatibleID) | Where-Object { $_ } | ForEach-Object { [string]$_ })
      version = [string]$d.DriverVersion
      date = if ($d.DriverDate) { ([datetime]$d.DriverDate).ToString('yyyy-MM-dd') } else { '' }
    }
  })
}
ConvertTo-Json -InputObject @{ pilotes = $pilotes; appareils = $appareils } -Depth 4 -Compress"#;

/// Le pilote installé pour un périphérique.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Installe {
    pub peripherique: String,
    pub version: Option<String>,
    pub date: Option<String>,
}

/// Le pilote proposé, comparé à l'installé par la **date** (l'agent ne donne pas la version).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Comparaison {
    PlusRecent,
    MemeDate,
    /// Plus ancien que le pilote installé : inutile.
    PlusAncien,
    /// Pilote installé inconnu, ou date absente : pas de conclusion.
    Inconnue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pilote {
    pub titre: String,
    /// Classe en français (« Affichage », « Son »…).
    pub classe: String,
    pub fabricant: Option<String>,
    pub modele: Option<String>,
    /// Date du pilote proposé, `AAAA-MM-JJ`.
    pub date: Option<String>,
    /// Version « d'après le titre » : Windows Update ne la donne pas à part.
    pub version_titre: Option<String>,
    /// Taille du téléchargement, donnée par Windows Update.
    pub taille: Option<u64>,
    pub installe: Option<Installe>,
    /// Date du pilote installé, pour l'affichage.
    pub installe_le: Option<String>,
    pub comparaison: Comparaison,
    pub micrologiciel: bool,
    pub avertissement: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Recherche {
    pub pilotes: Vec<Pilote>,
    /// Le PC est géré par une organisation (`UseWUServer` ou `ExcludeWUDriversInQualityUpdate`).
    pub gere: bool,
    /// Phrase à montrer sous la liste (PC géré, rien de plus récent).
    pub note: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ErreurPilotes {
    #[error("{message} (code {code})")]
    Agent { code: String, message: String },
    #[error("Windows Update ne répond pas")]
    Delai,
    #[error("recherche annulée")]
    Annulee,
    #[error("{0}")]
    Echec(String),
}

pub const AVERTISSEMENT_MICROLOGICIEL: &str =
    "À installer depuis Windows Update, PC branché sur secteur ; il peut demander la clé de récupération BitLocker.";
pub const PLUS_ANCIEN: &str = "Plus ancien que le vôtre : inutile.";
pub const RIEN_DE_PLUS_RECENT: &str = "Windows Update n'a rien de plus récent pour votre matériel. Pour une carte graphique, l'application de son fabricant peut proposer un pilote plus récent.";
pub const PC_GERE: &str =
    "Votre organisation gère les mises à jour de ce PC : ce que Windows Update propose peut être limité.";

/// Classe de pilote de Windows, en français.
pub fn classe(nom: &str) -> String {
    let n = nom.trim().to_lowercase();
    let texte = match n.as_str() {
        "display" => "Affichage",
        "media" | "audioendpoint" | "audioprocessingobject" => "Son",
        "net" | "netservice" | "nettrans" => "Réseau",
        "bluetooth" => "Bluetooth",
        "firmware" => "Micrologiciel (programme interne du matériel)",
        "system" => "Système",
        "camera" | "image" => "Caméra",
        "printer" | "printqueue" => "Imprimante",
        "usb" | "usbdevice" => "USB",
        "hidclass" => "Périphérique d'entrée",
        "keyboard" => "Clavier",
        "mouse" => "Souris et pavé tactile",
        "monitor" => "Écran",
        "softwarecomponent" => "Composant logiciel",
        "extension" => "Extension de pilote",
        "biometric" => "Biométrie",
        "scsiadapter" | "hdc" | "diskdrive" => "Stockage",
        "sensor" => "Capteur",
        "battery" => "Batterie",
        "ports" => "Ports",
        "securitydevices" => "Sécurité (TPM)",
        "" => "Autre",
        _ => return nom.trim().to_string(),
    };
    texte.to_string()
}

/// La version écrite à la fin du titre (« Éditeur - Display - 31.0.101.5592 » → `31.0.101.5592`).
/// Écrite aussi entre parenthèses : « Éditeur Display Driver Update (31.0.101.5592) ».
pub fn version_du_titre(titre: &str) -> Option<String> {
    let titre = titre.trim();
    let dernier = match titre.strip_suffix(')').and_then(|t| t.rsplit_once('(')) {
        Some((_, entre)) => entre.trim(),
        None => titre.rsplit(" - ").next()?.trim(),
    };
    let morceaux: Vec<&str> = dernier.split('.').collect();
    (morceaux.len() >= 3 && morceaux.iter().all(|m| !m.is_empty() && m.chars().all(|c| c.is_ascii_digit())))
        .then(|| dernier.to_string())
}

pub fn comparer(propose: Option<&str>, installe: Option<&str>) -> Comparaison {
    match (propose, installe) {
        (Some(p), Some(i)) if p.len() == 10 && i.len() == 10 => match p.cmp(i) {
            std::cmp::Ordering::Greater => Comparaison::PlusRecent,
            std::cmp::Ordering::Equal => Comparaison::MemeDate,
            std::cmp::Ordering::Less => Comparaison::PlusAncien,
        },
        _ => Comparaison::Inconnue,
    }
}

/// Traduit un code de l'agent Windows Update.
pub fn message_agent(code: &str) -> &'static str {
    match code.to_uppercase().as_str() {
        "0X80070422" => "Le service Windows Update est désactivé sur ce PC",
        "0X8024002E" => "Windows Update est désactivé par une stratégie",
        "0X8024402C" | "0X80072EE7" | "0X80072EFD" | "0X80072EE2" | "0X8024401C" | "0X80244022" => {
            "Windows Update n'arrive pas à joindre les serveurs de Microsoft : vérifiez la connexion"
        }
        "0X80240438" | "0X8024401B" => "Un proxy empêche Windows Update de se connecter",
        "0X8024001E" => "Windows Update s'est arrêté pendant la recherche",
        "0X80240016" => "Windows Update est déjà occupé (une installation est en cours)",
        _ => "Windows Update n'a pas pu chercher",
    }
}

fn texte(v: &serde_json::Value, cle: &str) -> Option<String> {
    v.get(cle).and_then(serde_json::Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

/// Le résultat du script (JSON déjà analysé), comparé aux pilotes installés.
pub fn depuis_json(valeur: &serde_json::Value, gere: bool) -> Result<Recherche, ErreurPilotes> {
    if let Some(code) = texte(valeur, "erreur") {
        return Err(ErreurPilotes::Agent { message: message_agent(&code).to_string(), code });
    }
    let appareils = powershell::liste(valeur.get("appareils").cloned().unwrap_or_default());
    let trouver = |materiel: &str| -> Option<Installe> {
        let m = materiel.to_lowercase();
        if m.is_empty() {
            return None;
        }
        appareils
            .iter()
            .find(|a| {
                powershell::liste(a.get("ids").cloned().unwrap_or_default())
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .any(|id| id.to_lowercase() == m)
            })
            .map(|a| Installe {
                peripherique: texte(a, "nom").unwrap_or_default(),
                version: texte(a, "version"),
                date: texte(a, "date"),
            })
    };
    let pilotes = powershell::liste(valeur.get("pilotes").cloned().unwrap_or_default())
        .iter()
        .filter_map(|v| {
            let titre = texte(v, "titre")?;
            let classe_brute = texte(v, "classe").unwrap_or_default();
            let micrologiciel = classe_brute.eq_ignore_ascii_case("firmware");
            let date = texte(v, "date");
            let installe = texte(v, "materiel").and_then(|m| trouver(&m));
            let installe_le = installe.as_ref().and_then(|i| i.date.clone());
            let comparaison = comparer(date.as_deref(), installe_le.as_deref());
            let avertissement = if comparaison == Comparaison::PlusAncien {
                Some(PLUS_ANCIEN.to_string())
            } else if micrologiciel {
                Some(AVERTISSEMENT_MICROLOGICIEL.to_string())
            } else {
                None
            };
            Some(Pilote {
                version_titre: version_du_titre(&titre),
                titre,
                classe: classe(&classe_brute),
                fabricant: texte(v, "fabricant"),
                modele: texte(v, "modele"),
                date,
                taille: v.get("taille").and_then(serde_json::Value::as_u64).filter(|&t| t > 0),
                installe,
                installe_le,
                comparaison,
                micrologiciel,
                avertissement,
            })
        })
        .collect::<Vec<_>>();
    let note = if gere {
        Some(PC_GERE.to_string())
    } else if pilotes.iter().all(|p| p.comparaison == Comparaison::PlusAncien) {
        Some(RIEN_DE_PLUS_RECENT.to_string())
    } else {
        None
    };
    Ok(Recherche { pilotes, gere, note })
}

/// Vrai si une stratégie confie les mises à jour à une organisation.
pub fn pc_gere() -> bool {
    use crate::win::Ruche;
    use crate::win::registre::lire_cle;
    let wu = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
    let serveur = lire_cle(Ruche::Machine, &format!(r"{wu}\AU")).and_then(|c| c.nombre("UseWUServer")) == Some(1);
    let sans_pilotes =
        lire_cle(Ruche::Machine, wu).and_then(|c| c.nombre("ExcludeWUDriversInQualityUpdate")) == Some(1);
    serveur || sans_pilotes
}

/// Lance la recherche (souvent 30 s ; Windows Update se connecte aux serveurs de Microsoft). Au
/// clic seulement.
pub fn chercher(annule: &AtomicBool) -> Result<Recherche, ErreurPilotes> {
    let json = powershell::lire(SCRIPT_RECHERCHE, Duration::from_secs(300), annule).map_err(|e| match e {
        ErreurScript::Delai => ErreurPilotes::Delai,
        ErreurScript::Annulee => ErreurPilotes::Annulee,
        ErreurScript::Echec(m) => ErreurPilotes::Echec(m),
    })?;
    depuis_json(&json, pc_gere())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_en_lecture_seule() {
        for verbe in powershell::VERBES_INTERDITS {
            assert!(!SCRIPT_RECHERCHE.contains(verbe), "{verbe}");
        }
        for interdit in
            ["Download(", ".Install", "CreateUpdateInstaller", "CreateUpdateDownloader", "Hide", "IsHidden ="]
        {
            assert!(!SCRIPT_RECHERCHE.contains(interdit), "{interdit}");
        }
        assert!(SCRIPT_RECHERCHE.contains("CreateUpdateSearcher().Search("));
    }

    #[test]
    fn classes_et_versions() {
        assert_eq!(classe("Display"), "Affichage");
        assert_eq!(classe("FIRMWARE"), "Micrologiciel (programme interne du matériel)");
        assert_eq!(classe("Inconnue42"), "Inconnue42");
        assert_eq!(version_du_titre("Éditeur - Display - 31.0.101.5592").as_deref(), Some("31.0.101.5592"));
        assert_eq!(version_du_titre("Éditeur - Firmware - 1.2"), None, "deux nombres : pas une version sûre");
        assert_eq!(version_du_titre("Mise à jour du pilote"), None);
        assert_eq!(version_du_titre("Éditeur Firmware Driver Update (11.82.0.12)").as_deref(), Some("11.82.0.12"));
    }

    #[test]
    fn comparaison_par_la_date() {
        assert_eq!(comparer(Some("2026-05-01"), Some("2025-01-01")), Comparaison::PlusRecent);
        assert_eq!(comparer(Some("2026-05-01"), Some("2026-05-01")), Comparaison::MemeDate);
        assert_eq!(comparer(Some("2024-05-01"), Some("2026-05-01")), Comparaison::PlusAncien);
        assert_eq!(comparer(Some("2024-05-01"), None), Comparaison::Inconnue);
        assert_eq!(comparer(None, Some("2024-05-01")), Comparaison::Inconnue);
    }

    #[test]
    fn json_factice() {
        let json = serde_json::json!({
            "pilotes": [
                {"titre": "Éditeur - Display - 31.0.1.2", "classe": "Display", "fabricant": "Éditeur",
                 "materiel": "PCI\\VEN_1234&DEV_ABCD", "date": "2026-06-01", "taille": 734003200},
                {"titre": "Éditeur - Firmware - 1.0.0.5", "classe": "Firmware", "materiel": "UEFI\\RES_{X}",
                 "date": "2026-02-01", "taille": 0},
                {"titre": "Éditeur - Firmware - 1.0.0.4", "classe": "Firmware", "materiel": "UEFI\\RES_{Y}",
                 "date": "2026-01-01"},
                {"titre": "Vieux - Media - 6.0.1.1", "classe": "MEDIA", "materiel": "HDAUDIO\\FUNC_01",
                 "date": "2020-01-01"}
            ],
            "appareils": [
                {"nom": "Carte graphique", "ids": ["PCI\\VEN_1234&DEV_ABCD&SUBSYS_1", "pci\\ven_1234&dev_abcd"],
                 "version": "31.0.0.1", "date": "2025-01-01"},
                {"nom": "Son", "ids": "HDAUDIO\\FUNC_01", "version": "6.0.9.9", "date": "2024-01-01"},
                {"nom": "Micrologiciel", "ids": ["UEFI\\RES_{Y}"], "version": "1.0.0.6", "date": "2026-03-01"}
            ]
        });
        let r = depuis_json(&json, false).unwrap();
        assert_eq!(r.pilotes.len(), 4);
        let affichage = &r.pilotes[0];
        assert_eq!(affichage.classe, "Affichage");
        assert_eq!(affichage.installe.as_ref().unwrap().peripherique, "Carte graphique");
        assert_eq!(affichage.comparaison, Comparaison::PlusRecent);
        assert_eq!(affichage.taille, Some(734_003_200));
        let micro = &r.pilotes[1];
        assert!(micro.micrologiciel && micro.avertissement.as_deref() == Some(AVERTISSEMENT_MICROLOGICIEL));
        assert_eq!(micro.comparaison, Comparaison::Inconnue, "installé inconnu : pas de conclusion");
        assert_eq!(micro.taille, None);
        assert_eq!(
            r.pilotes[2].avertissement.as_deref(),
            Some(PLUS_ANCIEN),
            "micrologiciel plus ancien : inutile d'abord"
        );
        assert_eq!(r.pilotes[3].comparaison, Comparaison::PlusAncien);
        assert_eq!(r.note, None);

        let vide = depuis_json(&serde_json::json!({"pilotes": [], "appareils": []}), false).unwrap();
        assert_eq!(vide.note.as_deref(), Some(RIEN_DE_PLUS_RECENT));
        assert_eq!(depuis_json(&serde_json::json!({"pilotes": []}), true).unwrap().note.as_deref(), Some(PC_GERE));
        let erreur = depuis_json(&serde_json::json!({"erreur": "0x80070422"}), false).unwrap_err();
        assert_eq!(erreur.to_string(), "Le service Windows Update est désactivé sur ce PC (code 0x80070422)");
    }

    #[test]
    fn recherche_reelle_seulement_dans_les_essais_reseau() {
        // Interroge les serveurs de Microsoft : seulement dans le flux essais-reseau.yml.
        if std::env::var_os("CLEAN_ESSAI_RESEAU").is_none() {
            return;
        }
        let r = chercher(&AtomicBool::new(false)).unwrap();
        for p in &r.pilotes {
            assert!(!p.titre.is_empty() && !p.classe.is_empty());
        }
    }
}
