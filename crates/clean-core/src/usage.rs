//! Dernière utilisation des programmes (spec 029), en lecture seule.
//!
//! Source : **UserAssist**, l'historique que l'Explorateur tient des programmes lancés depuis le
//! menu Démarrer, le bureau ou la barre des tâches (`HKCU\…\Explorer\UserAssist\{GUID}\Count`).
//! Les noms y sont chiffrés en ROT13 ; chaque valeur porte le nombre de lancements et la date du
//! dernier. Un programme lancé autrement (ligne de commande, service, autre programme) n'y figure
//! pas : sa date reste inconnue, jamais devinée.
//!
//! Écartés : BAM (chemins `\Device\HarddiskVolumeN`, droits selon les versions), Prefetch (droits
//! administrateur), l'historique d'activité et la télémétrie de Windows.

use std::path::Path;

/// Un lancement connu de Windows : la cible (chemin d'exécutable en minuscules, ou identifiant
/// d'appli du Store), la date du dernier lancement (secondes depuis 1970) et leur nombre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lancement {
    pub cible: String,
    pub dernier: u64,
    pub nombre: u32,
}

/// Programmes lancés (exécutables et applis du Store).
pub const GUID_EXECUTABLES: &str = "{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}";

/// Dossiers connus de Windows qui préfixent les chemins de UserAssist, et leur variable.
const DOSSIERS_CONNUS: [(&str, &str); 8] = [
    ("{6D809377-6AF0-444B-8957-A3773F02200E}", "ProgramW6432"),
    ("{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}", "ProgramFiles(x86)"),
    ("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}", "SystemRoot|System32"),
    ("{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}", "SystemRoot|SysWOW64"),
    ("{F38BF404-1D43-42F2-9305-67DE0B28FC23}", "SystemRoot"),
    ("{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}", "LOCALAPPDATA"),
    ("{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}", "APPDATA"),
    ("{5E6C858F-0E22-4760-9AFE-EA3317B67173}", "USERPROFILE"),
];

/// ROT13 sur les lettres ASCII ; le reste ne bouge pas.
pub fn rot13(texte: &str) -> String {
    texte
        .chars()
        .map(|c| match c {
            'a'..='z' => (((c as u8 - b'a') + 13) % 26 + b'a') as char,
            'A'..='Z' => (((c as u8 - b'A') + 13) % 26 + b'A') as char,
            _ => c,
        })
        .collect()
}

/// FILETIME (centaines de ns depuis 1601) en secondes depuis 1970 ; `None` avant 1970 ou à zéro.
pub fn filetime_en_secondes(ft: u64) -> Option<u64> {
    (ft / 10_000_000).checked_sub(11_644_473_600).filter(|s| *s > 0)
}

/// Décode une valeur de `Count` : son nom (ROT13) et ses 72 octets (Windows 7 et suivants :
/// nombre de lancements à l'octet 4, FILETIME du dernier à l'octet 60). `variable` rend la valeur
/// d'une variable d'environnement, pour remplacer le dossier connu en tête du chemin.
pub fn decoder(nom: &str, octets: &[u8], variable: &dyn Fn(&str) -> Option<String>) -> Option<Lancement> {
    if octets.len() < 68 {
        return None;
    }
    let nombre = u32::from_le_bytes(octets[4..8].try_into().ok()?);
    let ft = u64::from_le_bytes(octets[60..68].try_into().ok()?);
    let dernier = filetime_en_secondes(ft)?;
    let mut cible = rot13(nom);
    if cible.starts_with("UEME_") {
        return None;
    }
    for (guid, var) in DOSSIERS_CONNUS {
        if cible.len() >= guid.len() && cible[..guid.len()].eq_ignore_ascii_case(guid) {
            let (var, sous) = var.split_once('|').unwrap_or((var, ""));
            let mut racine =
                variable(var).or_else(|| (var == "ProgramW6432").then(|| variable("ProgramFiles")).flatten())?;
            if !sous.is_empty() {
                racine = format!("{racine}\\{sous}");
            }
            cible = format!("{racine}{}", &cible[guid.len()..]);
            break;
        }
    }
    Some(Lancement { cible: cible.to_lowercase(), dernier, nombre })
}

/// La dernière utilisation d'un programme installé dans `dossier` : le plus récent des lancements
/// d'un exécutable rangé dessous, et leur nombre total.
pub fn dans_dossier(dossier: &Path, lancements: &[Lancement]) -> Option<(u64, u32)> {
    let mut prefixe = dossier.to_string_lossy().trim_end_matches('\\').to_lowercase();
    prefixe.push('\\');
    cumuler(lancements.iter().filter(|l| l.cible.starts_with(&prefixe)))
}

