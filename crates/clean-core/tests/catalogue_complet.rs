//! Spec 003 : le catalogue complet sur de faux profils, une famille à la fois, avec ses pièges.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod commun;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use clean_core::apercu;
use clean_core::catalogue::{Catalogue, Emplacement, INTEGRE, Methode, Niveau, Perimetre};
use clean_core::chemins::Interdits;
use clean_core::mesure::{mesurer_emplacement_rapide, mesurer_rapide};
use commun::*;

struct Profil {
    bac: BacASable,
    env: HashMap<String, String>,
    interdits: Interdits,
}

impl Profil {
    fn nouveau() -> Profil {
        let bac = BacASable::nouveau("complet");
        let sans = |p: PathBuf| chemins_sans_prefixe(&p).display().to_string();
        let mut env = HashMap::new();
        for (nom, relatif) in [
            ("USERPROFILE", "Utilisateur"),
            ("LOCALAPPDATA", r"Utilisateur\AppData\Local"),
            ("APPDATA", r"Utilisateur\AppData\Roaming"),
            ("TEMP", r"Utilisateur\AppData\Local\Temp"),
            ("ProgramData", "ProgramData"),
        ] {
            env.insert(nom.to_string(), sans(bac.dossier(relatif)));
        }
        let mut interdits = Interdits::du_systeme();
        // Les interdits du faux profil, comme ceux du vrai.
        interdits.ajouter_arbre(&bac.dossier(r"Utilisateur\AppData\Local\Google\DriveFS"));
        interdits.ajouter_exact(&bac.chemin("Utilisateur"));
        interdits.ajouter_exact(&bac.chemin(r"Utilisateur\AppData\Local"));
        interdits.ajouter_exact(&bac.chemin(r"Utilisateur\AppData\Roaming"));
        interdits.ajouter_exact(&bac.chemin(r"Utilisateur\AppData\Local\Temp"));
        Profil { bac, env, interdits }
    }

    fn avec(mut self, nom: &str, valeur: String) -> Profil {
        self.env.insert(nom.to_string(), valeur);
        self
    }

    fn catalogue(&self) -> Catalogue {
        let env = self.env.clone();
        Catalogue::charger(INTEGRE, &self.interdits, &move |n| env.get(n).cloned()).unwrap()
    }

    fn emplacements(&self, catalogue: &Catalogue, id: &str) -> Vec<Emplacement> {
        let env = self.env.clone();
        catalogue.emplacements(catalogue.regle(id).unwrap(), &move |n| env.get(n).cloned())
    }

    fn f(&self, relatif: &str, taille: usize) -> PathBuf {
        self.bac.fichier(relatif, &vec![b'x'; taille])
    }
}

fn libelles(liste: &[Emplacement]) -> Vec<String> {
    let mut l: Vec<String> = liste.iter().map(|e| e.libelle.clone().unwrap_or_default()).collect();
    l.sort();
    l
}

fn noms(liste: &[Emplacement]) -> Vec<String> {
    let mut l: Vec<String> =
        liste.iter().map(|e| e.chemin.file_name().unwrap().to_string_lossy().into_owned()).collect();
    l.sort();
    l
}

/// Recule la modification et la création d'un fichier (un installateur téléchargé il y a longtemps).
fn vieillir(chemin: &Path, jours: u64) {
    use std::os::windows::fs::FileTimesExt;
    let date = SystemTime::now() - Duration::from_secs(jours * 86_400);
    let dates = fs::FileTimes::new().set_modified(date).set_created(date);
    fs::File::options().write(true).open(chemin).unwrap().set_times(dates).unwrap();
}

#[test]
fn caches_chromium_seulement_la_liste_blanche() {
    let p = Profil::nouveau();
    let appli = r"Utilisateur\AppData\Roaming\Discord";
    p.f(&format!(r"{appli}\Local State"), 10);
    p.f(&format!(r"{appli}\Preferences"), 10);
    for cache in ["Cache", "Code Cache", "GPUCache"] {
        p.f(&format!(r"{appli}\{cache}\data_0"), 100);
    }
    for donnee in ["Local Storage", "IndexedDB", "Session Storage", "blob_storage"] {
        p.f(&format!(r"{appli}\{donnee}\donnee"), 100);
    }
    for fichier in ["Cookies", "Login Data", "History"] {
        p.f(&format!(r"{appli}\{fichier}"), 100);
    }
    p.f(&format!(r"{appli}\Service Worker\CacheStorage\x"), 100);
    p.f(&format!(r"{appli}\Service Worker\Database\x"), 100);
    // Un dossier « Cache » sans profil Chromium à côté : rien à voir.
    p.f(r"Utilisateur\AppData\Roaming\AutreOutil\Cache\donnees-utiles", 100);
    // Dans le cache de Google Drive : jamais, même avec un profil Chromium.
    p.f(r"Utilisateur\AppData\Local\Google\DriveFS\Local State", 10);
    p.f(r"Utilisateur\AppData\Local\Google\DriveFS\Cache\x", 100);

    let c = p.catalogue();
    let trouves = p.emplacements(&c, "caches-applis");
    assert_eq!(noms(&trouves), ["Cache", "Code Cache", "GPUCache"]);
    assert!(trouves.iter().all(|e| e.libelle.as_deref() == Some("Discord") && e.methode == Methode::Contenu));
    let sw = p.emplacements(&c, "caches-service-worker");
    assert_eq!(noms(&sw), ["CacheStorage"]);
}

