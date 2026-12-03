//! Disques virtuels de WSL et Docker (spec 008), côté service, avec de faux outils : préparer
//! n'arrête rien, Docker Desktop ouvert bloque, le mode creux refusé mène au compactage classique,
//! jamais deux fois de suite, Docker sans volumes, et le journal garde des lignes à part.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use clean_app::service::Service;
use clean_core::catalogue::{Catalogue, INTEGRE};
use clean_core::chemins::Interdits;
use clean_core::corbeille::{Corbeille, EtatCorbeille, Garde, ResultatRecyclage};
use clean_core::journal::Journal;
use clean_core::virtuels::{self, LigneDocker, Outils, commandes};

const GUID: &str = "{0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9}";
static COMPTEUR: AtomicU64 = AtomicU64::new(0);

/// Corbeille qui refuse tout : rien ici ne doit y passer.
struct AucuneCorbeille;

impl Corbeille for AucuneCorbeille {
    fn etat(&self, volume: &str) -> io::Result<EtatCorbeille> {
        Ok(EtatCorbeille { volume: volume.into(), max: 1 << 40, occupee: 0, desactivee: false, max_par_defaut: true })
    }
    fn recycler(&self, _: &[PathBuf], _: Garde) -> io::Result<Vec<ResultatRecyclage>> {
        panic!("un disque virtuel ne passe jamais par la corbeille");
    }
    fn vider(&self, _: &str) -> io::Result<()> {
        panic!("la corbeille ne se vide pas ici");
    }
}

/// Faux WSL et Docker : chaque appel est noté ; compacter tronque le faux disque.
#[derive(Clone, Default)]
struct Faux {
    appels: Arc<Mutex<Vec<String>>>,
    docker_tourne: Arc<AtomicBool>,
    en_cours: Vec<String>,
    version: Option<(u32, u32, u32)>,
    creux_accepte: bool,
    docker_df: Option<Vec<LigneDocker>>,
    disques: Vec<PathBuf>,
}

impl Faux {
    fn noter(&self, appel: impl Into<String>) {
        self.appels.lock().unwrap().push(appel.into());
    }
    fn appels(&self) -> Vec<String> {
        self.appels.lock().unwrap().clone()
    }
    fn reduire(&self) {
        for d in &self.disques {
            fs::write(d, vec![0u8; 1000]).unwrap();
        }
    }
}

impl Outils for Faux {
    fn wsl_version(&self) -> Option<(u32, u32, u32)> {
        self.version
    }
    fn en_cours(&self) -> Vec<String> {
        self.en_cours.clone()
    }
    fn utilise(&self, d: &str) -> Option<u64> {
        self.noter(format!("df:{d}"));
        self.en_cours.iter().any(|e| e == d).then_some(30_000)
    }
    fn programmes_linux(&self, d: &str) -> Vec<String> {
        if self.en_cours.iter().any(|e| e == d) { vec!["python3".into()] } else { Vec::new() }
    }
    fn docker_desktop_tourne(&self) -> bool {
        self.docker_tourne.load(Ordering::SeqCst)
    }
    fn docker_df(&self) -> Option<Vec<LigneDocker>> {
        self.docker_df.clone()
    }
    fn arreter_wsl(&self) -> Result<(), String> {
        self.noter("arreter");
        Ok(())
    }
    fn rendre_creux(&self, d: &str) -> Result<(), String> {
        self.noter(format!("creux:{d}"));
        if self.creux_accepte { Ok(()) } else { Err("Sparse VHD support is currently disabled".into()) }
    }
    fn fstrim(&self, d: &str) -> Result<(), String> {
        self.noter(format!("fstrim:{d}"));
        if self.creux_accepte {
            self.reduire();
        }
        Ok(())
    }
    fn compacter_par_aide(&self, id: &str) -> Result<(), String> {
        self.noter(format!("aide:{id}"));
        self.reduire();
        Ok(())
    }
    fn nettoyer_docker(&self) -> Result<u64, String> {
        self.noter("prune");
        Ok(1_500_000_000)
    }
}

const ACTIONS: &[&str] = &["arreter", "creux:", "fstrim:", "aide:", "prune"];

