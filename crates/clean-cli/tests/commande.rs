//! Ligne de commande : sans `--oui`, rien ne bouge ; avec, tout passe par la corbeille et le journal.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use clean_cli::{Contexte, OK, REFUS, USAGE, lancer};
use clean_core::catalogue::{Catalogue, INTEGRE};
use clean_core::chemins::{self, Interdits};
use clean_core::corbeille::{Corbeille, EtatCorbeille, Garde, Issue, ResultatRecyclage};
use clean_core::journal::Journal;

static COMPTEUR: AtomicU64 = AtomicU64::new(0);

struct Bac(PathBuf);

impl Bac {
    fn nouveau(nom: &str) -> Bac {
        let n = COMPTEUR.fetch_add(1, Ordering::SeqCst);
        let racine = std::env::temp_dir().join("clean-essai").join(format!("cli-{nom}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&racine);
        fs::create_dir_all(&racine).unwrap();
        Bac(fs::canonicalize(racine).unwrap())
    }
    fn fichier(&self, relatif: &str, contenu: &[u8]) {
        let chemin = self.0.join(relatif);
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(chemin, contenu).unwrap();
    }
    fn sans_prefixe(&self, relatif: &str) -> String {
        let texte = self.0.join(relatif).display().to_string();
        texte.strip_prefix(r"\\?\").unwrap_or(&texte).to_string()
    }
}

impl Drop for Bac {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn empreinte(dossier: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut carte = BTreeMap::new();
    let mut pile = vec![dossier.to_path_buf()];
    while let Some(courant) = pile.pop() {
        for entree in fs::read_dir(&courant).unwrap().flatten() {
            let chemin = entree.path();
            let relatif = chemin.strip_prefix(dossier).unwrap().display().to_string();
            if chemin.is_dir() {
                carte.insert(format!("{relatif}\\"), Vec::new());
                pile.push(chemin);
            } else {
                carte.insert(relatif, fs::read(&chemin).unwrap());
            }
        }
    }
    carte
}

struct CorbeilleFactice {
    bac: PathBuf,
    dossier: PathBuf,
    n: AtomicU64,
    /// (taille maximale, déjà dedans) ; `None` : la corbeille ne se lit pas.
    etat: Option<(u64, u64)>,
}

impl Corbeille for CorbeilleFactice {
    fn etat(&self, volume: &str) -> io::Result<EtatCorbeille> {
        let (max, occupee) = self.etat.ok_or_else(|| io::Error::other("illisible"))?;
        Ok(EtatCorbeille { volume: volume.into(), max, occupee, desactivee: false, max_par_defaut: false })
    }
    fn recycler(&self, chemins: &[PathBuf], garde: Garde) -> io::Result<Vec<ResultatRecyclage>> {
        Ok(chemins
            .iter()
            .map(|chemin| {
                assert!(
                    chemins::est_strictement_dans(chemin, &self.bac),
                    "BANC D’ESSAI : hors du bac ({})",
                    chemin.display()
                );
                let issue = if garde(chemin) {
                    let destination = self.dossier.join(format!("$R{}", self.n.fetch_add(1, Ordering::SeqCst)));
                    fs::rename(chemin, &destination).map(|_| Issue::Corbeille(destination)).unwrap_or(Issue::Echec(-1))
                } else {
                    Issue::Refuse
                };
                ResultatRecyclage { chemin: chemin.clone(), issue }
            })
            .collect())
    }
}

struct Monde {
    bac: Bac,
    env: HashMap<String, String>,
    corbeille: CorbeilleFactice,
    journal: PathBuf,
}

fn monde(nom: &str) -> Monde {
    let bac = Bac::nouveau(nom);
    bac.fichier(r"Utilisateur\AppData\Local\npm-cache\_cacache\index\a", &[1u8; 30_000]);
    bac.fichier(r"Utilisateur\AppData\Local\npm-cache\_logs\b.log", b"journal npm");
    bac.fichier(r"Utilisateur\AppData\Local\Temp\vieux.tmp", &[2u8; 10_000]);
    bac.fichier(r"Utilisateur\AppData\Local\Temp\claude\sortie.txt", &[3u8; 500_000]);
    fs::create_dir_all(bac.0.join("$corbeille")).unwrap();
    let env = HashMap::from([
        ("USERPROFILE".to_string(), bac.sans_prefixe("Utilisateur")),
        ("LOCALAPPDATA".to_string(), bac.sans_prefixe(r"Utilisateur\AppData\Local")),
        ("TEMP".to_string(), bac.sans_prefixe(r"Utilisateur\AppData\Local\Temp")),
    ]);
    let corbeille = CorbeilleFactice {
        bac: bac.0.clone(),
        dossier: bac.0.join("$corbeille"),
        n: AtomicU64::new(0),
        etat: Some((u64::MAX, 0)),
    };
    let journal = bac.0.join("journal").join("journal.jsonl");
    Monde { bac, env, corbeille, journal }
}

fn executer(monde: &Monde, args: &[&str]) -> (i32, String) {
    let env = |n: &str| monde.env.get(n).cloned();
    let interdits = Arc::new(Interdits::du_systeme());
    let catalogue = Catalogue::charger(INTEGRE, &interdits, &env).unwrap();
    let ctx = Contexte {
        env: &env,
        interdits,
        catalogue,
        corbeille: &monde.corbeille,
        journal: Some(Journal { chemin: monde.journal.clone() }),
    };
    let mut sortie = Vec::new();
    let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
    let code = lancer(&args, &ctx, &mut sortie);
    (code, String::from_utf8(sortie).unwrap())
}

/// Spec 042 : une cible entière laisse les projets en cours ; leur clé les vide un par un.
#[test]
fn une_cible_entiere_laisse_les_projets_en_cours() {
    let monde = monde("projets");
    for (nom, jours) in [("actif", 0u64), ("ancien", 200)] {
        monde.bac.fichier(&format!(r"Utilisateur\www\{nom}\dist\app.js"), &[1u8; 5000]);
        monde.bac.fichier(&format!(r"Utilisateur\www\{nom}\package.json"), b"{}");
        monde.bac.fichier(&format!(r"Utilisateur\www\{nom}\.gitignore"), b"dist\n");
        let date = std::time::SystemTime::now() - std::time::Duration::from_secs(jours * 86_400);
        for fichier in ["package.json", ".gitignore"] {
            let chemin = monde.bac.0.join(format!(r"Utilisateur\www\{nom}\{fichier}"));
            fs::OpenOptions::new().write(true).open(chemin).unwrap().set_modified(date).unwrap();
        }
    }
    let (code, texte) = executer(&monde, &["vider", "builds-js", "--oui"]);
    assert_eq!(code, OK, "{texte}");
    assert!(texte.contains("projet en cours, laissé en place"), "{texte}");
    assert!(monde.bac.0.join(r"Utilisateur\www\actif\dist").exists());
    assert!(!monde.bac.0.join(r"Utilisateur\www\ancien\dist").exists());
    let cle = texte.split("clean vider builds-js/").nth(1).unwrap().split_whitespace().next().unwrap().to_string();
    let (code, texte) = executer(&monde, &["vider", &format!("builds-js/{cle}"), "--oui"]);
    assert_eq!(code, OK, "{texte}");
    assert!(!monde.bac.0.join(r"Utilisateur\www\actif\dist").exists(), "sa clé le vide");
}

/// Spec 042 : le débordement et l'état illisible de la corbeille se disent avant l'envoi.
#[test]
fn la_corbeille_qui_deborde_se_dit_avant() {
    let mut monde = monde("deborde");
    monde.corbeille.etat = Some((100_000, 90_000));
    let (code, texte) = executer(&monde, &["vider", "npm"]);
    assert_eq!(code, OK);
    assert!(texte.contains("va déborder") && texte.contains("supprimera définitivement"), "{texte}");
    monde.corbeille.etat = None;
    let (_, texte) = executer(&monde, &["vider", "npm"]);
    assert!(texte.contains("n’a pas pu être lue"), "{texte}");
    let (code, _) = executer(&monde, &["vider", "npm", "--oui"]);
    assert_eq!(code, REFUS, "rien ne part sans corbeille lisible");
    assert!(monde.bac.0.join(r"Utilisateur\AppData\Local\npm-cache\_cacache").exists());
}

#[test]
fn sans_oui_rien_ne_bouge() {
    let monde = monde("essai");
    let cache = monde.bac.0.join(r"Utilisateur\AppData\Local\npm-cache");
    let avant = empreinte(&monde.bac.0);
    let (code, sortie) = executer(&monde, &["vider", "npm"]);
    assert_eq!(code, OK, "{sortie}");
    assert!(sortie.contains("Rien n’a été déplacé"), "{sortie}");
    assert!(sortie.contains("_cacache") && sortie.contains("_logs"), "l’aperçu doit lister chaque élément : {sortie}");
    assert_eq!(empreinte(&monde.bac.0), avant, "le mode essai a modifié le disque");
    assert!(cache.join("_cacache").exists());
    assert!(!monde.journal.exists(), "rien à journaliser sans action");
}

#[test]
fn avec_oui_tout_va_a_la_corbeille_et_au_journal() {
    let monde = monde("oui");
    let cache = monde.bac.0.join(r"Utilisateur\AppData\Local\npm-cache");
    let (code, sortie) = executer(&monde, &["vider", "npm", "--oui"]);
    assert_eq!(code, OK, "{sortie}");
    assert!(sortie.contains("Mis à la corbeille"), "{sortie}");
    assert!(cache.exists(), "le dossier du cache reste, seul son contenu part");
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 0);
    assert_eq!(fs::read_dir(&monde.corbeille.dossier).unwrap().count(), 2);
    let lignes = Journal { chemin: monde.journal.clone() }.lire().unwrap();
    assert_eq!(lignes.len(), 1);
    assert_eq!(lignes[0]["regle"], "npm");
    assert_eq!(lignes[0]["rapport"]["deplaces"].as_array().unwrap().len(), 2);
}

#[test]
fn cibles_et_commandes_inconnues() {
    let monde = monde("inconnu");
    let avant = empreinte(&monde.bac.0);
    assert_eq!(executer(&monde, &["vider", "windows"]).0, USAGE);
    assert_eq!(executer(&monde, &["vider", "npm", "--force"]).0, USAGE);
    assert_eq!(executer(&monde, &["supprimer", "npm"]).0, USAGE);
    assert_eq!(executer(&monde, &["vider"]).0, USAGE);
    assert_eq!(empreinte(&monde.bac.0), avant);
}

/// Un disque virtuel (spec 008) ne passe jamais par la corbeille, même avec --oui.
#[test]
fn un_disque_virtuel_ne_se_vide_pas() {
    let monde = monde("virtuel");
    for cible in ["wsl", "docker"] {
        let (code, sortie) = executer(&monde, &["vider", cible, "--oui"]);
        assert_eq!(code, REFUS, "{sortie}");
        assert!(sortie.contains("se compacte"), "{sortie}");
    }
}

#[test]
fn caches_en_json() {
    let monde = monde("json");
    let avant = empreinte(&monde.bac.0);
    let (code, sortie) = executer(&monde, &["caches", "--json"]);
    assert_eq!(code, OK);
    let lignes: serde_json::Value = serde_json::from_str(&sortie).unwrap();
    let npm = lignes.as_array().unwrap().iter().find(|l| l["id"] == "npm").unwrap();
    assert!(npm["taille"].as_u64().unwrap() >= 30_000, "{npm}");
    assert_eq!(empreinte(&monde.bac.0), avant, "mesurer ne modifie rien");
}

#[test]
fn programme_ouvert_bloque_l_action() {
    // cargo.exe tourne pendant ce test (cargo test) : la règle « cargo » doit refuser d'agir.
    let monde = monde("ouvert");
    monde.bac.fichier(r"Utilisateur\.cargo\registry\cache\x.crate", b"crate");
    let (code, sortie) = executer(&monde, &["vider", "cargo", "--oui"]);
    if sortie.contains("Programmes à fermer") {
        assert_eq!(code, REFUS, "{sortie}");
        assert!(monde.bac.0.join(r"Utilisateur\.cargo\registry\cache\x.crate").exists());
    } else {
        eprintln!("cargo.exe pas détecté (tests lancés autrement) : partie sautée");
    }
}

#[test]
fn temp_ne_compte_pas_claude_deux_fois() {
    let monde = monde("double");
    let (_, sortie) = executer(&monde, &["caches", "--json"]);
    let lignes: serde_json::Value = serde_json::from_str(&sortie).unwrap();
    let taille =
        |id: &str| lignes.as_array().unwrap().iter().find(|l| l["id"] == id).unwrap()["taille"].as_u64().unwrap();
    assert!(taille("claude-code-temp") >= 500_000);
    assert!(taille("temp") < 100_000, "Temp compte aussi le dossier claude : {}", taille("temp"));
}

#[test]
fn caches_au_fil_de_l_eau_affiche_chaque_regle_et_le_total() {
    let monde = monde("fil");
    let avant = empreinte(&monde.bac.0);
    let (code, sortie) = executer(&monde, &["caches"]);
    assert_eq!(code, OK);
    for id in ["npm", "temp", "claude-code-temp", "uv", "cargo"] {
        assert_eq!(sortie.lines().filter(|l| l.contains(&format!(" {id} "))).count(), 1, "{id} :\n{sortie}");
    }
    assert!(sortie.contains("\nTotal : "), "{sortie}");
    assert_eq!(empreinte(&monde.bac.0), avant, "mesurer ne modifie rien");
}

/// Un programme lancé pour le test, arrêté quoi qu'il arrive.
struct Lance(std::process::Child);

impl Drop for Lance {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn attendre_demarrage() {
    std::thread::sleep(std::time::Duration::from_millis(500));
}

#[test]
fn programme_lance_depuis_la_cible_bloque_l_action() {
    // L'exécutable lui-même est dans ce qui partirait (comme un navigateur de Playwright).
    let monde = monde("lance-image");
    let outil = monde.bac.0.join(r"Utilisateur\AppData\Local\npm-cache\_cacache\outil");
    fs::create_dir_all(&outil).unwrap();
    fs::copy(r"C:\Windows\System32\PING.EXE", outil.join("ping-essai.exe")).unwrap();
    let _programme = Lance(
        std::process::Command::new(outil.join("ping-essai.exe"))
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap(),
    );
    attendre_demarrage();
    let avant = empreinte(&monde.bac.0);
    let (code, sortie) = executer(&monde, &["vider", "npm", "--oui"]);
    assert_eq!(code, REFUS, "{sortie}");
    assert!(sortie.contains("ping-essai.exe"), "{sortie}");
    assert_eq!(empreinte(&monde.bac.0), avant, "rien ne doit bouger tant que le programme tourne");
}

#[test]
fn script_lance_depuis_la_cible_bloque_l_action() {
    // Seule la ligne de commande désigne la cible (comme `node …\_npx\…\index.js`).
    use std::os::windows::process::CommandExt;
    let monde = monde("lance-ligne");
    let script = monde.bac.sans_prefixe(r"Utilisateur\AppData\Local\npm-cache\_logs\b.log");
    let _programme = Lance(
        std::process::Command::new("cmd.exe")
            .raw_arg(format!(r#"/c ping -n 15 127.0.0.1 >nul & rem "{script}""#))
            .spawn()
            .unwrap(),
    );
    attendre_demarrage();
    let avant = empreinte(&monde.bac.0);
    let (code, sortie) = executer(&monde, &["vider", "npm", "--oui"]);
    assert_eq!(code, REFUS, "{sortie}");
    assert!(sortie.contains("cmd.exe"), "{sortie}");
    assert_eq!(empreinte(&monde.bac.0), avant);
}

#[test]
fn npm_laisse_npx_a_sa_propre_regle() {
    let monde = monde("npx");
    monde.bac.fichier(r"Utilisateur\AppData\Local\npm-cache\_npx\abc\index.js", b"outil");
    let (code, sortie) = executer(&monde, &["vider", "npm", "--oui"]);
    assert_eq!(code, OK, "{sortie}");
    assert!(monde.bac.0.join(r"Utilisateur\AppData\Local\npm-cache\_npx\abc\index.js").exists());
    assert!(!monde.bac.0.join(r"Utilisateur\AppData\Local\npm-cache\_cacache").exists());
    let (code, sortie) = executer(&monde, &["vider", "npx"]);
    assert_eq!(code, OK, "{sortie}");
    assert!(sortie.contains("abc"), "{sortie}");
}

#[test]
fn disque_dossier_et_json() {
    let monde = monde("cli-disque");
    let cible = monde.bac.sans_prefixe("Utilisateur");
    let (code, texte) = executer(&monde, &["disque", &cible]);
    assert_eq!(code, OK, "{texte}");
    assert!(texte.contains("AppData"), "{texte}");
    assert!(texte.contains("4 fichiers"), "{texte}");
    let (code, json) = executer(&monde, &["disque", &cible, "--json", "--profondeur", "3"]);
    assert_eq!(code, OK, "{json}");
    let valeur: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(valeur["enfants"][0]["nom"], "AppData");
    assert_eq!(valeur["enfants"][0]["enfants"][0]["nom"], "Local");
    let (code, _) = executer(&monde, &["disque", &cible, "--profondeur", "0"]);
    assert_eq!(code, USAGE);
    let (code, texte) = executer(&monde, &["disque", r"Q:\pas-un-volume\x"]);
    assert_eq!(code, REFUS, "{texte}");
    // Le scan rapide : un volume, et un terminal administrateur.
    let (code, texte) = executer(&monde, &["disque", &cible, "--rapide"]);
    assert_eq!(code, REFUS, "{texte}");
    if !clean_core::eleve::peut_lire_la_mft("C:") {
        let (code, texte) = executer(&monde, &["disque", "C:", "--rapide"]);
        assert_eq!(code, REFUS, "{texte}");
        assert!(texte.contains("administrateur"), "{texte}");
    }
}

/// `clean gros` et `clean doublons` : lecture seule, JSON avec un numéro de format, codes de sortie.
#[test]
fn gros_et_doublons_en_json() {
    let monde = monde("cli-doublons");
    let a = vec![5u8; 3 << 20];
    monde.bac.fichier(r"Utilisateur\Documents\projet-b\modele.gguf", &a);
    monde.bac.fichier(r"Utilisateur\Downloads\modele.gguf", &a);
    let mut b = a.clone();
    b[(3 << 20) / 2] = 6;
    monde.bac.fichier(r"Utilisateur\Downloads\presque.gguf", &b);
    let cible = monde.bac.sans_prefixe("Utilisateur");
    let avant = empreinte(&monde.bac.0.join("Utilisateur"));

    let (code, json) = executer(&monde, &["gros", &cible, "--nombre", "2", "--json"]);
    assert_eq!(code, OK, "{json}");
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["format"], 1);
    assert_eq!(v["fichiers"].as_array().unwrap().len(), 2);
    assert!(v["fichiers"][0]["taille"].as_u64().unwrap() >= 3 << 20);
    assert!(v["fichiers"][0]["chemin"].as_str().unwrap().ends_with(".gguf"));
    assert!(v["fichiers"][0]["modifie"].as_u64().unwrap() > 1_700_000_000);
    let (code, texte) = executer(&monde, &["gros", &cible]);
    assert_eq!(code, OK, "{texte}");
    assert!(texte.contains("modele.gguf"), "{texte}");

    let (code, json) = executer(&monde, &["doublons", &cible, "--seuil", "1", "--json"]);
    assert_eq!(code, OK, "{json}");
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["format"], 1);
    assert_eq!(v["seuil"], 1 << 20);
    assert_eq!(v["candidats"], 3);
    let groupes = v["groupes"].as_array().unwrap();
    assert_eq!(groupes.len(), 1, "un octet différent au milieu n'est pas un doublon : {json}");
    assert_eq!(groupes[0]["copies"].as_array().unwrap().len(), 2);
    assert_eq!(groupes[0]["empreinte"].as_str().unwrap().len(), 64);
    assert_eq!(groupes[0]["longueur"], 3 << 20);
    for champ in ["lus", "ignores", "duree_ms", "recuperable", "racine"] {
        assert!(!v[champ].is_null(), "champ {champ} absent");
    }
    let (code, texte) = executer(&monde, &["doublons", &cible, "--seuil", "1"]);
    assert_eq!(code, OK, "{texte}");
    assert!(texte.contains("1 groupe de doublons"), "{texte}");
    assert!(monde.journal.with_file_name("empreintes.json").exists(), "empreintes gardées à côté du journal");
    // Deuxième recherche : tout vient du cache.
    let (_, json) = executer(&monde, &["doublons", &cible, "--seuil", "1", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["lus"], 0, "{json}");

    assert_eq!(empreinte(&monde.bac.0.join("Utilisateur")), avant, "gros ou doublons a modifié le disque");
    for args in [
        &["gros", &cible, "--nombre", "0"][..],
        &["gros", &cible, "--nombre", "1001"],
        &["gros", &cible, "--nombre"],
        &["doublons", &cible, "--seuil", "x"],
        &["doublons", &cible, "--inconnu"],
        &["doublons", &cible, "autre"],
    ] {
        assert_eq!(executer(&monde, args).0, USAGE, "{args:?}");
    }
    assert_eq!(executer(&monde, &["doublons", r"Q:\pas-un-volume\x"]).0, REFUS);
    assert_eq!(executer(&monde, &["gros", r"Q:\pas-un-volume\x"]).0, REFUS);
    let (_, aide) = executer(&monde, &["--help"]);
    assert!(aide.contains("Codes de sortie") && aide.contains("clean doublons") && aide.contains("clean gros"));
}