#[test]
fn installateurs_et_copies_de_pytorch() {
    let p = Profil::nouveau();
    p.f(r"Utilisateur\AppData\Local\appli-updater\pending\installateur.exe", 1000);
    p.f(r"Utilisateur\AppData\Local\updater-faux\x", 10);
    p.f(r"Utilisateur\AppData\Local\Programs\Studio\python\Lib\site-packages\torch\lib\c10.dll", 1000);
    p.f(r"Utilisateur\AppData\Local\outil\venv\Lib\site-packages\torch\__init__.py", 100);
    p.f(r"Utilisateur\AppData\Local\outil\torch\pas-un-paquet", 10);
    let c = p.catalogue();
    assert_eq!(libelles(&p.emplacements(&c, "installateurs-gardes")), ["appli-updater"]);
    let torch = p.emplacements(&c, "copies-pytorch");
    assert_eq!(libelles(&torch), ["Studio", "outil"]);
    assert_eq!(c.regle("copies-pytorch").unwrap().niveau, Niveau::Information);
}

#[test]
fn projets_dormants_et_dossiers_de_build() {
    let p = Profil::nouveau();
    let vieux = r"Utilisateur\www\ancien";
    for f in [p.f(&format!(r"{vieux}\Cargo.toml"), 10), p.f(&format!(r"{vieux}\README.md"), 10)] {
        vieillir(&f, 200);
    }
    p.f(&format!(r"{vieux}\target\debug\app.exe"), 100);
    p.f(r"Utilisateur\www\actif\Cargo.toml", 10);
    p.f(r"Utilisateur\www\actif\target\x", 100);
    p.f(r"Utilisateur\www\site\package.json", 10);
    p.f(r"Utilisateur\www\site\.gitignore", 0);
    fs::write(p.bac.chemin(r"Utilisateur\www\site\.gitignore"), "node_modules\n/dist/\n").unwrap();
    p.f(r"Utilisateur\www\site\dist\index.js", 100);
    p.f(r"Utilisateur\www\site\build\icone.png", 100);
    p.f(r"Utilisateur\www\py\pyproject.toml", 10);
    p.f(r"Utilisateur\www\py\.venv\Lib\x.py", 100);
    let c = p.catalogue();

    let cibles = p.emplacements(&c, "rust-target");
    assert_eq!(libelles(&cibles), ["actif", "ancien"]);
    let maintenant = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    for e in &cibles {
        let age = (maintenant - e.projet_modifie.unwrap()) / 86_400;
        match e.libelle.as_deref() {
            Some("ancien") => assert!(age >= 199, "projet ancien : {age} jours"),
            _ => assert!(age < 2),
        }
    }
    let builds = p.emplacements(&c, "builds-js");
    assert_eq!(noms(&builds), ["dist"], "build n’est pas dans le .gitignore : il peut être écrit à la main");
    assert_eq!(noms(&p.emplacements(&c, "python-venv")), [".venv"]);
}

/// Spec 042 : un sous-dossier d'un dépôt où l'on travaille n'est jamais dit dormant.
#[test]
fn un_paquet_d_un_depot_actif_n_est_pas_dormant() {
    let p = Profil::nouveau();
    vieillir(&p.f(r"Utilisateur\www\depot\paquets\a\package.json", 10), 200);
    p.f(r"Utilisateur\www\depot\paquets\a\node_modules\x\index.js", 100);
    p.f(r"Utilisateur\www\depot\.git\HEAD", 10);
    vieillir(&p.f(r"Utilisateur\www\seul\package.json", 10), 200);
    p.f(r"Utilisateur\www\seul\node_modules\x\index.js", 100);
    let maintenant = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    let c = p.catalogue();
    let trouves = p.emplacements(&c, "node-modules");
    let age = |nom: &str| {
        let e = trouves.iter().find(|e| e.libelle.as_deref() == Some(nom)).unwrap();
        (maintenant - e.projet_modifie.unwrap()) / 86_400
    };
    assert!(age("a") < 2, "le dépôt vient d’être touché");
    assert!(age("seul") >= 199);
}

