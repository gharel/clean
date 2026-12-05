//! Fermer poliment les programmes qui bloquent un aperçu (spec 023, ADR 0011).
//!
//! Clean demande à un programme de se fermer comme un clic sur la croix de sa fenêtre : il
//! poste `WM_CLOSE` à ses fenêtres principales, puis attend. Seuls les processus notés par
//! l'aperçu, qui ont une fenêtre et ne sont pas protégés, sont concernés. Jamais de fermeture
//! forcée.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::win;

/// Jamais fermés par Clean : le bureau de Windows et ses hôtes.
pub const PROTEGES: &[&str] = &[
    "explorer.exe",
    "dwm.exe",
    "csrss.exe",
    "winlogon.exe",
    "sihost.exe",
    "ShellExperienceHost.exe",
    "StartMenuExperienceHost.exe",
    "SearchHost.exe",
    "TextInputHost.exe",
    "ApplicationFrameHost.exe",
    "LockApp.exe",
    "clean.exe",
];

/// Un processus noté par l'aperçu : son identifiant et le nom de son exécutable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cible {
    pub pid: u32,
    pub nom: String,
}

/// Peut-on demander à ce processus de se fermer ? Il a une fenêtre sur le bureau, ce n'est ni
/// Clean, ni un processus du système, ni un hôte du bureau de Windows.
pub fn fermable(cible: &Cible, avec_fenetre: &HashSet<u32>, moi: u32) -> bool {
    cible.pid > 4
        && cible.pid != moi
        && avec_fenetre.contains(&cible.pid)
        && !PROTEGES.iter().any(|p| p.eq_ignore_ascii_case(&cible.nom))
}

/// Les processus qui ont une fenêtre principale sur le bureau.
pub fn processus_avec_fenetre() -> HashSet<u32> {
    win::fenetres::processus_avec_fenetre()
}

/// Ce qu'a donné une demande de fermeture, par nom de programme.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Fermeture {
    /// Programmes prévenus.
    pub demandes: Vec<String>,
    /// Programmes dont tous les exemplaires prévenus se sont fermés.
    pub fermes: Vec<String>,
    /// Programmes prévenus encore ouverts après l'attente.
    pub restes: Vec<String>,
    /// Programmes que Clean ne ferme pas (sans fenêtre, protégés).
    pub refuses: Vec<String>,
}

fn ajouter(liste: &mut Vec<String>, nom: &str) {
    if !liste.iter().any(|n| n.eq_ignore_ascii_case(nom)) {
        liste.push(nom.to_string());
    }
}

/// Les cibles encore en cours, sous le même nom (un identifiant réutilisé par un autre programme
/// ne compte pas).
fn encore_la(cibles: &[Cible]) -> Vec<Cible> {
    let en_cours = win::processus_pids().unwrap_or_default();
    cibles
        .iter()
        .filter(|c| en_cours.iter().any(|(pid, nom)| *pid == c.pid && nom.eq_ignore_ascii_case(&c.nom)))
        .cloned()
        .collect()
}

