//! Catalogue : chargement, validation, et chaque règle sur une arborescence factice.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod commun;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use clean_core::catalogue::{self, Catalogue, INTEGRE, Methode, Niveau};
use clean_core::chemins::Interdits;
use commun::*;

/// Un faux profil complet dans le bac à sable, et l'environnement qui pointe dessus.
struct FauxProfil {
    bac: BacASable,
    env: HashMap<String, String>,
}

impl FauxProfil {
    fn nouveau() -> FauxProfil {
        let bac = BacASable::nouveau("profil");
        let profil = bac.dossier("Utilisateur");
        let local = bac.dossier(r"Utilisateur\AppData\Local");
        let temp = bac.dossier(r"Utilisateur\AppData\Local\Temp");
        let sans = |p: PathBuf| chemins_sans_prefixe(&p).display().to_string();
        let env = HashMap::from([
            ("USERPROFILE".to_string(), sans(profil)),
            ("LOCALAPPDATA".to_string(), sans(local)),
            ("TEMP".to_string(), sans(temp)),
        ]);
        FauxProfil { bac, env }
    }

    fn lire(&self, nom: &str) -> Option<String> {
        self.env.get(nom).cloned()
    }

    fn emplacements(&self, catalogue: &Catalogue, id: &str) -> Vec<PathBuf> {
        let regle = catalogue.regle(id).unwrap();
        catalogue::resoudre(regle, &|n| self.lire(n)).into_iter().map(|e| e.chemin).collect()
    }
}

fn charger(fichiers: &[(&str, &str)]) -> Result<Catalogue, catalogue::ErreurCatalogue> {
    Catalogue::charger(fichiers, &Interdits::du_systeme(), &catalogue::environnement_reel)
}

#[test]
fn le_catalogue_integre_est_valide() {
    let catalogue = Catalogue::integre(&Interdits::du_systeme()).unwrap();
    assert_eq!(catalogue.regles.len(), INTEGRE.len());
    for regle in &catalogue.regles {
        assert!(!regle.consequence.is_empty());
        // Spec 028 : chaque règle dit ce que c'est, en une phrase.
        let explication = regle.explication.as_deref().unwrap_or_default();
        assert!(explication.ends_with('.') && explication.len() > 20, "{} : explication manquante", regle.id);
    }
}

#[test]
fn chaque_fichier_du_catalogue_est_integre() {
    let dossier = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalogue");
    let mut fichiers: Vec<String> = fs::read_dir(dossier)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".toml"))
        .collect();
    fichiers.sort();
    let integres: Vec<String> = INTEGRE.iter().map(|(n, _)| (*n).to_string()).collect();
    assert_eq!(fichiers, integres, "catalogue/ et INTEGRE doivent lister les mêmes fichiers");
}

const BASE: &str = r#"
famille = "dev"
nom = "Essai"
niveau = "se-recree"
consequence = "Rien."
methode = "contenu"
"#;

fn regle(id: &str, suite: &str) -> (String, String) {
    (format!("{id}.toml"), format!("id = \"{id}\"\n{BASE}\n{suite}"))
}

fn refusee(id: &str, suite: &str) -> String {
    let (nom, texte) = regle(id, suite);
    let erreur = charger(&[(&nom, &texte)]).expect_err("la règle aurait dû être refusée");
    assert_eq!(erreur.fichier, nom, "l’erreur doit nommer le fichier");
    erreur.message
}