/// Spec 007 : un dossier de projets ajouté est cherché comme le profil ; un dossier exclu n'est
/// jamais parcouru ni proposé, même s'il contient une cible du catalogue ou un build dormant.
#[test]
fn projets_ajoutes_et_dossiers_exclus() {
    let p = Profil::nouveau();
    let projets = p.bac.dossier("Projets");
    p.f(r"Projets\outil\Cargo.toml", 10);
    p.f(r"Projets\outil\target\x", 100);
    // Sous le profil, mais exclu : un build dormant et un cache npm.
    let vieux = r"Utilisateur\Archives\ancien";
    vieillir(&p.f(&format!(r"{vieux}\Cargo.toml"), 10), 400);
    p.f(&format!(r"{vieux}\target\debug\app.exe"), 100);
    p.f(r"Utilisateur\www\actif\Cargo.toml", 10);
    p.f(r"Utilisateur\www\actif\target\x", 100);
    p.f(r"Utilisateur\AppData\Local\npm-cache\_cacache\index-v5\a", 100);
    let c = p.catalogue();
    let env = p.env.clone();
    let env = move |n: &str| env.get(n).cloned();
    let regle = |id: &str| c.regle(id).unwrap();

    // Sans réglages : le dossier hors profil n'est pas vu, l'archive l'est.
    assert_eq!(libelles(&c.emplacements(regle("rust-target"), &env)), ["actif", "ancien"]);

    let perimetre = Perimetre {
        projets: vec![projets.clone(), p.bac.dossier(r"Utilisateur\www")],
        exclus: vec![p.bac.chemin(r"Utilisateur\Archives"), p.bac.chemin(r"Utilisateur\AppData\Local\npm-cache")],
        ..Perimetre::default()
    };
    let cibles = c.emplacements_dans(regle("rust-target"), &env, &perimetre);
    assert_eq!(libelles(&cibles), ["actif", "outil"], "projets ajoutés, sans l'exclu ni doublon");
    assert!(c.emplacements_dans(regle("npm"), &env, &perimetre).is_empty(), "cache exclu");
    assert!(!c.emplacements(regle("npm"), &env).is_empty(), "sans exclusion, le cache est vu");
    // Un exclu à l'intérieur d'un emplacement l'écarte entier.
    let dedans = Perimetre {
        projets: Vec::new(),
        exclus: vec![p.bac.chemin(r"Utilisateur\AppData\Local\npm-cache\_cacache\index-v5")],
        ..Perimetre::default()
    };
    assert!(c.emplacements_dans(regle("npm"), &env, &dedans).is_empty());
}

