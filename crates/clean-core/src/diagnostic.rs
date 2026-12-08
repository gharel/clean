//! Durée du démarrage (spec 020, lot D, ADR 0009).
//!
//! Windows mesure lui-même chaque démarrage et chaque arrêt, et nomme ce qui les a ralentis
//! (journal `Microsoft-Windows-Diagnostics-Performance/Operational`). Ce journal ne se lit qu'en
//! administrateur. Au clic sur « Mesurer la durée du démarrage », le principal crée un tube réservé
//! à l'utilisateur et relance son propre exécutable par l'invite UAC avec deux arguments :
//! `--duree-demarrage --canal <nom>`. L'aide lance un script PowerShell **constant**, en lecture
//! seule, envoie le JSON par le tube, et s'arrête. Rien d'autre n'est lu, rien n'est écrit.
//!
//! Les ralentisseurs sont ceux que Windows signale lui-même (événements 101 à 109 et 203) : Clean
//! ne juge pas, il montre la mesure de Windows.

use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::eleve::{self, ErreurRapide};
use crate::{powershell, win};

pub const ARG_DUREE: &str = "--duree-demarrage";

const MSG_JSON: u8 = 4;
/// Une réponse de plus de 8 Mo n'est pas lue.
const TAILLE_MAX: usize = 8 << 20;
/// Le principal abandonne après ce délai sans nouvelles de l'aide.
const SANS_NOUVELLES_MS: u32 = 90_000;

/// Lecture seule : les événements de 90 jours (400 au plus), champ par champ. Un journal vide
/// rend une liste vide ; un refus d'accès rend `erreur`.
pub const SCRIPT: &str = r#"$r = @{}
$ev = $null
try {
  $ev = @(Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Diagnostics-Performance/Operational'; Id = 100, 101, 102, 103, 109, 200, 203; StartTime = (Get-Date).AddDays(-90) } -MaxEvents 400 -ErrorAction Stop)
} catch {
  if (([string]$_.FullyQualifiedErrorId).StartsWith('NoMatchingEventsFound')) { $ev = @() } else { $r.erreur = [string]$_.Exception.Message }
}
if ($null -ne $ev) {
  $r.evenements = @(foreach ($e in $ev) {
    $d = @{}
    foreach ($x in ([xml]$e.ToXml()).Event.EventData.Data) { if ($x.Name) { $d[[string]$x.Name] = [string]$x.'#text' } }
    @{
      id = [int]$e.Id
      date = [DateTimeOffset]::new($e.TimeCreated).ToUnixTimeSeconds()
      duree = $d['BootTime']
      apres_session = $d['BootPostBootTime']
      arret = $d['ShutdownTime']
      retard = $d['DegradationTime']
      nom = $d['FriendlyName']
      fichier = $d['Name']
    }
  })
}
ConvertTo-Json -InputObject $r -Depth 4 -Compress"#;

/// Un démarrage mesuré par Windows (événement 100).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Demarrage {
    /// Secondes depuis 1970.
    pub date: u64,
    /// Du BIOS rendu à Windows jusqu'au bureau utilisable, en millisecondes.
    pub duree_ms: u64,
    /// Dont après l'ouverture de session (programmes au démarrage), en millisecondes.
    pub apres_session_ms: u64,
}

/// Un arrêt mesuré par Windows (événement 200).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Arret {
    pub date: u64,
    pub duree_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Genre {
    Programme,
    Pilote,
    Service,
    Peripherique,
    ArretService,
}

/// Ce que Windows a nommé comme ralentissant un démarrage ou un arrêt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ralentisseur {
    pub nom: String,
    pub genre: Genre,
    /// Le retard que Windows lui attribue, en millisecondes.
    pub retard_ms: u64,
    /// Combien de fois il a été nommé sur la période.
    pub fois: u64,
    /// La dernière fois, en secondes depuis 1970.
    pub derniere: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DureeDemarrage {
    /// Du plus récent au plus ancien.
    pub demarrages: Vec<Demarrage>,
    pub arrets: Vec<Arret>,
    /// Du plus long retard total au plus court ; dix au plus.
    pub ralentisseurs: Vec<Ralentisseur>,
}

