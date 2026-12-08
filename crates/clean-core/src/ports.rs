//! Ports en écoute (spec 034, ADR 0015) : TCP et UDP, avec le programme qui écoute et les services
//! qu'il héberge, lus sans droits par un script PowerShell constant. Chaque écoute reçoit un avis
//! (spec 037) d'après `catalogue/securite/ports.toml` : normal, attendu ou à vérifier, avec ce
//! qu'il faut faire. Clean ne ferme aucun port et n'arrête aucun programme.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::powershell;

/// Lecture seule : les écoutes, et pour chaque processus son nom et son chemin quand Windows les
/// donne sans droits.
pub const SCRIPT: &str = r#"$noms = @{}
foreach ($p in Get-Process) { $noms[[int]$p.Id] = @{ nom = [string]$p.ProcessName; chemin = [string]$p.Path } }
$r = @()
try { foreach ($c in Get-NetTCPConnection -State Listen) { $r += @{ protocole = 'TCP'; adresse = [string]$c.LocalAddress; port = [int]$c.LocalPort; pid = [int]$c.OwningProcess } } } catch {}
try { foreach ($c in Get-NetUDPEndpoint) { $r += @{ protocole = 'UDP'; adresse = [string]$c.LocalAddress; port = [int]$c.LocalPort; pid = [int]$c.OwningProcess } } } catch {}
$svc = @{}
try { foreach ($s in Get-CimInstance Win32_Service) { $p = [int]$s.ProcessId; if ($p -gt 0) { if (-not $svc.ContainsKey($p)) { $svc[$p] = @() }; $svc[$p] += [string]$s.DisplayName } } } catch {}
foreach ($x in $r) { $n = $noms[$x.pid]; if ($n) { $x.nom = $n.nom; $x.chemin = $n.chemin }; if ($svc.ContainsKey($x.pid)) { $x.services = @($svc[$x.pid]) } }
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
    /// Les services de Windows hébergés par ce processus (noms affichés), lus sans droits.
    pub services: Vec<String>,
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
        let mut services: Vec<String> = e
            .get("services")
            .map(|s| powershell::liste(s.clone()))
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        services.sort();
        services.dedup();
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
                services,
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

/// L'éditeur d'un exécutable, d'après sa signature ou ses informations de version.
pub fn editeur(chemin: &Path) -> Option<String> {
    crate::win::fichier::editeur(chemin)
}