#[test]
fn ollama_modele_par_modele_couches_partagees_gardees() {
    let p = Profil::nouveau();
    let racine = r"Utilisateur\.ollama\models";
    let (a, b, partagee, orpheline) = ("a".repeat(64), "b".repeat(64), "c".repeat(64), "d".repeat(64));
    let manifeste = |couches: &[&String]| {
        let l: Vec<String> = couches.iter().map(|c| format!(r#"{{"digest":"sha256:{c}"}}"#)).collect();
        format!(r#"{{"config":{{"digest":"sha256:{}"}},"layers":[{}]}}"#, couches[0], l.join(","))
    };
    p.bac.fichier(
        &format!(r"{racine}\manifests\registry.ollama.ai\library\alpha\latest"),
        manifeste(&[&a, &partagee]).as_bytes(),
    );
    p.bac.fichier(
        &format!(r"{racine}\manifests\registry.ollama.ai\library\beta\7b"),
        manifeste(&[&b, &partagee]).as_bytes(),
    );
    for (couche, taille) in [(&a, 1000), (&b, 2000), (&partagee, 5000), (&orpheline, 300)] {
        p.f(&format!(r"{racine}\blobs\sha256-{couche}"), taille);
    }
    let c = p.catalogue();
    let liste = p.emplacements(&c, "ollama");
    assert_eq!(
        libelles(&liste),
        ["Couches partagées par plusieurs modèles", "Couches qu’aucun modèle n’utilise", "alpha:latest", "beta:7b"]
    );
    let alpha = liste.iter().find(|e| e.libelle.as_deref() == Some("alpha:latest")).unwrap();
    assert_eq!(alpha.methode, Methode::Fichiers);
    assert_eq!(alpha.fichiers.len(), 2, "manifeste et couche propre");
    let partagees = liste.iter().find(|e| e.libelle.as_deref().unwrap().starts_with("Couches partagées")).unwrap();
    assert!(partagees.information, "jamais proposées");

    // L'aperçu d'alpha ne contient jamais la couche partagée par beta.
    let ap = apercu::preparer(alpha, &[], &p.interdits).unwrap();
    assert_eq!(ap.elements.len(), 2);
    assert!(ap.elements.iter().all(|e| !e.chemin.to_string_lossy().contains(&partagee)));
    // Chaque octet compté une fois : la somme des emplacements égale le dossier des couches et manifestes.
    let somme: u64 = liste.iter().map(|e| mesurer_emplacement_rapide(e, &[]).taille).sum();
    assert_eq!(somme, mesurer_rapide(&p.bac.chemin(racine)).taille);
}

#[test]
fn jeux_lus_dans_les_lanceurs_jamais_proposes() {
    let p = Profil::nouveau();
    let steam = p.bac.dossier("Steam");
    let autre = p.bac.dossier("Bibliotheque");
    let vdf = format!(
        "\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
        chemins_sans_prefixe(&autre).display().to_string().replace('\\', "\\\\")
    );
    p.bac.fichier(r"Steam\steamapps\libraryfolders.vdf", vdf.as_bytes());
    p.bac.fichier(
        r"Steam\steamapps\appmanifest_570.acf",
        b"\"AppState\"\n{\n\t\"appid\"\t\t\"570\"\n\t\"name\"\t\t\"Jeu A\"\n\t\"installdir\"\t\t\"jeu a\"\n\t\"LastPlayed\"\t\t\"1700000000\"\n}\n",
    );
    p.f(r"Steam\steamapps\common\jeu a\jeu.exe", 1000);
    p.bac.fichier(
        r"Bibliotheque\steamapps\appmanifest_10.acf",
        b"\"AppState\"\n{\n\t\"appid\"\t\t\"10\"\n\t\"name\"\t\t\"Jeu B\"\n\t\"installdir\"\t\t\"jeu b\"\n}\n",
    );
    p.f(r"Bibliotheque\steamapps\common\jeu b\jeu.exe", 1000);
    p.bac.fichier(
        r"ProgramData\Epic\EpicGamesLauncher\Data\Manifests\x.item",
        format!(
            r#"{{"DisplayName":"Jeu C","InstallLocation":"{}"}}"#,
            chemins_sans_prefixe(&p.bac.dossier("Epic\\JeuC")).display().to_string().replace('\\', "\\\\")
        )
        .as_bytes(),
    );
    let p = p.avec("STEAM_PATH", chemins_sans_prefixe(&steam).display().to_string());
    let c = p.catalogue();
    let jeux = p.emplacements(&c, "steam");
    assert_eq!(libelles(&jeux), ["Jeu A", "Jeu B"]);
    let a = jeux.iter().find(|e| e.libelle.as_deref() == Some("Jeu A")).unwrap();
    assert_eq!(a.lien.as_deref(), Some("steam://uninstall/570"));
    assert_eq!(a.date, Some(1_700_000_000));
    assert_eq!(libelles(&p.emplacements(&c, "epic")), ["Jeu C"]);
    for regle in c.regles.iter().filter(|r| r.famille == clean_core::catalogue::Famille::Jeux) {
        if regle.methode == Methode::Dossier || regle.source.is_some() {
            assert_eq!(regle.niveau, Niveau::Information, "{} : un jeu se désinstalle par son lanceur", regle.id);
        }
    }
}

#[test]
fn un_jeu_propose_au_retrait_est_refuse() {
    let texte = "id = \"jeu\"\nfamille = \"jeux\"\nnom = \"J\"\nniveau = \"se-recree\"\nconsequence = \"x\"\nmethode = \"dossier\"\nsource = \"steam\"\nemplacements = [\"%TEMP%\\\\x\"]";
    let erreur = Catalogue::charger(&[("jeu.toml", texte)], &Interdits::du_systeme(), &|_| None).unwrap_err();
    assert!(erreur.message.contains("lanceur"), "{}", erreur.message);
    let texte = "id = \"lien\"\nfamille = \"dev\"\nnom = \"L\"\nniveau = \"information\"\nconsequence = \"x\"\nmethode = \"contenu\"\nemplacements = [\"%TEMP%\\\\x\"]\nlien = \"https://exemple.org\"";
    assert!(Catalogue::charger(&[("lien.toml", texte)], &Interdits::du_systeme(), &|_| None).is_err());
}

#[test]
fn anciennes_versions_et_chaines_rustup() {
    let p = Profil::nouveau();
    for version in ["PhpStorm2025.2", "PhpStorm2025.3", "PhpStorm2026.3"] {
        p.f(&format!(r"Utilisateur\AppData\Local\JetBrains\{version}\caches\x"), 1000);
        p.f(&format!(r"Utilisateur\AppData\Local\JetBrains\{version}\index\y"), 500);
        p.f(&format!(r"Utilisateur\AppData\Local\JetBrains\{version}\log\z"), 50);
    }
    p.f(r"Utilisateur\AppData\Local\JetBrains\Toolbox\x", 10);
    p.f(r"Utilisateur\.vscode\extensions\editeur.ext-1.2.0\x", 10);
    p.f(r"Utilisateur\.vscode\extensions\editeur.ext-1.10.0\x", 10);
    p.f(r"Utilisateur\.vscode\extensions\autre.ext-0.1.0-win32-x64\x", 10);
    p.bac.fichier(r"Utilisateur\.rustup\settings.toml", b"default_toolchain = \"stable\"\n");
    for chaine in ["stable-x86_64-pc-windows-msvc", "nightly-x86_64-pc-windows-msvc", "1.80.0-x86_64-pc-windows-msvc"] {
        p.f(&format!(r"Utilisateur\.rustup\toolchains\{chaine}\bin\rustc.exe"), 100);
    }
    let c = p.catalogue();
    let anciennes = p.emplacements(&c, "jetbrains-anciennes");
    assert_eq!(libelles(&anciennes), ["PhpStorm2025.2", "PhpStorm2025.3"]);
    assert_eq!(libelles(&p.emplacements(&c, "vscode-extensions-anciennes")), ["editeur.ext-1.2.0"]);
    assert_eq!(
        libelles(&p.emplacements(&c, "rustup")),
        ["1.80.0-x86_64-pc-windows-msvc", "nightly-x86_64-pc-windows-msvc"]
    );

    // Les caches de la version courante seulement : ceux des anciennes sont déjà dans leur règle.
    let caches = p.emplacements(&c, "jetbrains-caches");
    assert_eq!(caches.len(), 2, "{caches:?}");
    let somme: u64 = caches.iter().chain(&anciennes).map(|e| mesurer_emplacement_rapide(e, &[]).taille).sum();
    let attendu: u64 = ["PhpStorm2025.2", "PhpStorm2025.3"]
        .iter()
        .map(|v| mesurer_rapide(&p.bac.chemin(&format!(r"Utilisateur\AppData\Local\JetBrains\{v}"))).taille)
        .sum::<u64>()
        + mesurer_rapide(&p.bac.chemin(r"Utilisateur\AppData\Local\JetBrains\PhpStorm2026.3\caches")).taille
        + mesurer_rapide(&p.bac.chemin(r"Utilisateur\AppData\Local\JetBrains\PhpStorm2026.3\index")).taille;
    assert_eq!(somme, attendu, "chaque octet compté une fois");
}

#[test]
fn anciennes_versions_de_la_spec_021() {
    let p = Profil::nouveau();
    // Squirrel : seulement à côté d'Update.exe, jamais la plus récente.
    p.f(r"Utilisateur\AppData\Local\Appli\Update.exe", 10);
    for version in ["app-1.0.0", "app-1.2.0", "app-1.10.0"] {
        p.f(&format!(r"Utilisateur\AppData\Local\Appli\{version}\Appli.exe"), 100);
    }
    p.f(r"Utilisateur\AppData\Local\Appli\packages\Appli-1.10.0-full.nupkg", 10);
    p.f(r"Utilisateur\AppData\Local\SansSquirrel\app-1.0.0\x.exe", 100);
    p.f(r"Utilisateur\AppData\Local\SansSquirrel\app-2.0.0\x.exe", 100);
    // LM Studio : la plus récente de chaque moteur et celle choisie restent ; vendor jamais.
    let moteurs = r"Utilisateur\.lmstudio\extensions\backends";
    for moteur in ["moteur-a-1.0.0", "moteur-a-2.0.0", "moteur-a-3.0.0", "moteur-b-1.0.0", "moteur-b-2.0.0"] {
        p.f(&format!(r"{moteurs}\{moteur}\moteur.dll"), 100);
    }
    p.f(&format!(r"{moteurs}\vendor\commun.dll"), 100);
    let preferences = r"Utilisateur\.lmstudio\.internal\backend-preferences-v2.json";
    p.bac.fichier(preferences, br#"{"formatDefaults":{"gguf":"moteur-a"},"versions":{"moteur-a":"2.0.0"}}"#);
    // JetBrains : les réglages des anciennes versions, dans le profil itinérant.
    for version in ["WebStorm2025.1", "WebStorm2026.2"] {
        p.f(&format!(r"Utilisateur\AppData\Roaming\JetBrains\{version}\options\ui.xml"), 10);
    }
    p.f(r"Utilisateur\AppData\Roaming\JetBrains\consentOptions\accepted", 10);
    // Extensions : celle que cite extensions.json reste, même plus ancienne.
    p.f(r"Utilisateur\.cursor\extensions\editeur.ext-1.0.0\x", 10);
    p.f(r"Utilisateur\.cursor\extensions\editeur.ext-2.0.0\x", 10);
    p.f(r"Utilisateur\.cursor\extensions\autre.ext-0.1.0\x", 10);
    p.f(r"Utilisateur\.cursor\extensions\autre.ext-0.2.0\x", 10);
    p.bac.fichier(r"Utilisateur\.cursor\extensions\extensions.json", br#"[{"relativeLocation":"editeur.ext-1.0.0"}]"#);
    // Gradle : les anciennes distributions.
    p.f(r"Utilisateur\.gradle\wrapper\dists\gradle-8.5-bin\a\gradle.zip", 100);
    p.f(r"Utilisateur\.gradle\wrapper\dists\gradle-8.10-all\b\gradle.zip", 100);
    // nvm : la version active (cible du lien « path ») reste.
    for version in ["v18.20.4", "v20.11.0", "v22.1.0"] {
        p.f(&format!(r"Utilisateur\AppData\Roaming\nvm\{version}\node.exe"), 100);
    }
    p.f(r"Utilisateur\AppData\Roaming\nvm\nodejs-autre\x", 10);
    let lien = p.bac.chemin("nodejs");
    jonction(&lien, &p.bac.chemin(r"Utilisateur\AppData\Roaming\nvm\v20.11.0"));
    let settings = format!(
        "root: {}\r\npath: {}\r\n",
        chemins_sans_prefixe(&p.bac.chemin(r"Utilisateur\AppData\Roaming\nvm")).display(),
        chemins_sans_prefixe(&lien).display()
    );
    p.bac.fichier(r"Utilisateur\AppData\Roaming\nvm\settings.txt", settings.as_bytes());

    let c = p.catalogue();
    assert_eq!(libelles(&p.emplacements(&c, "squirrel-anciennes")), [r"Appli\app-1.0.0", r"Appli\app-1.2.0"]);
    assert_eq!(libelles(&p.emplacements(&c, "lm-studio-moteurs")), ["moteur-a-1.0.0", "moteur-b-1.0.0"]);
    assert_eq!(libelles(&p.emplacements(&c, "jetbrains-reglages-anciens")), ["WebStorm2025.1"]);
    assert_eq!(libelles(&p.emplacements(&c, "vscode-extensions-anciennes")), ["autre.ext-0.1.0", "editeur.ext-2.0.0"]);
    assert_eq!(libelles(&p.emplacements(&c, "gradle-anciennes")), ["gradle-8.5-bin"]);
    assert_eq!(libelles(&p.emplacements(&c, "nvm-anciennes")), ["Node.js 18.20.4", "Node.js 22.1.0"]);
    for id in
        ["squirrel-anciennes", "lm-studio-moteurs", "jetbrains-reglages-anciens", "gradle-anciennes", "nvm-anciennes"]
    {
        assert!(p.emplacements(&c, id).iter().all(|e| e.methode == Methode::Dossier), "{id}");
    }

    // Préférences de LM Studio illisibles : rien n'est proposé.
    p.bac.fichier(preferences, b"{ pas du json");
    assert!(p.emplacements(&p.catalogue(), "lm-studio-moteurs").is_empty());
    // Sans version active connue de nvm : rien.
    p.bac.fichier(r"Utilisateur\AppData\Roaming\nvm\settings.txt", b"arch: 64\r\n");
    assert!(p.emplacements(&p.catalogue(), "nvm-anciennes").is_empty());
}

#[test]
fn une_regle_dediee_prend_le_pas_sur_la_generique() {
    let p = Profil::nouveau();
    let opera = r"Utilisateur\AppData\Local\Opera Software\Opera Stable";
    p.f(&format!(r"{opera}\Local State"), 10);
    p.f(&format!(r"{opera}\Cache\data"), 1000);
    let c = p.catalogue();
    assert!(p.emplacements(&c, "caches-applis").is_empty(), "Opera a sa propre règle");
    assert_eq!(noms(&p.emplacements(&c, "opera")), ["Cache"]);
}

#[test]
fn navigateurs_profil_par_profil() {
    let p = Profil::nouveau();
    let racine = r"Utilisateur\AppData\Local\Google\Chrome\User Data";
    for profil in ["Default", "Profile 1"] {
        p.f(&format!(r"{racine}\{profil}\Cache\Cache_Data\x"), 100);
        p.f(&format!(r"{racine}\{profil}\Login Data"), 100);
        p.f(&format!(r"{racine}\{profil}\Local Storage\x"), 100);
    }
    p.f(&format!(r"{racine}\ShaderCache\x"), 100);
    let c = p.catalogue();
    let liste = p.emplacements(&c, "chrome");
    assert_eq!(libelles(&liste), ["", "Default", "Profile 1"]);
    assert!(liste.iter().all(|e| !e.chemin.to_string_lossy().contains("Local Storage")));
}

#[test]
fn emplacements_configures_suivis() {
    let p = Profil::nouveau();
    let ailleurs = p.bac.dossier(r"D\cache-npm");
    p.f(r"D\cache-npm\_cacache\x", 100);
    let p = p.avec("NPMRC_CACHE", chemins_sans_prefixe(&ailleurs).display().to_string());
    let c = p.catalogue();
    let npm = p.emplacements(&c, "npm");
    assert_eq!(npm.len(), 1);
    assert!(npm[0].chemin.ends_with(r"D\cache-npm"));
}

#[test]
fn copies_de_travail_anciennes_et_vidages_memoire() {
    let p = Profil::nouveau();
    let arbres = r"Utilisateur\www\depot\.claude\worktrees";
    let vieux = p.f(&format!(r"{arbres}\tache-vieille\README.md"), 100);
    vieillir(&vieux, 60);
    p.f(&format!(r"{arbres}\tache-recente\README.md"), 100);
    p.f(r"Utilisateur\AppData\Local\appli.exe.1234.dmp", 500);
    p.f(r"Utilisateur\AppData\Local\CrashDumps\autre.dmp", 500);
    p.f(r"Utilisateur\AppData\Local\CrashDumps\notes.txt", 5);
    let c = p.catalogue();
    assert_eq!(libelles(&p.emplacements(&c, "claude-worktrees")), ["tache-vieille"]);
    let vidages = p.emplacements(&c, "vidages-memoire");
    assert_eq!(libelles(&vidages), ["appli.exe.1234.dmp", "autre.dmp"]);
    // Le dossier LocalAppData lui-même n'est jamais déplacé : seul le fichier part.
    let racine = vidages.iter().find(|e| e.libelle.as_deref() == Some("appli.exe.1234.dmp")).unwrap();
    let ap = apercu::preparer(racine, &[], &p.interdits).unwrap();
    assert_eq!(ap.elements.len(), 1);
    assert!(!ap.elements[0].dossier);
}

#[test]
fn aucune_regle_dediee_n_en_chevauche_une_autre() {
    // Sur un faux profil où chaque emplacement fixe existe, aucun n'est dans un autre (hors
    // exclusions déclarées) : la somme des règles ne compte rien deux fois.
    let p = Profil::nouveau();
    let c = p.catalogue();
    let env = p.env.clone();
    let lire = move |n: &str| env.get(n).cloned();
    for regle in &c.regles {
        for modele in &regle.emplacements {
            if let Some(chemin) = clean_core::catalogue::developper(modele, &lire)
                && !modele.contains('*')
                && chemin.starts_with(&p.bac.racine)
            {
                fs::create_dir_all(&chemin).ok();
            }
        }
    }
    let mut tous: Vec<(String, String)> = Vec::new();
    for regle in c.regles.iter().filter(|r| !r.generique && r.recherche.is_none()) {
        for e in c.emplacements(regle, &lire) {
            tous.push((regle.id.clone(), clean_core::chemins::normaliser(&e.chemin)));
        }
    }
    for (id_a, a) in &tous {
        for (id_b, b) in &tous {
            if id_a == id_b {
                continue;
            }
            let dedans = b.starts_with(a.as_str()) && b.as_bytes().get(a.len()) == Some(&b'\\');
            let exclu = c.regle(id_a).unwrap().exclure.iter().any(|x| b.ends_with(&x.to_lowercase()));
            assert!(!dedans || exclu, "{id_b} ({b}) est dans {id_a} ({a})");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Spec 035 : conversations des IA, installateurs, Playwright, WSL et système
// ---------------------------------------------------------------------------------------------

fn avec_conservation(jours: Option<u32>) -> Perimetre {
    Perimetre { conversations_jours: jours, ..Perimetre::default() }
}

#[test]
fn conversations_de_claude_code_selon_la_conservation() {
    let p = Profil::nouveau();
    let projet = r"Utilisateur\.claude\projects\C--www-projet";
    vieillir(&p.f(&format!(r"{projet}\vieille.jsonl"), 100), 45);
    vieillir(&p.f(&format!(r"{projet}\semaine.jsonl"), 100), 8);
    p.f(&format!(r"{projet}\aujourd-hui.jsonl"), 100);
    // La mémoire du projet et les autres fichiers ne partent jamais.
    vieillir(&p.f(&format!(r"{projet}\memory\MEMORY.md"), 10), 90);
    vieillir(&p.f(&format!(r"{projet}\notes.txt"), 10), 90);
    let c = p.catalogue();
    let env = p.env.clone();
    let env = move |n: &str| env.get(n).cloned();
    let regle = c.regle("claude-conversations").unwrap();
    assert_eq!(regle.niveau, Niveau::AVerifier, "jamais coché d'office");
    let par_defaut = c.emplacements(regle, &env);
    assert_eq!(libelles(&par_defaut), ["vieille.jsonl"], "30 jours par défaut");
    assert!(par_defaut.iter().all(|e| e.methode == Methode::Fichiers));
    let semaine = c.emplacements_dans(regle, &env, &avec_conservation(Some(7)));
    assert_eq!(libelles(&semaine), ["semaine.jsonl", "vieille.jsonl"]);
    // Jamais une conversation du jour, même au plus court.
    let jour = c.emplacements_dans(regle, &env, &avec_conservation(Some(1)));
    assert!(!libelles(&jour).contains(&"aujourd-hui.jsonl".to_string()));
    // « Toujours » : rien n'est proposé.
    assert!(c.emplacements_dans(regle, &env, &avec_conservation(Some(0))).is_empty());
}

#[test]
fn conversations_de_codex_rangees_par_date_et_archivees() {
    let p = Profil::nouveau();
    vieillir(&p.f(r"Utilisateur\.codex\sessions\2026\09\01\rollout-a.jsonl", 100), 90);
    p.f(r"Utilisateur\.codex\sessions\2026\12\08\rollout-b.jsonl", 100);
    vieillir(&p.f(r"Utilisateur\.codex\archived_sessions\rollout-c.jsonl.zst", 100), 60);
    vieillir(&p.f(r"Utilisateur\.codex\auth.json", 10), 90);
    let c = p.catalogue();
    assert_eq!(libelles(&p.emplacements(&c, "codex-conversations")), ["rollout-a.jsonl", "rollout-c.jsonl.zst"]);
    // Même dossier par CODEX_HOME : rien n'est compté deux fois.
    let codex = chemins_sans_prefixe(&p.bac.chemin(r"Utilisateur\.codex")).display().to_string();
    let p = p.avec("CODEX_HOME", codex);
    let c = p.catalogue();
    assert_eq!(p.emplacements(&c, "codex-conversations").len(), 2);
}

#[test]
fn espaces_de_travail_temporaires_de_claude() {
    let p = Profil::nouveau();
    let racine = r"Utilisateur\AppData\Roaming\Claude\scratch-workspaces\compte\organisation";
    vieillir(&p.f(&format!(r"{racine}\scratch-2026-09-01-abc\rapport.md"), 100), 60);
    p.f(&format!(r"{racine}\scratch-2026-12-08-def\rapport.md"), 100);
    vieillir(&p.f(&format!(r"{racine}\autre\x.md"), 100), 60);
    let c = p.catalogue();
    assert_eq!(libelles(&p.emplacements(&c, "claude-scratch")), ["scratch-2026-09-01-abc"]);
}

#[test]
fn installateurs_anciens_de_telechargements_seulement() {
    let p = Profil::nouveau();
    let dl = p.bac.dossier(r"Utilisateur\Downloads");
    let p = p.avec("TELECHARGEMENTS", chemins_sans_prefixe(&dl).display().to_string());
    vieillir(&p.f(r"Utilisateur\Downloads\vieux-setup.exe", 100), 120);
    vieillir(&p.f(r"Utilisateur\Downloads\Outil.MSI", 100), 120);
    p.f(r"Utilisateur\Downloads\recent-setup.exe", 100);
    vieillir(&p.f(r"Utilisateur\Downloads\photos.zip", 100), 120);
    vieillir(&p.f(r"Utilisateur\Downloads\rangement\ancien.exe", 100), 120);
    let mut p = p;
    // Comme sur un vrai PC : le dossier Téléchargements lui-même est protégé.
    p.interdits.ajouter_exact(&dl);
    let c = p.catalogue();
    let trouves = p.emplacements(&c, "installateurs-telechargements");
    assert_eq!(libelles(&trouves), ["Outil.MSI", "vieux-setup.exe"]);
    for e in &trouves {
        let ap = apercu::preparer(e, &[], &p.interdits).unwrap();
        assert_eq!(ap.elements.len(), 1);
        assert!(!ap.elements[0].dossier, "un fichier, jamais le dossier Téléchargements");
    }
}

#[test]
fn playwright_garde_la_revision_la_plus_recente() {
    let p = Profil::nouveau();
    let pw = r"Utilisateur\AppData\Local\ms-playwright";
    for nom in ["chromium-1200", "chromium-1255", "chromium_headless_shell-1255", "firefox-1490", "winldd-1007"] {
        p.f(&format!(r"{pw}\{nom}\x"), 100);
    }
    p.f(&format!(r"{pw}\.links\y"), 10);
    let c = p.catalogue();
    assert_eq!(
        libelles(&p.emplacements(&c, "playwright")),
        ["chromium-1255", "chromium_headless_shell-1255", "firefox-1490", "winldd-1007"]
    );
    assert_eq!(libelles(&p.emplacements(&c, "playwright-anciennes")), ["chromium-1200"]);
}

#[test]
fn distributions_wsl_montrees_avec_les_commandes() {
    let p = Profil::nouveau();
    let base = p.bac.dossier(r"Utilisateur\WSL\Ubuntu");
    p.f(r"Utilisateur\WSL\Ubuntu\ext4.vhdx", 1000);
    let guid = "{12345678-1234-1234-1234-123456789abc}";
    let lxss = format!("{guid}|Ubuntu|{}|", chemins_sans_prefixe(&base).display());
    let p = p.avec("CLEAN_ESSAI_LXSS", lxss);
    let c = p.catalogue();
    assert_eq!(c.regle("wsl-distributions").unwrap().niveau, Niveau::Information);
    let trouves = p.emplacements(&c, "wsl-distributions");
    assert_eq!(libelles(&trouves), ["Ubuntu"]);
    assert!(trouves[0].utilise_le.is_some());
    assert_eq!(trouves[0].commandes.len(), 2);
    assert!(trouves[0].commandes[0].starts_with("wsl --export Ubuntu "));
    assert_eq!(trouves[0].commandes[1], "wsl --unregister Ubuntu");
}

#[test]
fn windows_old_et_vidages_du_systeme_en_information() {
    let p = Profil::nouveau();
    let racine = chemins_sans_prefixe(&p.bac.dossier("Systeme")).display().to_string();
    let windows = chemins_sans_prefixe(&p.bac.dossier(r"Systeme\Windows")).display().to_string();
    let p = p.avec("SystemDrive", racine).avec("SystemRoot", windows);
    p.f(r"Systeme\Windows.old\Windows\x", 100);
    p.f(r"Systeme\Windows\MEMORY.DMP", 100);
    p.f(r"Systeme\Windows\Minidump\120826-01.dmp", 100);
    p.f(r"Systeme\Windows\notepad.exe", 100);
    let c = p.catalogue();
    for id in ["windows-old", "vidages-systeme"] {
        let r = c.regle(id).unwrap();
        assert_eq!(r.niveau, Niveau::Information, "{id}");
        assert_eq!(r.lien.as_deref(), Some("ms-settings:storagesense"));
    }
    assert_eq!(noms(&p.emplacements(&c, "windows-old")), ["Windows.old"]);
    let vidages = p.emplacements(&c, "vidages-systeme");
    assert_eq!(libelles(&vidages), ["Petits vidages (Minidump)", "Vidage complet (MEMORY.DMP)"]);
}