fn aucune_action(appels: &[String]) -> bool {
    !appels.iter().any(|a| ACTIONS.iter().any(|x| a.starts_with(x)))
}

struct Monde {
    racine: PathBuf,
    service: Service,
    wsl: PathBuf,
    docker: PathBuf,
}

impl Drop for Monde {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.racine);
    }
}

fn monde(nom: &str, faux: &mut Faux) -> Monde {
    let n = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let racine = std::env::temp_dir().join("clean-essai").join(format!("virtuels-{nom}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&racine);
    let local = racine.join(r"Utilisateur\AppData\Local");
    let docker = local.join(r"Docker\wsl\disk\docker_data.vhdx");
    let wsl = racine.join(r"Distributions\Ubuntu\ext4.vhdx");
    for (fichier, taille) in [(&docker, 200_000), (&wsl, 300_000)] {
        fs::create_dir_all(fichier.parent().unwrap()).unwrap();
        fs::write(fichier, vec![7u8; taille]).unwrap();
    }
    fs::create_dir_all(racine.join(r"Utilisateur\AppData\Roaming")).unwrap();
    let texte = |p: PathBuf| p.display().to_string();
    let env: HashMap<String, String> = HashMap::from([
        ("USERPROFILE".to_string(), texte(racine.join("Utilisateur"))),
        ("LOCALAPPDATA".to_string(), texte(local.clone())),
        ("APPDATA".to_string(), texte(racine.join(r"Utilisateur\AppData\Roaming"))),
        ("TEMP".to_string(), texte(local.join("Temp"))),
        (
            virtuels::VARIABLE_ESSAI_LXSS.to_string(),
            format!(r"{GUID}|Ubuntu|\\?\{}|;{{bad}}|Autre|C:\x|", texte(racine.join(r"Distributions\Ubuntu"))),
        ),
    ]);
    let lire = move |n: &str| env.get(n).cloned();
    let interdits = Interdits::du_systeme();
    let catalogue = Catalogue::charger(INTEGRE, &interdits, &lire).unwrap();
    let mut service = Service::nouveau(
        interdits,
        catalogue,
        Box::new(lire),
        Box::new(AucuneCorbeille),
        Journal { chemin: racine.join(r"donnees\journal.jsonl") },
        racine.join(r"donnees\derniere-mesure.json"),
        "C:\\".to_string(),
    );
    faux.disques = vec![wsl.clone(), docker.clone()];
    service.outils = Box::new(faux.clone());
    Monde { racine, service, wsl, docker }
}

fn id_wsl() -> String {
    format!("wsl:{GUID}")
}

#[test]
fn la_mesure_trouve_les_disques_sans_rien_demarrer() {
    let mut faux = Faux::default();
    let m = monde("mesure", &mut faux);
    let regles = m.service.catalogue();
    for id in ["wsl", "docker"] {
        let r = regles.iter().find(|r| r.id == id).unwrap();
        assert!(r.compacter, "{id}");
        assert_eq!(serde_json::to_value(r.niveau).unwrap(), "a-verifier");
    }
    let mesure = m.service.mesurer(&|_| {}).unwrap();
    let wsl = mesure.lignes.iter().find(|l| l.id == "wsl").unwrap();
    assert_eq!(wsl.emplacements.len(), 1, "{wsl:?}");
    let e = &wsl.emplacements[0];
    assert_eq!(e.libelle.as_deref(), Some("Ubuntu"));
    assert!(e.taille >= 300_000);
    let v = e.virtuel.as_ref().unwrap();
    assert_eq!(v.id, id_wsl());
    assert!(!v.en_cours);
    assert_eq!(v.utilise, None, "distribution arrêtée : utilisé inconnu");
    let docker = mesure.lignes.iter().find(|l| l.id == "docker").unwrap();
    assert_eq!(docker.emplacements[0].virtuel.as_ref().unwrap().id, "docker");
    assert!(aucune_action(&faux.appels()), "{:?}", faux.appels());
    assert!(!faux.appels().iter().any(|a| a.starts_with("df:")), "df lancé dans une distribution arrêtée");

    // Une distribution qui tourne déjà : l'espace utilisé est lu.
    let mut faux = Faux { en_cours: vec!["Ubuntu".into()], ..Faux::default() };
    let m = monde("mesure-en-cours", &mut faux);
    let mesure = m.service.mesurer(&|_| {}).unwrap();
    let v = mesure.lignes.iter().find(|l| l.id == "wsl").unwrap().emplacements[0].virtuel.clone().unwrap();
    assert!(v.en_cours);
    assert_eq!(v.utilise, Some(30_000));
    assert!(aucune_action(&faux.appels()));
}

#[test]
fn preparer_n_arrete_rien_et_ne_prend_que_des_identifiants() {
    let mut faux = Faux { en_cours: vec!["Ubuntu".into()], version: Some((2, 3, 26)), ..Faux::default() };
    let m = monde("preparer", &mut faux);
    let avant = fs::read(&m.wsl).unwrap();
    let a = m.service.preparer_compactage(&id_wsl()).unwrap();
    assert_eq!(a.disque, "Ubuntu");
    assert_eq!(a.methode, "creux");
    assert!(a.arrets[0].contains("Toutes les distributions WSL"), "{:?}", a.arrets);
    assert_eq!(a.programmes, vec!["python3 (Ubuntu)"]);
    assert!(a.avertissements.iter().any(|t| t.contains("Aucune donnée n’est retirée")));
    assert!(a.avertissements.iter().any(|t| t.contains("secteur")));
    assert!(a.blocages.is_empty(), "{:?}", a.blocages);
    assert!(aucune_action(&faux.appels()), "{:?}", faux.appels());
    assert_eq!(fs::read(&m.wsl).unwrap(), avant);

    for refuse in [r"C:\Windows\x.vhdx", "wsl:{00000000-0000-0000-0000-000000000000}", "Docker", ""] {
        assert!(m.service.preparer_compactage(refuse).is_err(), "{refuse}");
    }
    // Jamais par la corbeille, même cochés.
    assert!(m.service.preparer(&["wsl".to_string()]).unwrap_err().contains("Compacter"));
    assert!(m.service.preparer(&["docker".to_string()]).is_err());
}

#[test]
fn docker_desktop_ouvert_bloque_et_rien_ne_s_arrete() {
    let mut faux = Faux::default();
    faux.docker_tourne.store(true, Ordering::SeqCst);
    let m = monde("docker-ouvert", &mut faux);
    for id in [id_wsl(), "docker".to_string()] {
        let a = m.service.preparer_compactage(&id).unwrap();
        assert!(a.blocages.iter().any(|b| b.contains("Quit Docker Desktop")), "{:?}", a.blocages);
        let refus = m.service.compacter(a.id, &|_| {}).unwrap_err();
        assert!(refus.contains("Docker Desktop tourne"), "{refus}");
    }
    assert!(aucune_action(&faux.appels()), "{:?}", faux.appels());
}

#[test]
fn mode_creux_refuse_puis_compactage_classique_une_seule_fois() {
    let mut faux = Faux { version: Some((2, 5, 0)), creux_accepte: false, ..Faux::default() };
    let m = monde("repli", &mut faux);
    let a = m.service.preparer_compactage(&id_wsl()).unwrap();
    let etapes = Mutex::new(Vec::new());
    let r = m.service.compacter(a.id, &|e| etapes.lock().unwrap().push(e.to_string())).unwrap();
    assert_eq!(
        faux.appels(),
        vec!["arreter", "creux:Ubuntu", "fstrim:Ubuntu", "arreter", &format!("aide:{}", id_wsl())]
    );
    assert_eq!(r.methode, "classique");
    assert!(r.notes.iter().any(|n| n.contains("mode creux")), "{:?}", r.notes);
    assert!(r.apres < r.avant, "{r:?}");
    assert!(!etapes.lock().unwrap().is_empty());
    // L'aperçu a servi.
    assert!(m.service.compacter(a.id, &|_| {}).is_err());
    // Journal : une ligne « compacte », à part des mises à la corbeille.
    let journal = m.service.journal();
    assert_eq!(journal[0].action, "compacte");
    assert_eq!(journal[0].libere, r.avant - r.apres);
    // Jamais deux fois de suite : rien n'a été écrit depuis.
    let b = m.service.preparer_compactage(&id_wsl()).unwrap();
    assert!(b.blocages.iter().any(|t| t.contains("déjà été compacté")), "{:?}", b.blocages);
    let avant = faux.appels().len();
    assert!(m.service.compacter(b.id, &|_| {}).unwrap_err().contains("déjà été compacté"));
    assert_eq!(faux.appels().len(), avant, "rien ne doit s'arrêter");
}

#[test]
fn mode_creux_accepte_sans_aide_elevee() {
    let mut faux = Faux { version: Some((2, 1, 5)), creux_accepte: true, ..Faux::default() };
    let m = monde("creux", &mut faux);
    let a = m.service.preparer_compactage(&id_wsl()).unwrap();
    let r = m.service.compacter(a.id, &|_| {}).unwrap();
    assert_eq!(faux.appels(), vec!["arreter", "creux:Ubuntu", "fstrim:Ubuntu"]);
    assert_eq!(r.methode, "creux");
    assert!(r.apres < r.avant);
}

#[test]
fn ancien_wsl_et_docker_passent_par_l_aide() {
    let mut faux = Faux { version: None, ..Faux::default() };
    let m = monde("classique", &mut faux);
    let a = m.service.preparer_compactage(&id_wsl()).unwrap();
    assert_eq!(a.methode, "classique");
    assert!(a.avertissements.iter().any(|t| t.contains("autorisation")));
    m.service.compacter(a.id, &|_| {}).unwrap();
    let d = m.service.preparer_compactage("docker").unwrap();
    assert_eq!(d.methode, "classique");
    let r = m.service.compacter(d.id, &|_| {}).unwrap();
    assert_eq!(r.disque, "Docker Desktop");
    let appels = faux.appels();
    assert!(!appels.iter().any(|a| a.starts_with("creux:")), "{appels:?}");
    assert_eq!(appels.iter().filter(|a| a.starts_with("aide:")).count(), 2);
    assert!(appels.contains(&"aide:docker".to_string()));
    assert!(fs::metadata(&m.docker).unwrap().len() < 200_000);
}

#[test]
fn docker_retire_ce_qui_ne_sert_plus_jamais_les_volumes() {
    let ligne = |genre: &str, recuperable| LigneDocker { genre: genre.into(), taille: 5_000_000_000, recuperable };
    let mut faux = Faux {
        docker_df: Some(vec![
            ligne("Images", 2_000_000_000),
            ligne("Containers", 10_000_000),
            ligne("Local Volumes", 3_000_000_000),
            ligne("Build Cache", 500_000_000),
        ]),
        ..Faux::default()
    };
    faux.docker_tourne.store(true, Ordering::SeqCst);
    let m = monde("docker", &mut faux);
    let a = m.service.preparer_docker().unwrap();
    assert!(a.blocages.is_empty(), "{:?}", a.blocages);
    assert!(a.lignes.iter().all(|l| l.genre != "Local Volumes"));
    assert_eq!(a.recuperable, 2_510_000_000);
    assert_eq!(a.commandes, vec!["docker system prune --force", "docker builder prune --force"]);
    assert!(aucune_action(&faux.appels()));
    let r = m.service.nettoyer_docker(a.id).unwrap();
    assert_eq!(r.recupere, 1_500_000_000);
    assert!(r.note.contains("compactage"));
    assert!(m.service.nettoyer_docker(a.id).is_err(), "un aperçu sert une fois");
    let journal = m.service.journal();
    assert_eq!(journal[0].action, "definitif");
    assert_eq!(journal[0].libere, 1_500_000_000);

    // Docker ne répond pas : rien à retirer.
    let mut faux = Faux::default();
    let m = monde("docker-absent", &mut faux);
    let a = m.service.preparer_docker().unwrap();
    assert!(a.blocages[0].contains("Docker ne répond pas"));
    assert!(m.service.nettoyer_docker(a.id).is_err());
    assert!(aucune_action(&faux.appels()));
}

/// Aucune ligne de commande construite par Clean ne retire un volume Docker, une distribution
/// ou ne force le mode creux ; Clean ne ferme jamais un programme.
#[test]
fn aucune_commande_ne_retire_de_volume() {
    let coeur =
        fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../crates/clean-core/src/virtuels.rs")).unwrap();
    let coeur = coeur.split("#[cfg(test)]").next().unwrap();
    let service = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/vue_virtuels.rs")).unwrap();
    for source in [coeur, service.as_str()] {
        for interdit in [
            "--volumes",
            "volume rm",
            "\"--all\"",
            "\"-a\"",
            "--allow-unsafe",
            "--unregister",
            "taskkill",
            "Stop-Process",
        ] {
            assert!(!source.contains(interdit), "« {interdit} » trouvé");
        }
    }
    let toutes = [
        commandes::docker_prune(),
        commandes::builder_prune(),
        commandes::docker_df(),
        commandes::arreter(),
        commandes::creux("Ubuntu"),
        commandes::fstrim("Ubuntu"),
        commandes::df("Ubuntu"),
        commandes::programmes("Ubuntu"),
    ];
    for c in &toutes {
        assert!(!c.iter().any(|a| a.contains("volume") || a == "--all" || a == "-a" || a.contains("unsafe")), "{c:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// Pour de vrai, sur la machine jetable de l'intégration continue
// ---------------------------------------------------------------------------------------------

const CLE_ESSAI: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss\{c1ea4e55-0008-4000-8000-00000000c0de}";
const GUID_ESSAI: &str = "{c1ea4e55-0008-4000-8000-00000000c0de}";

fn diskpart(lignes: &[String]) -> String {
    let script = std::env::temp_dir().join(format!("clean-diskpart-{}.txt", std::process::id()));
    fs::write(&script, lignes.join("\r\n")).unwrap();
    let sortie = std::process::Command::new("diskpart").arg("/s").arg(&script).output().unwrap();
    let _ = fs::remove_file(&script);
    String::from_utf8_lossy(&sortie.stdout).into_owned()
}

/// Remet la machine comme avant : disque détaché, clé du registre retirée, dossier supprimé.
struct Nettoyage {
    vhdx: PathBuf,
    dossier: PathBuf,
}

impl Drop for Nettoyage {
    fn drop(&mut self) {
        diskpart(&[format!("select vdisk file=\"{}\"", self.vhdx.display()), "detach vdisk".into()]);
        let _ = std::process::Command::new("reg").args(["delete", CLE_ESSAI, "/f"]).output();
        let _ = fs::remove_dir_all(&self.dossier);
    }
}

/// Octets pseudo-aléatoires (incompressibles), reproductibles.
fn octets(graine: u64, n: usize) -> Vec<u8> {
    let mut x = graine.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

/// Compactage par l'aide élevée, de bout en bout : un VHDX NTFS créé ici, des fichiers écrits
/// puis en partie supprimés, une distribution factice dans le registre. Refus pendant que le
/// disque est attaché ; puis le fichier rétrécit et les fichiers gardés sont identiques.
#[test]
#[ignore = "crée et compacte un VHDX, écrit une clé Lxss factice : CLEAN_ESSAI_COMPACTER=1 et --include-ignored"]
fn compacter_un_vhdx_par_l_aide() {
    if std::env::var("CLEAN_ESSAI_COMPACTER").as_deref() != Ok("1") {
        eprintln!("CLEAN_ESSAI_COMPACTER absent : test sauté");
        return;
    }
    let dossier = std::env::temp_dir().join(format!("clean-compactage-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dossier);
    fs::create_dir_all(&dossier).unwrap();
    let dossier = fs::canonicalize(&dossier).unwrap();
    let dossier = PathBuf::from(dossier.display().to_string().trim_start_matches(r"\\?\"));
    let vhdx = dossier.join("ext4.vhdx");
    let _nettoyage = Nettoyage { vhdx: vhdx.clone(), dossier: dossier.clone() };
    let choisir = format!("select vdisk file=\"{}\"", vhdx.display());
    let sortie = diskpart(&[
        format!("create vdisk file=\"{}\" maximum=1024 type=expandable", vhdx.display()),
        choisir.clone(),
        "attach vdisk".into(),
        "create partition primary".into(),
        "format fs=ntfs quick label=Compacter".into(),
        "assign letter=W".into(),
    ]);
    assert!(PathBuf::from(r"W:\").exists(), "W: absent : {sortie}");
    fs::create_dir_all(r"W:\garde").unwrap();
    fs::create_dir_all(r"W:\jette").unwrap();
    // Le disque presque plein, en alternance : 64 Mo à jeter, 1 Mo gardé. Supprimés et TRIMés, les
    // gros laissent des blocs vides entre des blocs pleins jusqu'au bout du VHDX : Windows ne rend
    // seul que ceux de la fin ; ceux du milieu, seul le compactage les rend.
    let mut gardes = Vec::new();
    for i in 0..14u64 {
        fs::write(format!(r"W:\jette\{i}.bin"), octets(100 + i, 64 << 20)).unwrap();
        let contenu = octets(i + 1, 1 << 20);
        fs::write(format!(r"W:\garde\{i}.bin"), &contenu).unwrap();
        gardes.push(contenu);
    }
    fs::remove_dir_all(r"W:\jette").unwrap();
    // TRIM de l'espace libéré (le VHDX marque ses blocs vides), comme le fait `fstrim` dans WSL.
    let trim = std::process::Command::new("defrag").args(["W:", "/L"]).output().unwrap();
    eprintln!("defrag /L : {}", String::from_utf8_lossy(&trim.stdout).lines().last().unwrap_or_default());
    diskpart(&[choisir.clone(), "detach vdisk".into()]);
    eprintln!("VHDX après suppression : {} octets", fs::metadata(&vhdx).unwrap().len());

    for (valeur, donnee) in [
        ("DistributionName", "CleanEssai"),
        ("BasePath", &*dossier.display().to_string()),
        ("VhdFileName", "ext4.vhdx"),
    ] {
        let s = std::process::Command::new("reg")
            .args(["add", CLE_ESSAI, "/v", valeur, "/t", "REG_SZ", "/d", donnee, "/f"])
            .output()
            .unwrap();
        assert!(s.status.success());
    }
    let id = format!("wsl:{GUID_ESSAI}");
    assert_eq!(virtuels::resoudre_id(&id).unwrap().fichier, vhdx);
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_clean-app"));

    // Attaché : l'aide refuse, et le dit.
    diskpart(&[choisir.clone(), "attach vdisk readonly".into()]);
    let refus = virtuels::compacter_par_aide(&exe, &id, false).unwrap_err().to_string();
    assert!(refus.contains("utilisé"), "{refus}");
    diskpart(&[choisir.clone(), "detach vdisk".into()]);

    // Un chemin à la place de l'identifiant : refusé avant tout lancement.
    assert!(virtuels::compacter_par_aide(&exe, &vhdx.display().to_string(), false).is_err());

    let (avant, apres) = virtuels::compacter_par_aide(&exe, &id, false).unwrap();
    eprintln!("VHDX : {avant} octets avant, {apres} après");
    assert!(apres + (150 << 20) < avant, "{avant} → {apres}");

    // Les fichiers gardés sont intacts.
    diskpart(&[choisir.clone(), "attach vdisk".into()]);
    if !PathBuf::from(r"W:\").exists() {
        diskpart(&[choisir.clone(), "select partition 1".into(), "assign letter=W".into()]);
    }
    for (i, contenu) in gardes.iter().enumerate() {
        assert_eq!(&fs::read(format!(r"W:\garde\{i}.bin")).unwrap(), contenu, "fichier {i} changé");
    }
    assert!(!PathBuf::from(r"W:\jette").exists());
}

/// L'aide refuse tout ce qui n'est pas exactement `--compacter <id> --canal <nom>`, avant toute
/// ouverture : sans canal valide, elle s'arrête sans rien faire.
#[test]
fn l_aide_refuse_les_arguments_inattendus() {
    let a = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    assert_eq!(virtuels::servir_compactage(&a(&["--compacter", "docker"])), 2);
    assert_eq!(virtuels::servir_compactage(&a(&["--compacter", "docker", "--canal", r"..\x"])), 2);
    assert_eq!(virtuels::servir_compactage(&a(&["--compacter", r"C:\x.vhdx", "--canal", "clean-mft-x"])), 2);
    // Canal bien formé mais absent : personne à qui répondre.
    let canal = "clean-mft-00000000000000000000000000000000";
    assert_eq!(virtuels::servir_compactage(&a(&["--compacter", "docker", "--canal", canal])), 3);
}
