//! Inscriptions dans Sécurité Windows (spec 029) : antivirus, pare-feu et anti-espions déclarés au
//! Centre de sécurité (`root\SecurityCenter2`), en lecture seule.
//!
//! Un produit désinstallé peut y rester inscrit : Sécurité Windows le montre encore alors que ses
//! fichiers ont disparu. Clean le repère et explique comment retirer l'inscription ; il ne la
//! retire jamais lui-même (écriture dans WMI, droits administrateur).

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::Serialize;

/// Script de lecture : chaque inscription, avec son état et l'exécutable qui rend compte.
pub const SCRIPT: &str = "$r = @(); foreach ($c in 'AntiVirusProduct','FirewallProduct','AntiSpywareProduct') { \
try { Get-CimInstance -Namespace root/SecurityCenter2 -ClassName $c | ForEach-Object { \
$r += [pscustomobject]@{ genre = $c; nom = [string]$_.displayName; etat = [int64]$_.productState; \
chemin = [string]$_.pathToSignedReportingExe } } } catch {} }; ConvertTo-Json -InputObject @($r) -Compress";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Inscription {
    /// Classe WMI : `AntiVirusProduct`, `FirewallProduct` ou `AntiSpywareProduct`.
    pub genre: String,
    pub nom: String,
    /// `productState` tel que Windows le donne.
    pub etat: u32,
    /// L'exécutable qui rend compte, tel qu'inscrit (variables non développées).
    pub chemin: Option<String>,
}

impl Inscription {
    /// « antivirus », « pare-feu » ou « anti-espions ».
    pub fn genre_lisible(&self) -> &'static str {
        match self.genre.as_str() {
            "FirewallProduct" => "pare-feu",
            "AntiSpywareProduct" => "anti-espions",
            _ => "antivirus",
        }
    }

    /// L'état écrit d'après `productState` (masque 0xF000 : marche, arrêt, pause, expiré ;
    /// masque 0x00F0 : signatures à jour ou non).
    pub fn etat_lisible(&self) -> &'static str {
        let a_jour = (self.etat >> 4) & 0xF == 0;
        match (self.etat >> 12) & 0xF {
            1 if a_jour => "Actif",
            1 => "Actif, pas à jour",
            2 => "En pause",
            3 => "Expiré",
            _ => "Désactivé",
        }
    }

    pub fn actif(&self) -> bool {
        (self.etat >> 12) & 0xF == 1
    }

    /// La commande à lancer soi-même, en administrateur, pour retirer l'inscription. Montrée,
    /// jamais exécutée par Clean.
    pub fn commande_retrait(&self) -> String {
        let nom: String = self.nom.chars().filter(|c| !matches!(c, '"' | '`' | '$') && !c.is_control()).collect();
        let nom = nom.replace('\'', "''");
        format!(
            "Get-CimInstance -Namespace root/SecurityCenter2 -ClassName {} -Filter \"displayName='{nom}'\" | Remove-CimInstance",
            self.genre
        )
    }
}