#[test]
fn regles_invalides_refusees_avec_le_nom_du_fichier() {
    refusee("drive", r#"emplacements = ["%LOCALAPPDATA%\\Google\\DriveFS"]"#);
    refusee("drive-dedans", r#"emplacements = ["%LOCALAPPDATA%\\Google\\DriveFS\\content_cache"]"#);
    refusee("onedrive", r#"emplacements = ["%USERPROFILE%\\OneDrive\\cache"]"#);
    refusee("windows", r#"emplacements = ["%SystemRoot%\\Temp"]"#);
    refusee("progfiles", r#"emplacements = ["C:\\Program Files\\App\\cache"]"#);
    refusee("profil", r#"emplacements = ["%USERPROFILE%"]"#);
    refusee("appdata", r#"emplacements = ["%LOCALAPPDATA%"]"#);
    refusee("racine", r#"emplacements = ["C:\\"]"#);
    refusee("relatif", r#"emplacements = ["cache\\npm"]"#);
    refusee("vide", "");
    refusee("exclure", "emplacements = [\"%TEMP%\\\\x\"]\nexclure = [\"..\\\\..\"]");
    let message = refusee("champ-inconnu", "emplacements = [\"%TEMP%\\\\x\"]\nsupprimer_directement = true");
    assert!(message.contains("supprimer_directement"), "{message}");
    let (nom, texte) = regle("autre-nom", r#"emplacements = ["%TEMP%\\x"]"#);
    assert!(charger(&[(&nom.replace("autre-nom", "fichier"), &texte)]).is_err(), "id ≠ nom du fichier");
}

#[test]
fn synchronisation_en_information_seulement() {
    let texte = "id = \"sync\"\nfamille = \"sync\"\nnom = \"Drive\"\nniveau = \"se-recree\"\nconsequence = \"x\"\nmethode = \"contenu\"\nemplacements = [\"%TEMP%\\\\x\"]";
    assert!(charger(&[("sync.toml", texte)]).is_err());
}

#[test]
fn recherche_et_methode_coherentes() {
    refusee("fichiers", "methode = \"fichiers\"\nemplacements = [\"%TEMP%\\\\x\"]");
    refusee(
        "ancien-format",
        "[recherche]\nracines = [\"%USERPROFILE%\"]\nnom = \"target\"\nvoisin = \"Cargo.toml\"\nprofondeur = 4",
    );
    let texte = "id = \"r\"\nfamille = \"dev\"\nnom = \"R\"\nniveau = \"se-recree\"\nconsequence = \"x\"\nmethode = \"dossier\"\n[recherche]\nracines = [\"%USERPROFILE%\"]\nnoms = [\"..\\\\Windows\"]\nvoisins = [\"Cargo.toml\"]\nprofondeur = 4";
    assert!(charger(&[("r.toml", texte)]).is_err(), "un nom de recherche avec séparateur doit être refusé");
}

#[test]
fn identifiants_en_double_refuses() {
    let (nom, texte) = regle("double", r#"emplacements = ["%TEMP%\\x"]"#);
    assert!(charger(&[(&nom, &texte), (&nom, &texte)]).is_err());
}

#[test]
fn developper_les_variables() {
    let env = |n: &str| (n == "A").then(|| r"C:\a".to_string());
    assert_eq!(catalogue::developper(r"%A%\b", &env), Some(PathBuf::from(r"C:\a\b")));
    assert_eq!(catalogue::developper(r"%B%\b", &env), None);
    assert_eq!(catalogue::developper(r"%A", &env), None);
}

#[test]
fn chaque_regle_sur_un_faux_profil() {
    let profil = FauxProfil::nouveau();
    let b = &profil.bac;
    for (relatif, contenu) in [
        (r"Utilisateur\.cache\huggingface\hub\models--essai\blobs\x", &b"modele"[..]),
        (r"Utilisateur\AppData\Local\uv\cache\archive\x", b"uv"),
        (r"Utilisateur\AppData\Local\pip\cache\http\x", b"pip"),
        (r"Utilisateur\AppData\Local\npm-cache\_cacache\x", b"npm"),
        (r"Utilisateur\AppData\Local\npm-cache\_npx\abc\x.js", b"npx"),
        (r"Utilisateur\AppData\Local\pnpm\store\v10\x", b"pnpm"),
        (r"Utilisateur\.cargo\registry\cache\x", b"cargo"),
        (r"Utilisateur\AppData\Local\Temp\vieux.tmp", b"tmp"),
        (r"Utilisateur\AppData\Local\Temp\claude\tache\sortie.txt", b"claude"),
        (r"Utilisateur\AppData\Local\ms-playwright\chromium-1255\x", b"pw"),
        (r"Utilisateur\www\projet-rust\Cargo.toml", b"[package]"),
        (r"Utilisateur\www\projet-rust\target\debug\app.exe", b"exe"),
        (r"Utilisateur\www\sans-cargo\target\x", b"pas un build"),
        (r"Utilisateur\www\site\package.json", b"{}"),
        (r"Utilisateur\www\site\node_modules\paquet\index.js", b"js"),
        (r"Utilisateur\www\site\node_modules\paquet\node_modules\sous\index.js", b"js"),
        (r"Utilisateur\AppData\Local\outil\package.json", b"{}"),
        (r"Utilisateur\AppData\Local\outil\node_modules\x.js", b"ignore"),
        (r"Utilisateur\.cache\projet\Cargo.toml", b"[package]"),
        (r"Utilisateur\.cache\projet\target\x", b"ignore"),
    ] {
        b.fichier(relatif, contenu);
    }
    // Une jonction vers un projet ne doit pas être suivie par la recherche.
    jonction(&b.chemin(r"Utilisateur\lien-projets"), &b.chemin(r"Utilisateur\www"));

    let catalogue = Catalogue::charger(INTEGRE, &Interdits::du_systeme(), &|n| profil.lire(n)).unwrap();
    let un = |id: &str, attendu: &str| {
        let trouves = profil.emplacements(&catalogue, id);
        assert_eq!(trouves.len(), 1, "{id} : {trouves:?}");
        assert!(trouves[0].ends_with(attendu), "{id} : {:?} ne finit pas par {attendu}", trouves[0]);
    };
    un("huggingface", r"hub\models--essai");
    un("uv", r"uv\cache");
    un("pip", r"pip\cache");
    un("npm", "npm-cache");
    un("npx", r"npm-cache\_npx");
    un("pnpm", r"pnpm\store");
    un("cargo", r".cargo\registry");
    un("temp", "Temp");
    un("claude-code-temp", r"Temp\claude");
    un("playwright", r"ms-playwright\chromium-1255");
    un("rust-target", r"projet-rust\target");
    un("node-modules", r"site\node_modules");

    // « temp » ne compte pas « claude », qui a sa propre règle.
    assert_eq!(catalogue.regle("temp").unwrap().exclure, vec!["claude".to_string()]);
    // « npm » ne compte pas « _npx », qui a sa propre règle (des outils y tournent).
    assert_eq!(catalogue.regle("npm").unwrap().exclure, vec!["_npx".to_string()]);
    for regle in &catalogue.regles {
        if regle.famille == catalogue::Famille::Sync {
            assert_eq!(regle.niveau, Niveau::Information, "{}", regle.id);
        }
        if regle.recherche.as_ref().is_some_and(|r| r.projet) {
            assert_eq!(regle.methode, Methode::Dossier, "{}", regle.id);
        }
    }
}

#[test]
fn regle_absente_du_pc() {
    let profil = FauxProfil::nouveau();
    let catalogue = Catalogue::charger(INTEGRE, &Interdits::du_systeme(), &|n| profil.lire(n)).unwrap();
    assert!(profil.emplacements(&catalogue, "npm").is_empty());
    assert!(profil.emplacements(&catalogue, "rust-target").is_empty());
}

/// Spec 028 : les nouveaux caches sont vus, et jamais les données ni les clés à côté.
#[test]
fn nouveaux_caches_de_la_spec_028() {
    let mut profil = FauxProfil::nouveau();
    let b = &profil.bac;
    for relatif in [
        r"Utilisateur\AppData\Local\electron\Cache\electron-v1.zip",
        r"Utilisateur\AppData\Local\tauri\NSIS\makensis.exe",
        r"Utilisateur\.tauri\cle.key",
        r"Utilisateur\AppData\Roaming\Antigravity\CachedExtensionVSIXs\ext.vsix",
        r"Utilisateur\AppData\Roaming\Antigravity\User\settings.json",
        r"Utilisateur\AppData\Local\Packages\OpenAI.Exemple_abc\LocalCache\Roaming\Exemple\Cache\x",
        r"Utilisateur\AppData\Local\Packages\OpenAI.Exemple_abc\LocalCache\Roaming\Exemple\Local Storage\x",
        r"Utilisateur\Invoke\outputs\images\a.png",
        r"Utilisateur\Invoke\models\.download_cache\x",
        r"Utilisateur\Invoke\databases\invokeai.db",
        r"Utilisateur\.local\share\opencode\snapshot\x",
        r"Utilisateur\.local\share\opencode\opencode.db",
        r"Utilisateur\AppData\Roaming\Open Design\namespaces\stable\cache\x",
        r"Utilisateur\AppData\Roaming\Open Design\namespaces\stable\data\projects\p.json",
        r"Utilisateur\AppData\Local\Steam\htmlcache\x",
        r"Jeux\Steam\appcache\httpcache\x",
        r"Jeux\Steam\userdata\1\config.vdf",
        r"Utilisateur\AppData\Local\pnpm-cache\metadata\x",
        r"Utilisateur\AppData\Local\hermes\cache\images\a.png",
        r"Utilisateur\AppData\Local\hermes\logs\agent.log",
        r"Utilisateur\AppData\Local\hermes\sessions\s.json",
        r"Utilisateur\AppData\Local\hermes\state.db",
    ] {
        b.fichier(relatif, b"x");
    }
    let sans = |p: PathBuf| chemins_sans_prefixe(&p).display().to_string();
    let roaming = sans(b.dossier(r"Utilisateur\AppData\Roaming"));
    let invoke = sans(b.chemin(r"Utilisateur\Invoke"));
    let steam = sans(b.chemin(r"Jeux\Steam"));
    profil.env.insert("APPDATA".into(), roaming);
    profil.env.insert("INVOKE_RACINE".into(), invoke);
    profil.env.insert("STEAM_PATH".into(), steam);
    let catalogue = Catalogue::charger(INTEGRE, &Interdits::du_systeme(), &|n| profil.lire(n)).unwrap();
    let vus = |id: &str| profil.emplacements(&catalogue, id);
    let contient = |id: &str, fin: &str| {
        let liste = vus(id);
        assert!(liste.iter().any(|c| c.ends_with(fin)), "{id} devrait voir {fin} : {liste:?}");
    };
    contient("electron", r"electron\Cache");
    contient("tauri-outils", r"AppData\Local\tauri");
    contient("antigravity", r"Antigravity\CachedExtensionVSIXs");
    contient("openai-applis", r"Exemple\Cache");
    contient("invoke", r"models\.download_cache");
    contient("invoke-sorties", r"Invoke\outputs");
    contient("opencode", r"opencode\snapshot");
    contient("open-design", r"stable\cache");
    contient("steam-caches", r"Steam\htmlcache");
    contient("steam-caches", r"appcache\httpcache");
    contient("pnpm", "pnpm-cache");
    contient("hermes", r"hermes\logs");
    contient("hermes-medias", r"cache\images");
    let tout: Vec<String> =
        catalogue.regles.iter().flat_map(|r| vus(&r.id)).map(|c| c.display().to_string().to_lowercase()).collect();
    for jamais in [
        r"\.tauri",
        r"antigravity\user",
        "local storage",
        r"invoke\databases",
        "opencode.db",
        r"\data\projects",
        r"\userdata",
        r"hermes\sessions",
        r"hermes\state.db",
    ] {
        assert!(!tout.iter().any(|c| c.contains(jamais)), "{jamais} ne doit jamais être proposé");
    }
    assert_eq!(catalogue.regle("invoke-sorties").unwrap().niveau, Niveau::AVerifier);
}
