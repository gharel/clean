//! Ports en écoute (spec 034, ADR 0015) : TCP et UDP, avec le programme qui écoute, lus sans droits
//! par un script PowerShell constant. Clean ne ferme aucun port et n'arrête aucun programme.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::powershell;

/// Lecture seule : les écoutes, et pour chaque processus son nom et son chemin quand Windows les
/// donne sans droits.
pub const SCRIPT: &str = r#"$noms = @{}
foreach ($p in Get-Process) { $noms[[int]$p.Id] = @{ nom = [string]$p.ProcessName; chemin = [string]$p.Path } }
$r = @()
try { foreach ($c in Get-NetTCPConnection -State Listen) { $r += @{ protocole = 'TCP'; adresse = [string]$c.LocalAddress; port = [int]$c.LocalPort; pid = [int]$c.OwningProcess } } } catch {}
try { foreach ($c in Get-NetUDPEndpoint) { $r += @{ protocole = 'UDP'; adresse = [string]$c.LocalAddress; port = [int]$c.LocalPort; pid = [int]$c.OwningProcess } } } catch {}
foreach ($x in $r) { $n = $noms[$x.pid]; if ($n) { $x.nom = $n.nom; $x.chemin = $n.chemin } }
ConvertTo-Json -InputObject @($r) -Depth 3 -Compress"#;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Ecoute {
    pub protocole: String,
    pub port: u16,
    /// Les adresses d'écoute (`0.0.0.0`, `::`, `127.0.0.1`…).
    pub adresses: Vec<String>,
    /// Ouverte au réseau (adresse autre que la boucle locale).
    pub reseau: bool,
    pub pid: u32,
    /// Nom du processus, sans `.exe`.
    pub programme: Option<String>,
    pub chemin: Option<String>,
    /// Programme du système : chemin inconnu sans droits, ou dans le dossier de Windows.
    pub systeme: bool,
}

/// Vrai pour une adresse de boucle locale (seul ce PC peut s'y connecter).
pub fn locale(adresse: &str) -> bool {
    adresse.starts_with("127.") || adresse == "::1" || adresse.eq_ignore_ascii_case("localhost")
}

fn dans_windows(chemin: &str) -> bool {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    crate::chemins::est_dans(Path::new(chemin), Path::new(&windows))
}

/// Les écoutes, réunies par protocole, port et processus ; les programmes ouverts au réseau hors
/// du système d'abord.
pub fn depuis_json(v: Value) -> Vec<Ecoute> {
    let mut sortie: Vec<Ecoute> = Vec::new();
    for e in powershell::liste(v) {
        let (Some(protocole), Some(port), Some(pid)) = (
            e.get("protocole").and_then(Value::as_str),
            e.get("port").and_then(Value::as_u64).and_then(|p| u16::try_from(p).ok()),
            e.get("pid").and_then(Value::as_u64).and_then(|p| u32::try_from(p).ok()),
        ) else {
            continue;
        };
        let adresse = e.get("adresse").and_then(Value::as_str).unwrap_or("").to_string();
        let texte =
            |cle: &str| e.get(cle).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
        let chemin = texte("chemin");
        let systeme = pid <= 4 || chemin.as_deref().is_none_or(dans_windows);
        match sortie.iter_mut().find(|x| x.protocole == protocole && x.port == port && x.pid == pid) {
            Some(x) => {
                x.reseau |= !locale(&adresse);
                if !x.adresses.contains(&adresse) {
                    x.adresses.push(adresse);
                }
            }
            None => sortie.push(Ecoute {
                protocole: protocole.to_string(),
                port,
                reseau: !locale(&adresse),
                adresses: vec![adresse],
                pid,
                programme: texte("nom"),
                chemin,
                systeme,
            }),
        }
    }
    sortie.sort_by(|a, b| {
        let rang = |e: &Ecoute| (!(e.reseau && !e.systeme), !e.reseau, e.systeme);
        rang(a)
            .cmp(&rang(b))
            .then_with(|| a.programme.cmp(&b.programme))
            .then(a.protocole.cmp(&b.protocole))
            .then(a.port.cmp(&b.port))
    });
    sortie
}

pub fn lire() -> Result<Vec<Ecoute>, String> {
    let annule = AtomicBool::new(false);
    powershell::lire(SCRIPT, Duration::from_secs(60), &annule).map(depuis_json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn script_en_lecture_seule() {
        for verbe in powershell::VERBES_INTERDITS {
            assert!(!SCRIPT.contains(verbe), "{verbe}");
        }
        for interdit in ["netsh", "NetFirewall", "Stop-Process", "taskkill"] {
            assert!(!SCRIPT.contains(interdit), "{interdit}");
        }
    }

    #[test]
    fn ecoutes_reunies_et_triees() {
        let v = json!([
            {"protocole": "TCP", "adresse": "0.0.0.0", "port": 135, "pid": 900, "nom": "svchost", "chemin": r"C:\Windows\System32\svchost.exe"},
            {"protocole": "TCP", "adresse": "127.0.0.1", "port": 5173, "pid": 42, "nom": "node", "chemin": r"C:\Outils\node.exe"},
            {"protocole": "TCP", "adresse": "0.0.0.0", "port": 8080, "pid": 7, "nom": "serveur", "chemin": r"C:\Outils\serveur.exe"},
            {"protocole": "TCP", "adresse": "::", "port": 8080, "pid": 7, "nom": "serveur", "chemin": r"C:\Outils\serveur.exe"},
            {"protocole": "UDP", "adresse": "0.0.0.0", "port": 5353, "pid": 1200},
            {"protocole": "TCP", "adresse": "0.0.0.0", "port": 445, "pid": 4}
        ]);
        let l = depuis_json(v);
        assert_eq!(l.len(), 5);
        assert_eq!((l[0].port, l[0].reseau, l[0].systeme, l[0].adresses.len()), (8080, true, false, 2));
        assert!(l.iter().find(|e| e.port == 5173).is_some_and(|e| !e.reseau && !e.systeme));
        assert!(l.iter().find(|e| e.port == 5353).is_some_and(|e| e.systeme && e.programme.is_none()));
        assert!(l.iter().find(|e| e.port == 445).is_some_and(|e| e.systeme));
        // Un seul objet : PowerShell rend un objet, pas une liste.
        assert_eq!(depuis_json(json!({"protocole": "TCP", "adresse": "::1", "port": 1, "pid": 9})).len(), 1);
    }

    #[test]
    fn lecture_reelle() {
        // Sans droits, la liste se lit (peut-être vide sur un poste très fermé).
        let l = lire().unwrap();
        assert!(l.iter().all(|e| !e.adresses.is_empty()));
    }
}