/// Relit la sortie JSON du script.
pub fn depuis_json(valeur: serde_json::Value) -> Vec<Inscription> {
    crate::powershell::liste(valeur)
        .into_iter()
        .filter_map(|v| {
            let genre = v["genre"].as_str()?.to_string();
            if !["AntiVirusProduct", "FirewallProduct", "AntiSpywareProduct"].contains(&genre.as_str()) {
                return None;
            }
            let nom = v["nom"].as_str().map(str::trim).filter(|s| !s.is_empty())?.to_string();
            let etat = u32::try_from(v["etat"].as_i64().unwrap_or(0)).unwrap_or(0);
            let chemin = v["chemin"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            Some(Inscription { genre, nom, etat, chemin })
        })
        .collect()
}

/// Lit les inscriptions (quelques secondes, lecture seule). Liste vide si WMI ne répond pas.
pub fn lire(annule: &AtomicBool) -> Vec<Inscription> {
    crate::powershell::lire(SCRIPT, Duration::from_secs(60), annule).map(depuis_json).unwrap_or_default()
}

/// L'exécutable inscrit existe-t-il (variables d'environnement développées) ?
pub fn executable_present(chemin: &str) -> bool {
    let developpe = crate::win::registre::developper(chemin.trim().trim_matches('"'));
    Path::new(&developpe).is_file()
}

/// Les inscriptions orphelines : l'exécutable inscrit a disparu, ou (sans chemin) un produit du
/// même nom est orphelin, et aucun programme installé ne porte ce nom.
pub fn orphelines(
    liste: &[Inscription],
    present: &dyn Fn(&str) -> bool,
    installe: &dyn Fn(&str) -> bool,
) -> Vec<Inscription> {
    let disparu = |i: &Inscription| i.chemin.as_deref().is_some_and(|c| !present(c));
    let noms_disparus: Vec<String> = liste.iter().filter(|i| disparu(i)).map(|i| i.nom.to_lowercase()).collect();
    liste
        .iter()
        .filter(|i| disparu(i) || (i.chemin.is_none() && noms_disparus.contains(&i.nom.to_lowercase())))
        .filter(|i| !installe(&i.nom))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ins(genre: &str, nom: &str, etat: u32, chemin: Option<&str>) -> Inscription {
        Inscription { genre: genre.into(), nom: nom.into(), etat, chemin: chemin.map(str::to_string) }
    }

    #[test]
    fn lit_le_json_et_l_etat() {
        let v = serde_json::json!([
            { "genre": "AntiVirusProduct", "nom": "Windows Defender", "etat": 397568, "chemin": "%ProgramFiles%\\Windows Defender\\MsMpeng.exe" },
            { "genre": "FirewallProduct", "nom": "Antivirus Exemple", "etat": 266240, "chemin": "" },
            { "genre": "Autre", "nom": "x", "etat": 0 }
        ]);
        let l = depuis_json(v);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].etat_lisible(), "Actif");
        assert!(l[0].actif());
        assert_eq!(l[1].chemin, None);
        assert_eq!(l[1].genre_lisible(), "pare-feu");
        assert_eq!(ins("AntiVirusProduct", "x", 0x0000, None).etat_lisible(), "Désactivé");
        assert_eq!(ins("AntiVirusProduct", "x", 0x1010, None).etat_lisible(), "Actif, pas à jour");
        // Un objet seul (une seule inscription) est accepté.
        assert_eq!(depuis_json(serde_json::json!({ "genre": "AntiVirusProduct", "nom": "Seul", "etat": 0 })).len(), 1);
    }

    #[test]
    fn repere_les_orphelines_seulement() {
        let liste = vec![
            ins("AntiVirusProduct", "Windows Defender", 397568, Some(r"C:\present.exe")),
            ins("AntiVirusProduct", "Antivirus Exemple", 266240, Some(r"C:\disparu.exe")),
            ins("FirewallProduct", "Antivirus Exemple", 266240, None),
            ins("FirewallProduct", "Pare-feu Autre", 266240, None),
        ];
        let present = |c: &str| c.contains("present");
        let o = orphelines(&liste, &present, &|_| false);
        assert_eq!(
            o.iter().map(|i| (i.genre.as_str(), i.nom.as_str())).collect::<Vec<_>>(),
            [("AntiVirusProduct", "Antivirus Exemple"), ("FirewallProduct", "Antivirus Exemple")]
        );
        assert!(orphelines(&liste, &present, &|n| n == "Antivirus Exemple").is_empty(), "encore installé");
    }

    #[test]
    fn commande_de_retrait_sans_injection() {
        let i = ins("AntiVirusProduct", "Nom d'essai\"; Stop-Computer", 0, None);
        let c = i.commande_retrait();
        assert!(c.contains("displayName='Nom d''essai; Stop-Computer'"), "{c}");
        assert!(c.starts_with("Get-CimInstance -Namespace root/SecurityCenter2 -ClassName AntiVirusProduct"));
    }

    #[test]
    fn le_script_ne_fait_que_lire() {
        for verbe in crate::powershell::VERBES_INTERDITS {
            assert!(!SCRIPT.contains(verbe), "{verbe}");
        }
    }
}
