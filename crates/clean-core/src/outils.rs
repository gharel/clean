//! Les outils de Windows que Clean ouvre (specs 010 à 015 et 020) : une **liste fermée**. La fenêtre ne
//! donne qu'un nom ; le programme et ses arguments sont écrits ici. Clean ouvre l'outil et ne
//! règle rien lui-même : c'est vous qui agissez, dans l'outil de Windows.

use std::path::PathBuf;

/// Ce qu'il faut lancer : un programme et ses arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lancement {
    pub programme: PathBuf,
    pub arguments: Vec<String>,
}

/// Les noms acceptés, dans l'ordre de la liste.
pub const NOMS: [&str; 34] = [
    "gestionnaire",
    "gestionnaire-processus",
    "planificateur",
    "applis",
    "applis-demarrage",
    "windows-update",
    "windows-update-accueil",
    "stockage",
    "app-installer",
    "optimiser-lecteurs",
    "options-performances",
    "moniteur-ressources",
    "alimentation",
    "securite",
    // Spec 020, lot B.
    "fiabilite",
    "gestionnaire-peripheriques",
    "observateur-evenements",
    "options-alimentation",
    "indexation",
    "msconfig",
    "disques-volumes",
    "affichage-avance",
    "graphiques",
    "mode-jeu",
    "captures",
    "proxy",
    "optimisation-distribution",
    "recuperation",
    "mises-a-jour-facultatives",
    "economiseur",
    "effets-visuels",
    "analyse-antivirus",
    // Spec 034 : le pare-feu, pour un programme ouvert au réseau.
    "pare-feu",
    // Spec 037 : la console Services, pour un service de Windows qui écoute le réseau.
    "services",
];

fn windows() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
}

fn system32() -> PathBuf {
    windows().join("System32")
}

/// L'Explorateur de Windows, par son chemin complet (jamais un `explorer.exe` trouvé ailleurs).
fn explorateur(argument: String) -> Lancement {
    Lancement { programme: windows().join("explorer.exe"), arguments: vec![argument] }
}

fn programme(nom: &str, arguments: &[&str]) -> Lancement {
    Lancement { programme: system32().join(nom), arguments: arguments.iter().map(|a| a.to_string()).collect() }
}

/// Une console de System32 (`.msc`), ouverte par l'Explorateur par son chemin complet.
fn console(nom: &str) -> Lancement {
    explorateur(system32().join(nom).to_string_lossy().into_owned())
}

/// Une page des Paramètres ou une adresse d'appli de Windows, ouverte par l'Explorateur.
fn adresse(a: &str) -> Lancement {
    explorateur(a.to_string())
}