/// Demande aux cibles fermables de se fermer, puis attend `attente` au plus qu'elles se terminent.
pub fn fermer(cibles: &[Cible], attente: Duration) -> Fermeture {
    let moi = std::process::id();
    let fenetres = processus_avec_fenetre();
    let mut resultat = Fermeture::default();
    let mut prevenues = Vec::new();
    for c in encore_la(cibles) {
        if fermable(&c, &fenetres, moi) {
            prevenues.push(c);
        } else {
            ajouter(&mut resultat.refuses, &c.nom);
        }
    }
    let pids: HashSet<u32> = prevenues.iter().map(|c| c.pid).collect();
    if !pids.is_empty() {
        win::fenetres::demander_fermeture(&pids);
    }
    for c in &prevenues {
        ajouter(&mut resultat.demandes, &c.nom);
    }
    let debut = Instant::now();
    let mut restants = prevenues.clone();
    while !restants.is_empty() && debut.elapsed() < attente {
        std::thread::sleep(Duration::from_millis(250));
        restants = encore_la(&restants);
    }
    for nom in &resultat.demandes {
        if restants.iter().any(|c| c.nom.eq_ignore_ascii_case(nom)) {
            resultat.restes.push(nom.clone());
        } else {
            resultat.fermes.push(nom.clone());
        }
    }
    resultat.refuses.retain(|n| !resultat.demandes.iter().any(|d| d.eq_ignore_ascii_case(n)));
    resultat
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cible(pid: u32, nom: &str) -> Cible {
        Cible { pid, nom: nom.into() }
    }

    #[test]
    fn seulement_les_programmes_a_fenetre_non_proteges() {
        let fenetres: HashSet<u32> = [100, 200, 300, 400].into_iter().collect();
        assert!(fermable(&cible(100, "Code.exe"), &fenetres, 999));
        assert!(!fermable(&cible(150, "node.exe"), &fenetres, 999), "sans fenêtre");
        assert!(!fermable(&cible(200, "explorer.exe"), &fenetres, 999), "le bureau");
        assert!(!fermable(&cible(300, "EXPLORER.EXE"), &fenetres, 999), "quelle que soit la casse");
        assert!(!fermable(&cible(400, "Clean.exe"), &fenetres, 999), "Clean lui-même, par son nom");
        assert!(!fermable(&cible(100, "Code.exe"), &fenetres, 100), "Clean lui-même, par son identifiant");
        assert!(!fermable(&cible(4, "System"), &[4].into_iter().collect(), 999), "le système");
    }

    #[test]
    fn jamais_de_fermeture_forcee_dans_les_sources() {
        // Les mots cherchés sont assemblés ici pour que ce test ne se trouve pas lui-même.
        let interdits =
            [concat!("Terminate", "Process"), concat!("Command::new(\"task", "kill"), concat!("task", "kill.exe")];
        let racines =
            [concat!(env!("CARGO_MANIFEST_DIR"), "/src"), concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/src")];
        let mut lus = 0;
        let mut pile: Vec<std::path::PathBuf> = racines.iter().map(std::path::PathBuf::from).collect();
        while let Some(d) = pile.pop() {
            let Ok(entrees) = std::fs::read_dir(&d) else { continue };
            for e in entrees.flatten() {
                let p = e.path();
                if p.is_dir() {
                    pile.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let texte = std::fs::read_to_string(&p).unwrap();
                    lus += 1;
                    for mot in interdits {
                        assert!(!texte.contains(mot), "{mot} dans {}", p.display());
                    }
                }
            }
        }
        assert!(lus > 20, "sources lues : {lus}");
    }

    /// Essai réel : ferme poliment un Bloc-notes lancé par le test. Jamais sur un PC de
    /// développement : seulement dans l'intégration continue (`CLEAN_ESSAI_FERMETURE`).
    #[test]
    #[ignore = "ferme un programme : intégration continue seulement"]
    fn ferme_poliment_un_bloc_notes() {
        if std::env::var_os("CLEAN_ESSAI_FERMETURE").is_none() {
            return;
        }
        let mut enfant = std::process::Command::new(r"C:\Windows\System32\notepad.exe").spawn().unwrap();
        let pid = enfant.id();
        // Le Bloc-notes de Windows 11 relaie parfois sa fenêtre à un autre processus : on prend
        // tous les « notepad.exe » qui ont une fenêtre.
        let mut cibles = Vec::new();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(250));
            let fenetres = processus_avec_fenetre();
            cibles = win::processus_pids()
                .unwrap_or_default()
                .into_iter()
                .filter(|(p, n)| n.eq_ignore_ascii_case("notepad.exe") && fenetres.contains(p))
                .map(|(p, n)| Cible { pid: p, nom: n })
                .collect();
            if !cibles.is_empty() {
                break;
            }
        }
        assert!(!cibles.is_empty(), "le Bloc-notes {pid} n'a pas de fenêtre");
        let r = fermer(&cibles, Duration::from_secs(8));
        assert_eq!(r.demandes, vec!["notepad.exe".to_string()], "{r:?}");
        assert_eq!(r.fermes, vec!["notepad.exe".to_string()], "{r:?}");
        let _ = enfant.wait();
    }
}