/// La dernière utilisation d'une appli du Store, par son nom de famille (`Editeur.Appli_abc123`) :
/// UserAssist la note sous son identifiant d'appli (`Editeur.Appli_abc123!App`).
pub fn de_famille(famille: &str, lancements: &[Lancement]) -> Option<(u64, u32)> {
    let famille = famille.to_lowercase();
    cumuler(lancements.iter().filter(|l| l.cible.split('!').next() == Some(famille.as_str())))
}

fn cumuler<'a>(liste: impl Iterator<Item = &'a Lancement>) -> Option<(u64, u32)> {
    liste.fold(None, |acc, l| match acc {
        None => Some((l.dernier, l.nombre)),
        Some((d, n)) => Some((d.max(l.dernier), n.saturating_add(l.nombre))),
    })
}

/// Lit UserAssist (lecture seule) ; une liste vide si l'historique est désactivé ou illisible.
pub fn lire() -> Vec<Lancement> {
    use crate::win::Ruche;
    use crate::win::registre::{Valeur, lire_cle};
    let chemin = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{GUID_EXECUTABLES}\Count");
    let Some(cle) = lire_cle(Ruche::Utilisateur, &chemin) else { return Vec::new() };
    let variable = |v: &str| std::env::var(v).ok();
    cle.valeurs
        .iter()
        .filter_map(|(nom, valeur)| match valeur {
            Valeur::Octets(o) => decoder(nom, o, &variable),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn octets(nombre: u32, ft: u64) -> Vec<u8> {
        let mut v = vec![0u8; 72];
        v[4..8].copy_from_slice(&nombre.to_le_bytes());
        v[60..68].copy_from_slice(&ft.to_le_bytes());
        v
    }

    fn env(v: &str) -> Option<String> {
        match v {
            "ProgramW6432" => Some(r"C:\Program Files".into()),
            "ProgramFiles(x86)" => Some(r"C:\Program Files (x86)".into()),
            "SystemRoot" => Some(r"C:\Windows".into()),
            _ => None,
        }
    }

    #[test]
    fn rot13_aller_retour() {
        assert_eq!(rot13("Hello, World!"), "Uryyb, Jbeyq!");
        assert_eq!(rot13(&rot13("C:\\Exemple\\appli.exe")), "C:\\Exemple\\appli.exe");
    }

    #[test]
    fn decode_une_valeur_de_userassist() {
        // 1er janvier 2026 à 0 h UTC = 1 767 225 600 s.
        let ft = (1_767_225_600u64 + 11_644_473_600) * 10_000_000;
        let nom = rot13(r"{6D809377-6AF0-444B-8957-A3773F02200E}\Exemple\Appli.exe");
        let l = decoder(&nom, &octets(7, ft), &env).unwrap();
        assert_eq!(l.cible, r"c:\program files\exemple\appli.exe");
        assert_eq!(l.dernier, 1_767_225_600);
        assert_eq!(l.nombre, 7);
        let systeme =
            decoder(&rot13(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe"), &octets(1, ft), &env).unwrap();
        assert_eq!(systeme.cible, r"c:\windows\system32\notepad.exe");
        assert!(decoder(&nom, &octets(3, 0), &env).is_none(), "jamais lancé");
        assert!(decoder(&nom, &[0u8; 16], &env).is_none(), "trop court");
        assert!(decoder(&rot13("UEME_CTLSESSION"), &octets(1, ft), &env).is_none());
    }

    #[test]
    fn rapprochement_par_dossier_et_par_famille() {
        let liste = vec![
            Lancement { cible: r"c:\program files\exemple\appli.exe".into(), dernier: 100, nombre: 2 },
            Lancement { cible: r"c:\program files\exemple\outils\aide.exe".into(), dernier: 300, nombre: 1 },
            Lancement { cible: r"c:\program files\exemple2\autre.exe".into(), dernier: 900, nombre: 5 },
            Lancement { cible: "editeur.appli_abc123!app".into(), dernier: 50, nombre: 4 },
        ];
        assert_eq!(dans_dossier(Path::new(r"C:\Program Files\Exemple\"), &liste), Some((300, 3)));
        assert_eq!(dans_dossier(Path::new(r"C:\Program Files\Absent"), &liste), None);
        assert_eq!(de_famille("Editeur.Appli_abc123", &liste), Some((50, 4)));
    }
}