pub fn lire() -> Result<Vec<Ecoute>, String> {
    let annule = AtomicBool::new(false);
    powershell::lire(SCRIPT, Duration::from_secs(60), &annule).map(depuis_json).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------------------------
// Avis (spec 037)
// ---------------------------------------------------------------------------------------------

const CATALOGUE: &str = include_str!("../../../catalogue/securite/ports.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GenrePort {
    Windows,
    Sensible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GenreProgramme {
    Connu,
    Developpement,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReglePort {
    #[serde(default)]
    pub ports: Vec<u16>,
    pub de: Option<u16>,
    pub a: Option<u16>,
    pub protocole: Option<String>,
    pub nom: String,
    pub explication: String,
    pub genre: GenrePort,
    pub conseil: Option<String>,
}

impl ReglePort {
    fn couvre(&self, port: u16, protocole: &str) -> bool {
        self.protocole.as_deref().is_none_or(|p| p.eq_ignore_ascii_case(protocole))
            && (self.ports.contains(&port)
                || matches!((self.de, self.a), (Some(d), Some(a)) if (d..=a).contains(&port)))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegleProgramme {
    pub exe: Vec<String>,
    pub nom: String,
    pub explication: String,
    pub genre: GenreProgramme,
}

/// Les ports et programmes connus.
#[derive(Debug, Clone, Deserialize)]
pub struct Catalogue {
    pub port: Vec<ReglePort>,
    pub programme: Vec<RegleProgramme>,
}

impl Catalogue {
    /// Le catalogue livré avec Clean, vérifié.
    pub fn charger() -> Result<Catalogue, String> {
        let c: Catalogue = toml::from_str(CATALOGUE).map_err(|e| e.to_string())?;
        for r in &c.port {
            let plage = matches!((r.de, r.a), (Some(d), Some(a)) if d <= a);
            if r.ports.is_empty() == !plage || r.explication.trim().is_empty() {
                return Err(format!("port « {} » : des ports ou une plage, et une explication", r.nom));
            }
            if (r.genre == GenrePort::Sensible) != r.conseil.is_some() {
                return Err(format!("port « {} » : un conseil pour un port sensible, et pour lui seul", r.nom));
            }
        }
        for r in &c.programme {
            if r.exe.is_empty() || r.exe.iter().any(|e| e != &e.to_lowercase() || !e.ends_with(".exe")) {
                return Err(format!("programme « {} » : exécutables en minuscules, finissant par .exe", r.nom));
            }
        }
        Ok(c)
    }

    pub fn port(&self, port: u16, protocole: &str) -> Option<&ReglePort> {
        self.port.iter().find(|r| r.couvre(port, protocole))
    }

    /// Le programme connu d'après le nom de l'exécutable (chemin, ou nom du processus).
    pub fn programme(&self, e: &Ecoute) -> Option<&RegleProgramme> {
        let exe = e
            .chemin
            .as_deref()
            .and_then(|c| Path::new(c).file_name())
            .map(|n| n.to_string_lossy().to_lowercase())
            .or_else(|| e.programme.as_ref().map(|p| format!("{}.exe", p.to_lowercase())))?;
        self.programme.iter().find(|r| r.exe.contains(&exe))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    AVerifier,
    Attendu,
    Normal,
}

/// L'avis sur une écoute : ce que c'est, et ce qu'il faut faire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Avis {
    pub verdict: Verdict,
    pub titre: String,
    pub explication: String,
    pub conseils: Vec<String>,
}

pub const CONSEIL_ARRETER: &str = "Pour l'arrêter tout de suite : Gestionnaire des tâches, onglet Détails, clic droit sur le programme, Fin de tâche. Clean ne ferme jamais un programme de force.";
pub const CONSEIL_INCONNU: &str = "Vérifiez que vous reconnaissez ce programme et son éditeur ; si vous ne vous en servez pas, désinstallez-le depuis Programmes.";
pub const CONSEIL_LOCAL: &str =
    "Relancez-le pour n'écouter que 127.0.0.1 (souvent l'option --host 127.0.0.1) : seul ce PC pourra s'y connecter.";

/// L'avis sur une écoute, d'après le catalogue (spec 037). Jamais « dangereux » : « À vérifier ».
pub fn avis(e: &Ecoute, c: &Catalogue) -> Avis {
    let port = c.port(e.port, &e.protocole);
    let programme = c.programme(e);
    let fait = |verdict, titre: &str, explication: &str, conseils: Vec<String>| Avis {
        verdict,
        titre: titre.to_string(),
        explication: explication.to_string(),
        conseils,
    };
    let sensible = port.filter(|p| p.genre == GenrePort::Sensible);
    if let Some(p) = sensible
        && e.reseau
    {
        let mut conseils: Vec<String> = p.conseil.iter().cloned().collect();
        if !e.systeme {
            conseils.push(CONSEIL_ARRETER.into());
        }
        return fait(Verdict::AVerifier, &p.nom, &format!("{} Il est ouvert au réseau.", p.explication), conseils);
    }
    if e.systeme {
        return match (port, e.services.is_empty()) {
            (Some(p), _) => fait(Verdict::Normal, &p.nom, &p.explication, Vec::new()),
            (None, false) => fait(
                Verdict::Normal,
                &e.services.join(", "),
                "Un service de Windows écoute ce port pour son travail.",
                Vec::new(),
            ),
            (None, true) => {
                fait(Verdict::Normal, "Composant de Windows", "Un composant de Windows écoute ce port.", Vec::new())
            }
        };
    }
    match programme {
        Some(g) if g.genre == GenreProgramme::Developpement && e.reseau => fait(
            Verdict::AVerifier,
            "Serveur de développement ouvert au réseau",
            &format!("{} Les autres appareils du réseau peuvent s'y connecter.", g.explication),
            vec![
                CONSEIL_LOCAL.into(),
                "Arrêtez-le quand vous ne vous en servez plus (Ctrl+C dans son terminal).".into(),
            ],
        ),
        Some(g) if g.genre == GenreProgramme::Developpement => fait(
            Verdict::Attendu,
            "Serveur de développement",
            &format!("{} Seul ce PC peut s'y connecter.", g.explication),
            Vec::new(),
        ),
        Some(g) => fait(Verdict::Attendu, &g.nom, &g.explication, Vec::new()),
        None if !e.reseau => fait(
            Verdict::Attendu,
            port.map_or("Écoute locale", |p| p.nom.as_str()),
            "Limité à ce PC : seuls les programmes de ce PC peuvent s'y connecter.",
            Vec::new(),
        ),
        None => fait(
            Verdict::AVerifier,
            "Programme ouvert au réseau",
            "Clean ne connaît pas ce programme : les autres appareils du réseau peuvent s'y connecter.",
            vec![CONSEIL_INCONNU.into(), CONSEIL_ARRETER.into()],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ecoute(port: u16, reseau: bool, systeme: bool, chemin: Option<&str>) -> Ecoute {
        Ecoute {
            protocole: "TCP".into(),
            port,
            adresses: vec![if reseau { "0.0.0.0" } else { "127.0.0.1" }.into()],
            reseau,
            pid: 10,
            programme: chemin.and_then(|c| Path::new(c).file_stem()).map(|s| s.to_string_lossy().into_owned()),
            chemin: chemin.map(str::to_string),
            systeme,
            services: Vec::new(),
        }
    }

    #[test]
    fn catalogue_valide() {
        let c = Catalogue::charger().unwrap();
        assert!(c.port(49666, "TCP").is_some_and(|p| p.genre == GenrePort::Windows));
        assert!(c.port(5353, "TCP").is_none(), "5353 en UDP seulement");
        assert!(c.port(3389, "UDP").is_some_and(|p| p.genre == GenrePort::Sensible));
    }

    #[test]
    fn avis_par_cas() {
        let c = Catalogue::charger().unwrap();
        // Windows : normal, avec le nom du port ou des services.
        let a = avis(&ecoute(135, true, true, None), &c);
        assert_eq!((a.verdict, a.titre.as_str()), (Verdict::Normal, "Appel de procédure distante (RPC)"));
        let mut svc = ecoute(9999, true, true, None);
        svc.services = vec!["Spouleur d'impression".into()];
        assert_eq!(avis(&svc, &c).titre, "Spouleur d'impression");
        // Bureau à distance ouvert au réseau, même par le système : à vérifier, avec le geste.
        let a = avis(&ecoute(3389, true, true, None), &c);
        assert_eq!(a.verdict, Verdict::AVerifier);
        assert!(a.conseils[0].contains("Bureau à distance"));
        // Base de données limitée à ce PC : rien à signaler.
        assert_eq!(avis(&ecoute(5432, false, false, Some(r"C:\PG\postgres.exe")), &c).verdict, Verdict::Attendu);
        assert_eq!(avis(&ecoute(5432, true, false, Some(r"C:\PG\postgres.exe")), &c).verdict, Verdict::AVerifier);
        // Serveur de développement : local attendu, ouvert à vérifier avec 127.0.0.1.
        let node = r"C:\Program Files\nodejs\node.exe";
        assert_eq!(avis(&ecoute(5173, false, false, Some(node)), &c).verdict, Verdict::Attendu);
        let a = avis(&ecoute(5173, true, false, Some(node)), &c);
        assert_eq!(a.verdict, Verdict::AVerifier);
        assert!(a.conseils[0].contains("127.0.0.1"));
        // Programme connu : attendu.
        let a = avis(&ecoute(27036, true, false, Some(r"C:\Steam\steam.exe")), &c);
        assert_eq!((a.verdict, a.titre.as_str()), (Verdict::Attendu, "Steam"));
        // Inconnu ouvert au réseau : à vérifier, jamais fermé par Clean.
        let a = avis(&ecoute(8080, true, false, Some(r"C:\Outils\serveur.exe")), &c);
        assert_eq!(a.verdict, Verdict::AVerifier);
        assert!(a.conseils.iter().any(|c| c.contains("Fin de tâche") && c.contains("jamais")));
        // Inconnu local : attendu.
        assert_eq!(avis(&ecoute(8080, false, false, Some(r"C:\Outils\serveur.exe")), &c).verdict, Verdict::Attendu);
    }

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
            {"protocole": "UDP", "adresse": "0.0.0.0", "port": 5353, "pid": 1200, "services": ["Client DNS", "Client DNS", " "]},
            {"protocole": "TCP", "adresse": "0.0.0.0", "port": 445, "pid": 4}
        ]);
        let l = depuis_json(v);
        assert_eq!(l.len(), 5);
        assert_eq!((l[0].port, l[0].reseau, l[0].systeme, l[0].adresses.len()), (8080, true, false, 2));
        assert!(l.iter().find(|e| e.port == 5173).is_some_and(|e| !e.reseau && !e.systeme));
        assert!(l.iter().find(|e| e.port == 5353).is_some_and(|e| e.systeme && e.programme.is_none()));
        assert_eq!(l.iter().find(|e| e.port == 5353).unwrap().services, ["Client DNS"]);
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