fn nombre(v: &Value, cle: &str) -> Option<u64> {
    let x = v.get(cle)?;
    x.as_u64().or_else(|| x.as_str().and_then(|s| s.trim().parse().ok()))
}

fn texte(v: &Value, cle: &str) -> Option<String> {
    v.get(cle).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

/// Le JSON de l'aide, ou son erreur.
pub fn depuis_json(v: &Value) -> Result<DureeDemarrage, String> {
    if let Some(e) = texte(v, "erreur") {
        return Err(e);
    }
    let evenements = v.get("evenements").ok_or("réponse de l’aide incomplète")?;
    let evenements = powershell::liste(evenements.clone());
    let mut d = DureeDemarrage::default();
    for e in &evenements {
        let (Some(id), Some(date)) = (nombre(e, "id"), nombre(e, "date")) else { continue };
        match id {
            100 => {
                if let Some(duree_ms) = nombre(e, "duree").filter(|&x| x > 0) {
                    let apres_session_ms = nombre(e, "apres_session").unwrap_or(0).min(duree_ms);
                    d.demarrages.push(Demarrage { date, duree_ms, apres_session_ms });
                }
            }
            200 => {
                if let Some(duree_ms) = nombre(e, "arret").filter(|&x| x > 0) {
                    d.arrets.push(Arret { date, duree_ms });
                }
            }
            101 | 102 | 103 | 109 | 203 => {
                let genre = match id {
                    101 => Genre::Programme,
                    102 => Genre::Pilote,
                    103 => Genre::Service,
                    109 => Genre::Peripherique,
                    _ => Genre::ArretService,
                };
                let Some(nom) = texte(e, "nom").or_else(|| texte(e, "fichier")) else { continue };
                let retard_ms = nombre(e, "retard").unwrap_or(0);
                match d.ralentisseurs.iter_mut().find(|r| r.genre == genre && r.nom.eq_ignore_ascii_case(&nom)) {
                    Some(r) => {
                        r.retard_ms += retard_ms;
                        r.fois += 1;
                        r.derniere = r.derniere.max(date);
                    }
                    None => d.ralentisseurs.push(Ralentisseur { nom, genre, retard_ms, fois: 1, derniere: date }),
                }
            }
            _ => {}
        }
    }
    d.demarrages.sort_by_key(|a| std::cmp::Reverse(a.date));
    d.arrets.sort_by_key(|a| std::cmp::Reverse(a.date));
    d.ralentisseurs.sort_by(|a, b| b.retard_ms.cmp(&a.retard_ms).then_with(|| a.nom.cmp(&b.nom)));
    d.ralentisseurs.truncate(10);
    Ok(d)
}

/// Lit le journal dans ce processus (il doit avoir les droits) : la partie de l'aide.
pub fn lire_journal() -> Result<DureeDemarrage, String> {
    let annule = std::sync::atomic::AtomicBool::new(false);
    let json = powershell::lire(SCRIPT, Duration::from_secs(60), &annule).map_err(|e| e.to_string())?;
    depuis_json(&json)
}

/// Analyse les arguments de l'aide (sans le nom de l'exécutable) : exactement
/// `--duree-demarrage --canal clean-mft-<32 hex>`.
pub fn analyser_arguments(arguments: &[String]) -> Result<String, String> {
    analyser_arguments_de(ARG_DUREE, arguments)
}

/// Exactement `<ordre> --canal clean-mft-<32 hex>` (aides en lecture seule : ADR 0009 et 0015).
pub(crate) fn analyser_arguments_de(attendu: &str, arguments: &[String]) -> Result<String, String> {
    let message = || format!("arguments attendus : {attendu} --canal <nom>");
    let [ordre, canal_arg, canal] = arguments else {
        return Err(message());
    };
    if ordre != attendu || canal_arg != eleve::ARG_CANAL || !eleve::canal_valide(canal) {
        return Err(message());
    }
    Ok(canal.clone())
}

/// Point d'entrée de l'aide (`clean-app.exe --duree-demarrage --canal …`) : rend le code de sortie.
pub fn servir(arguments: &[String]) -> i32 {
    servir_script(ARG_DUREE, SCRIPT, arguments)
}

/// Une aide élevée **en lecture seule** : vérifie ses arguments, lance le script constant, envoie
/// son JSON par le tube, s'arrête. Rend le code de sortie.
pub(crate) fn servir_script(ordre: &str, script: &str, arguments: &[String]) -> i32 {
    let Some(canal) = arguments.get(2).filter(|c| eleve::canal_valide(c)) else { return 2 };
    let Ok(mut tube) = eleve::ouvrir_tube_client(canal) else { return 3 };
    if let Err(e) = analyser_arguments_de(ordre, arguments) {
        let _ = eleve::ecrire_erreur(&mut tube, &e);
        return 2;
    }
    let annule = std::sync::atomic::AtomicBool::new(false);
    let resultat = powershell::lire(script, Duration::from_secs(60), &annule).map_err(|e| e.to_string());
    if envoyer_json(&mut tube, resultat).is_ok() { 0 } else { 5 }
}

/// Envoie la réponse d'une aide par le tube : le JSON, ou l'erreur en clair.
pub(crate) fn envoyer_json(tube: &mut impl Write, resultat: Result<Value, String>) -> io::Result<()> {
    match resultat {
        Ok(json) => {
            let octets = json.to_string().into_bytes();
            if octets.len() > TAILLE_MAX {
                eleve::ecrire_erreur(tube, "réponse trop longue")
            } else {
                tube.write_all(&[MSG_JSON])
                    .and_then(|()| tube.write_all(&(octets.len() as u32).to_le_bytes()))
                    .and_then(|()| tube.write_all(&octets))
                    .and_then(|()| tube.flush())
            }
        }
        Err(e) => eleve::ecrire_erreur(tube, &e),
    }
}

struct LecteurTube(win::eleve::Tube);

impl Read for LecteurTube {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.0.lire(b, SANS_NOUVELLES_MS)
    }
}