/// Le lancement d'un outil, ou `None` pour un nom inconnu.
pub fn lancement(nom: &str) -> Option<Lancement> {
    Some(match nom {
        "gestionnaire" => programme("taskmgr.exe", &["/0", "/startup"]),
        "gestionnaire-processus" => programme("taskmgr.exe", &[]),
        "planificateur" => explorateur(system32().join("taskschd.msc").to_string_lossy().into_owned()),
        "applis" => adresse(crate::programmes::PARAMETRES_APPLIS),
        "applis-demarrage" => adresse(crate::demarrage::PARAMETRES_DEMARRAGE),
        "windows-update" => adresse(crate::pilotes::PAGE_WINDOWS_UPDATE),
        "windows-update-accueil" => adresse("ms-settings:windowsupdate"),
        "stockage" => adresse(crate::sante::PAGE_STOCKAGE),
        "app-installer" => adresse("ms-windows-store://pdp/?ProductId=9NBLGGH4NNS1"),
        "optimiser-lecteurs" => programme("dfrgui.exe", &[]),
        "options-performances" => programme("SystemPropertiesPerformance.exe", &[]),
        "moniteur-ressources" => programme("resmon.exe", &[]),
        "alimentation" => adresse("ms-settings:powersleep"),
        "securite" => adresse("windowsdefender:"),
        "fiabilite" => programme("perfmon.exe", &["/rel"]),
        "gestionnaire-peripheriques" => console("devmgmt.msc"),
        "observateur-evenements" => console("eventvwr.msc"),
        "options-alimentation" => programme("control.exe", &["/name", "Microsoft.PowerOptions"]),
        "indexation" => programme("control.exe", &["srchadmin.dll"]),
        "msconfig" => programme("msconfig.exe", &[]),
        "disques-volumes" => adresse("ms-settings:disksandvolumes"),
        "affichage-avance" => adresse("ms-settings:display-advanced"),
        "graphiques" => adresse("ms-settings:display-advancedgraphics"),
        "mode-jeu" => adresse("ms-settings:gaming-gamemode"),
        "captures" => adresse("ms-settings:gaming-gamedvr"),
        "proxy" => adresse("ms-settings:network-proxy"),
        "optimisation-distribution" => adresse("ms-settings:delivery-optimization"),
        "recuperation" => adresse("ms-settings:recovery"),
        "mises-a-jour-facultatives" => adresse("ms-settings:windowsupdate-optionalupdates"),
        "economiseur" => adresse("ms-settings:batterysaver"),
        "effets-visuels" => adresse("ms-settings:easeofaccess-visualeffects"),
        "analyse-antivirus" => adresse("windowsdefender://threat"),
        "pare-feu" => console("WF.msc"),
        "services" => console("services.msc"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liste_fermee() {
        for nom in NOMS {
            let l = lancement(nom).unwrap_or_else(|| panic!("{nom}"));
            let exe = l.programme.file_name().unwrap().to_string_lossy().to_lowercase();
            // Seulement des outils de Windows : l'Explorateur, ou un programme de System32.
            assert!(l.programme.is_absolute(), "{nom}");
            assert!(exe == "explorer.exe" || l.programme.parent().is_some_and(|p| p.ends_with("System32")), "{nom}");
            if exe == "explorer.exe" {
                assert_eq!(l.arguments.len(), 1, "{nom}");
                let a = &l.arguments[0];
                let msc = a.ends_with(".msc") && PathBuf::from(a).parent().is_some_and(|p| p.ends_with("System32"));
                assert!(
                    a.starts_with("ms-settings:")
                        || a.starts_with("ms-windows-store:")
                        || a == "windowsdefender:"
                        || a == "windowsdefender://threat"
                        || msc,
                    "{nom} : {a}"
                );
            }
        }
        // Spec 020 : le Moniteur de fiabilité, le Panneau de configuration et msconfig avec leurs
        // seuls arguments fixes.
        let arguments = |nom: &str| lancement(nom).unwrap().arguments;
        assert_eq!(arguments("fiabilite"), ["/rel"]);
        assert_eq!(arguments("options-alimentation"), ["/name", "Microsoft.PowerOptions"]);
        assert_eq!(arguments("indexation"), ["srchadmin.dll"]);
        assert!(arguments("msconfig").is_empty());
        // Chaque nom n'apparaît qu'une fois.
        let mut tries = NOMS.to_vec();
        tries.sort_unstable();
        tries.dedup();
        assert_eq!(tries.len(), NOMS.len());
        for inconnu in
            ["", "cmd", "powershell", "regedit", "ms-settings:", "gestionnaire ", "C:\\Windows\\System32\\cmd.exe"]
        {
            assert!(lancement(inconnu).is_none(), "{inconnu}");
        }
        // Aucun outil n'arrête, ne redémarre ni ne règle quoi que ce soit lui-même.
        for nom in NOMS {
            let l = lancement(nom).unwrap();
            let tout = format!("{} {}", l.programme.display(), l.arguments.join(" ")).to_lowercase();
            for interdit in ["shutdown", "powercfg", "defrag.exe", "/setactive", "taskkill", "fsutil", "mpcmdrun"] {
                assert!(!tout.contains(interdit), "{nom}");
            }
        }
    }
}
