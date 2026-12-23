//! Secrets en clair (spec 034, ADR 0015) sur un bac à sable : un faux profil et un faux dossier de
//! projets, avec des secrets **factices** (un préfixe et une lettre répétée). La recherche les trouve,
//! les juge, et **aucune valeur** ne se retrouve dans ce qu'elle rend (ni dans son JSON).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod commun;

use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;

use clean_core::git::Git;
use clean_core::secrets::{Gravite, Regles, Sorte, chercher};
use commun::*;

fn git(dossier: &Path, args: &[&str]) {
    let s = Command::new("git")
        .args(["-c", "user.name=Essai", "-c", "user.email=essai@exemple.invalid", "-c", "core.hooksPath=NUL"])
        .args(["-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false"])
        .arg("-C")
        .arg(dossier)
        .args(args)
        .output()
        .unwrap();
    assert!(s.status.success(), "git {args:?} : {}", String::from_utf8_lossy(&s.stderr));
}

#[test]
fn trouvailles_jugees_sans_jamais_la_valeur() {
    let bac = BacASable::nouveau("secrets");
    let profil = chemins_sans_prefixe(&bac.dossier("profil"));
    let projets = chemins_sans_prefixe(&bac.dossier("projets"));
    let jeton_gh = format!("ghp_{}", "q".repeat(36));
    let jeton_ia = format!("sk-ant-{}", "w".repeat(90));
    let mot_de_passe = "y".repeat(14);

    // Profil : identifiants d'un outil (attendu), historique (à surveiller), conversation.
    std::fs::create_dir_all(profil.join(".aws")).unwrap();
    std::fs::write(profil.join(r".aws\credentials"), format!("[default]\naws_secret_access_key = {mot_de_passe}\n"))
        .unwrap();
    let historique = profil.join(r"AppData\Roaming\Microsoft\Windows\PowerShell\PSReadLine");
    std::fs::create_dir_all(&historique).unwrap();
    std::fs::write(historique.join("ConsoleHost_history.txt"), format!("git status\n$env:CLE = '{jeton_ia}'\n"))
        .unwrap();
    let conversation = profil.join(r".claude\projects\projet-a");
    std::fs::create_dir_all(&conversation).unwrap();
    std::fs::write(conversation.join("a.jsonl"), format!("{{\"texte\": \"{jeton_gh}\"}}\n")).unwrap();
    // Un gros fichier et un binaire : pas lus.
    std::fs::write(conversation.join("gros.jsonl"), vec![b'a'; 21 << 20]).unwrap();
    std::fs::write(profil.join(r".claude\projects\binaire.jsonl"), [0u8, 1, 2, 3]).unwrap();

    // Projets : un .env suivi par git (à protéger), un .env ignoré (à surveiller), un exemple (pas lu).
    let site = projets.join("site");
    std::fs::create_dir_all(&site).unwrap();
    let avec_git = Git::trouver().is_some();
    if avec_git {
        git(&site, &["init", "-q"]);
    }
    std::fs::write(site.join(".env"), format!("GITHUB_TOKEN={jeton_gh}\n")).unwrap();
    std::fs::write(site.join(".env.local"), format!("DB_PASSWORD={mot_de_passe}\n")).unwrap();
    std::fs::write(site.join(".env.example"), format!("GITHUB_TOKEN={jeton_gh}\n")).unwrap();
    std::fs::write(site.join(".gitignore"), ".env.local\n").unwrap();
    std::fs::create_dir_all(site.join("node_modules")).unwrap();
    std::fs::write(site.join(r"node_modules\.env"), format!("X={jeton_gh}\n")).unwrap();
    if avec_git {
        git(&site, &["add", ".env", ".gitignore"]);
    }

    let racine = profil.display().to_string();
    let env = move |nom: &str| -> Option<String> {
        match nom {
            "USERPROFILE" => Some(racine.clone()),
            "APPDATA" => Some(format!(r"{racine}\AppData\Roaming")),
            "LOCALAPPDATA" => Some(format!(r"{racine}\AppData\Local")),
            _ => None,
        }
    };
    let regles = Regles::charger().unwrap();
    let git_trouve = Git::trouver();
    let mut appels = 0;
    let r = chercher(
        &regles,
        std::slice::from_ref(&projets),
        &env,
        git_trouve.as_ref(),
        &AtomicBool::new(false),
        &mut |_, _| appels += 1,
    );
    assert!(appels > 0);
    assert_eq!((r.trop_gros, r.binaires), (1, 1));
    let de =
        |fin: &str| r.trouvailles.iter().filter(|t| t.fichier.to_string_lossy().ends_with(fin)).collect::<Vec<_>>();

    assert_eq!(de("credentials")[0].sorte, Sorte::Identifiants);
    assert_eq!(de("ConsoleHost_history.txt")[0].id, "anthropic");
    assert_eq!(de("ConsoleHost_history.txt")[0].ligne, 2);
    assert_eq!(de("a.jsonl")[0].sorte, Sorte::Conversation);
    assert_eq!(de("a.jsonl")[0].regle.as_deref(), Some("claude-conversations"));
    assert!(de(".env.example").is_empty());
    assert!(r.trouvailles.iter().all(|t| !t.fichier.to_string_lossy().contains("node_modules")));
    let env_suivi = de(r"site\.env");
    assert_eq!(env_suivi.len(), 1);
    if avec_git {
        assert_eq!(env_suivi[0].gravite, Gravite::AProteger);
        assert!(env_suivi[0].conseil.as_deref().is_some_and(|c| c.contains("GitHub")));
        assert!(de(".env.local")[0].raisons.iter().any(|x| x.contains("ignoré par git")));
    }

    // Un fichier verrouillé par un autre programme est compté, jamais passé sous silence.
    {
        use std::os::windows::fs::OpenOptionsExt;
        let _verrou = std::fs::OpenOptions::new().read(true).share_mode(0).open(site.join(".env.local")).unwrap();
        let v = chercher(&regles, std::slice::from_ref(&projets), &env, None, &AtomicBool::new(false), &mut |_, _| {});
        assert_eq!((r.illisibles, v.illisibles), (0, 1));
    }
    // Arrêtée dès le parcours des dossiers : jamais présentée comme complète.
    let a = chercher(&regles, std::slice::from_ref(&projets), &env, None, &AtomicBool::new(true), &mut |_, _| {});
    assert!(a.interrompue && a.fichiers_lus == 0);

    // Aucune valeur, ni dans les trouvailles, ni dans leur JSON.
    let json = serde_json::to_string(&r).unwrap();
    for valeur in [&jeton_gh, &jeton_ia, &mot_de_passe] {
        assert!(!json.contains(valeur.as_str()), "valeur dans le JSON");
        assert!(!json.contains(&valeur[valeur.len() - 6..]), "fin de valeur dans le JSON");
    }
}