/// Côté principal : lance l'aide (par l'invite UAC si `eleve`), attend sa réponse et la lit.
pub fn mesurer(exe: &Path, eleve: bool) -> Result<DureeDemarrage, ErreurRapide> {
    let json = lancer_aide(exe, ARG_DUREE, eleve)?;
    depuis_json(&json).map_err(ErreurRapide::Aide)
}

/// Lance une aide en lecture seule (`exe <ordre> --canal …`) et rend son JSON.
pub(crate) fn lancer_aide(exe: &Path, ordre: &str, eleve: bool) -> Result<Value, ErreurRapide> {
    let canal = eleve::nom_de_canal()?;
    let tube = win::eleve::Tube::creer(&canal)?;
    let processus = match win::eleve::lancer(exe, &format!("{ordre} {} {canal}", eleve::ARG_CANAL), eleve) {
        Ok(p) => p,
        Err(e) if e.raw_os_error() == Some(win::eleve::ERREUR_ANNULEE) => return Err(ErreurRapide::Refusee),
        Err(e) => return Err(e.into()),
    };
    tube.attendre_client(processus.pid, Some(&processus), 60_000)?;
    let mut lecteur = LecteurTube(tube);
    let mut genre = [0u8; 1];
    match lecteur.read_exact(&mut genre) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
            return Err(ErreurRapide::Aide("l’aide s’est arrêtée sans répondre".into()));
        }
        Err(e) => return Err(e.into()),
    }
    if genre[0] != MSG_JSON {
        return match eleve::lire_message_apres(genre[0], &mut lecteur)? {
            eleve::Message::Erreur(texte) => Err(ErreurRapide::Aide(texte)),
            _ => Err(ErreurRapide::Aide("réponse inattendue de l’aide".into())),
        };
    }
    let mut longueur = [0u8; 4];
    lecteur.read_exact(&mut longueur)?;
    let longueur = u32::from_le_bytes(longueur) as usize;
    if longueur > TAILLE_MAX {
        return Err(ErreurRapide::Aide("réponse trop longue".into()));
    }
    let mut octets = vec![0u8; longueur];
    lecteur.read_exact(&mut octets)?;
    processus.attendre_fin(5_000);
    serde_json::from_slice(&octets).map_err(|e| ErreurRapide::Aide(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn arguments_stricts() {
        let canal = format!("clean-mft-{}", "a".repeat(32));
        let a = |v: &[&str]| analyser_arguments(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&[ARG_DUREE, "--canal", &canal]), Ok(canal.clone()));
        for refuse in [
            vec![ARG_DUREE, "--canal"],
            vec![ARG_DUREE, "--canal", "clean-mft-zz"],
            vec!["--mft", "--canal", &canal],
            vec![ARG_DUREE, "--canal", &canal, "C:"],
            vec![ARG_DUREE, "--autre", &canal],
        ] {
            assert!(a(&refuse).is_err(), "{refuse:?}");
        }
    }

    #[test]
    fn script_en_lecture_seule() {
        for verbe in powershell::VERBES_INTERDITS {
            assert!(!SCRIPT.contains(verbe), "{verbe}");
        }
        assert!(SCRIPT.contains("Diagnostics-Performance/Operational"));
        assert!(!SCRIPT.contains("wevtutil") && !SCRIPT.contains("Clear-"), "jamais vider un journal");
    }

    #[test]
    fn evenements_lus() {
        let j = json!({"evenements": [
            {"id": 100, "date": 2000, "duree": "48000", "apres_session": "21000"},
            {"id": 100, "date": 3000, "duree": "31000", "apres_session": "9000"},
            {"id": 100, "date": 1000, "duree": "0"},
            {"id": 200, "date": 2500, "arret": "12000"},
            {"id": 101, "date": 3000, "retard": "4000", "nom": "Programme Exemple", "fichier": "exemple.exe"},
            {"id": 101, "date": 2000, "retard": "3000", "nom": "programme exemple"},
            {"id": 102, "date": 2000, "retard": "9000", "fichier": "pilote.sys"},
            {"id": 103, "date": 2000, "retard": "500", "nom": ""},
            {"id": 999, "date": 1}
        ]});
        let d = depuis_json(&j).unwrap();
        assert_eq!(
            d.demarrages,
            [
                Demarrage { date: 3000, duree_ms: 31_000, apres_session_ms: 9_000 },
                Demarrage { date: 2000, duree_ms: 48_000, apres_session_ms: 21_000 }
            ]
        );
        assert_eq!(d.arrets, [Arret { date: 2500, duree_ms: 12_000 }]);
        // Réunis par nom (casse ignorée), triés par retard total ; sans nom, ignoré.
        assert_eq!(d.ralentisseurs.len(), 2);
        assert_eq!((d.ralentisseurs[0].nom.as_str(), d.ralentisseurs[0].genre), ("pilote.sys", Genre::Pilote));
        assert_eq!(
            (d.ralentisseurs[1].retard_ms, d.ralentisseurs[1].fois, d.ralentisseurs[1].derniere),
            (7000, 2, 3000)
        );
        // Un seul événement : PowerShell rend un objet, pas une liste.
        let d = depuis_json(&json!({"evenements": {"id": 100, "date": 5, "duree": 1000}})).unwrap();
        assert_eq!(d.demarrages.len(), 1);
        // Journal vide, refus d'accès.
        assert_eq!(depuis_json(&json!({"evenements": []})).unwrap(), DureeDemarrage::default());
        assert_eq!(depuis_json(&json!({"erreur": "accès refusé"})), Err("accès refusé".to_string()));
        assert!(depuis_json(&json!({})).is_err());
    }

    /// Sans droits (ce PC, comptes standard), le journal est refusé : une erreur, jamais un plantage.
    /// Avec les droits (intégration continue), une liste, peut-être vide.
    #[test]
    fn lecture_reelle() {
        match lire_journal() {
            Ok(d) => assert!(d.ralentisseurs.len() <= 10),
            Err(e) => assert!(!e.is_empty()),
        }
    }
}
