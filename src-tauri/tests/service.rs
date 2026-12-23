//! Couche de commandes de la fenêtre : la fenêtre ne peut faire déplacer que ce qu'un aperçu a
//! listé, une fois ; la corbeille ne se vide qu'avec la confirmation ; aucun accès direct au
//! disque ni au réseau n'est ouvert à la fenêtre.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use clean_app::service::{GenreErreur, Service, VALIDITE_APERCU, VALIDITE_JETON};
use clean_core::catalogue::{Catalogue, INTEGRE};
use clean_core::chemins::{self, Interdits};
use clean_core::corbeille::{Corbeille, EtatCorbeille, Garde, Issue, ResultatRecyclage};
use clean_core::journal::Journal;

static COMPTEUR: AtomicU64 = AtomicU64::new(0);

struct Bac(PathBuf);

impl Bac {
    fn nouveau(nom: &str) -> Bac {
        let n = COMPTEUR.fetch_add(1, Ordering::SeqCst);
        let racine = std::env::temp_dir().join("clean-essai").join(format!("app-{nom}-{}-{n}", std::process::id()));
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

/// Corbeille d'essai : un dossier du bac à sable ; refuse tout chemin hors du bac.
struct CorbeilleFactice {
    bac: PathBuf,
    dossier: PathBuf,
    n: AtomicU64,
    vidages: Arc<Mutex<u32>>,
    /// Taille maximale (réglable, spec 007) ; `None` : valeur par défaut.
    max: Arc<Mutex<Option<u64>>>,
}

impl Corbeille for CorbeilleFactice {
    fn etat(&self, volume: &str) -> io::Result<EtatCorbeille> {
        let occupee = fs::read_dir(&self.dossier)?.count() as u64;
        let max = *self.max.lock().unwrap();
        Ok(EtatCorbeille {
            volume: volume.into(),
            max: max.unwrap_or(u64::MAX / 2),
            occupee,
            desactivee: false,
            max_par_defaut: max.is_none(),
        })
    }
    fn regler_max(&self, _volume: &str, octets: u64) -> io::Result<()> {
        *self.max.lock().unwrap() = Some(octets);
        Ok(())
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
    fn vider(&self, _volume: &str) -> io::Result<()> {
        for entree in fs::read_dir(&self.dossier)?.flatten() {
            let chemin = entree.path();
            if chemin.is_dir() { fs::remove_dir_all(chemin)? } else { fs::remove_file(chemin)? }
        }
        *self.vidages.lock().unwrap() += 1;
        Ok(())
    }
}

struct Monde {
    bac: Bac,
    service: Service,
    corbeille: PathBuf,
    vidages: Arc<Mutex<u32>>,
    max: Arc<Mutex<Option<u64>>>,
}

fn monde(nom: &str) -> Monde {
    monde_avec(nom, |_| {})
}

/// Un monde dont le bac est préparé par `avant` avant que le service ne démarre.
fn monde_avec(nom: &str, avant: impl FnOnce(&Bac)) -> Monde {
    let bac = Bac::nouveau(nom);
    avant(&bac);
    bac.fichier(r"Utilisateur\AppData\Local\npm-cache\_cacache\index\a", &[1u8; 30_000]);
    bac.fichier(r"Utilisateur\AppData\Local\npm-cache\_logs\b.log", b"journal npm");
    bac.fichier(r"Utilisateur\AppData\Local\Temp\vieux.tmp", &[2u8; 10_000]);
    bac.fichier(r"Utilisateur\AppData\Local\Temp\claude\sortie.txt", &[3u8; 500_000]);
    let corbeille = bac.0.join("$corbeille");
    fs::create_dir_all(&corbeille).unwrap();
    let env: HashMap<String, String> = HashMap::from([
        ("USERPROFILE".to_string(), bac.sans_prefixe("Utilisateur")),
        ("LOCALAPPDATA".to_string(), bac.sans_prefixe(r"Utilisateur\AppData\Local")),
        ("TEMP".to_string(), bac.sans_prefixe(r"Utilisateur\AppData\Local\Temp")),
    ]);
    let lire = move |n: &str| env.get(n).cloned();
    let interdits = Interdits::du_systeme();
    let catalogue = Catalogue::charger(INTEGRE, &interdits, &lire).unwrap();
    let vidages = Arc::new(Mutex::new(0));
    let max = Arc::new(Mutex::new(None));
    let service = Service::nouveau(
        interdits,
        catalogue,
        Box::new(lire),
        Box::new(CorbeilleFactice {
            bac: bac.0.clone(),
            dossier: corbeille.clone(),
            n: AtomicU64::new(0),
            vidages: Arc::clone(&vidages),
            max: Arc::clone(&max),
        }),
        Journal { chemin: bac.0.join(r"donnees\journal.jsonl") },
        bac.0.join(r"donnees\derniere-mesure.json"),
        "C:\\".to_string(),
    );
    Monde { bac, service, corbeille, vidages, max }
}

/// Un faux sélecteur de dossiers : rend, dans l'ordre, les dossiers donnés (`None` : annulé).
fn selecteur(m: &mut Monde, reponses: Vec<Option<PathBuf>>) {
    let reponses = Mutex::new(reponses.into_iter());
    m.service.selecteur = Box::new(move |_, _| Ok(reponses.lock().unwrap().next().flatten()));
}

fn npm(m: &Monde) -> PathBuf {
    m.bac.0.join(r"Utilisateur\AppData\Local\npm-cache")
}

#[test]
fn preparer_ne_bouge_rien_et_refuse_l_inconnu() {
    let m = monde("preparer");
    let avant = empreinte(&m.bac.0);
    let apercu = m.service.preparer(&["npm".to_string()]).unwrap();
    assert_eq!(apercu.elements, 2, "{apercu:?}");
    assert!(apercu.blocages.is_empty(), "{:?}", apercu.blocages);
    assert!(apercu.groupes[0].elements.iter().any(|e| e.chemin.ends_with("_cacache")));
    assert_eq!(empreinte(&m.bac.0), avant, "préparer un aperçu a modifié le disque");

    assert!(m.service.preparer(&[]).is_err());
    assert!(m.service.preparer(&["windows".to_string()]).is_err());
    assert!(m.service.preparer(&["..\\..\\Windows".to_string()]).is_err());
}

/// Spec 028 : « Vérifier à nouveau » relit les programmes sans remesurer, et remplace l'aperçu.
#[test]
fn reverifier_sans_remesurer() {
    let m = monde("reverifier");
    let apercu = m.service.preparer(&["npm".to_string()]).unwrap();
    fs::write(npm(&m).join("apres.bin"), vec![0u8; 4096]).unwrap();
    let revu = m.service.reverifier(apercu.id).unwrap();
    assert!(!revu.laisser && revu.bloquants.is_empty());
    assert_ne!(revu.id, apercu.id);
    assert_eq!((revu.taille, revu.fichiers, revu.elements), (apercu.taille, apercu.fichiers, apercu.elements));
    assert!(m.service.reverifier(apercu.id).is_err(), "l'ancien aperçu est consommé");
    // Encore revérifiable, puis exécutable.
    let encore = m.service.reverifier(revu.id).unwrap();
    let rapport = m.service.executer(encore.id, &|_| {}).unwrap();
    assert_eq!(rapport.deplaces, 2);
    assert!(npm(&m).join("apres.bin").exists(), "seul ce que l'aperçu listait part");
}

/// Spec 025 : laisser de côté reprend les mesures de l'aperçu, sans remesurer, et le remplace.
#[test]
fn laisser_de_cote_sans_remesurer() {
    let m = monde("laisser");
    let apercu = m.service.preparer(&["npm".to_string()]).unwrap();
    assert!(!apercu.laisser);
    // Un fichier ajouté après l'aperçu : pas remesuré, donc absent du nouvel aperçu.
    fs::write(npm(&m).join("apres.bin"), vec![0u8; 4096]).unwrap();
    let laisse = m.service.laisser_de_cote(apercu.id).unwrap();
    assert!(laisse.laisser);
    assert_ne!(laisse.id, apercu.id);
    assert_eq!((laisse.taille, laisse.fichiers, laisse.elements), (apercu.taille, apercu.fichiers, apercu.elements));
    assert!(m.service.laisser_de_cote(apercu.id).is_err(), "l'ancien aperçu est consommé");
    assert!(m.service.laisser_de_cote(laisse.id).is_err(), "déjà laissé de côté");
    let rapport = m.service.executer(laisse.id, &|_| {}).unwrap();
    assert_eq!(rapport.deplaces, 2);
    assert!(npm(&m).join("apres.bin").exists(), "seul ce que l'aperçu listait part");
}

#[test]
fn un_apercu_sert_une_seule_fois() {
    let m = monde("une-fois");
    let apercu = m.service.preparer(&["npm".to_string()]).unwrap();
    let rapport = m.service.executer(apercu.id, &|_| {}).unwrap();
    assert_eq!(rapport.deplaces, 2);
    assert_eq!(fs::read_dir(&m.corbeille).unwrap().count(), 2);
    assert!(npm(&m).exists(), "le dossier du cache reste, seul son contenu part");

    let second = m.service.executer(apercu.id, &|_| {});
    assert!(second.is_err(), "un double clic ne doit rien refaire");
    assert!(m.service.executer(123_456_789, &|_| {}).is_err(), "aperçu inconnu");
    assert_eq!(m.service.journal().len(), 1);
}

#[test]
fn seul_ce_que_l_apercu_listait_part() {
    let m = monde("liste");
    let apercu = m.service.preparer(&["npm".to_string()]).unwrap();
    m.bac.fichier(r"Utilisateur\AppData\Local\npm-cache\nouveau.bin", b"apparu apres l'apercu");
    m.service.executer(apercu.id, &|_| {}).unwrap();
    assert!(npm(&m).join("nouveau.bin").exists(), "un fichier apparu après l’aperçu doit rester");
    assert!(!npm(&m).join("_cacache").exists());
}

#[test]
fn un_apercu_perime_est_refuse() {
    let m = monde("perime");
    let apercu = m.service.preparer(&["npm".to_string()]).unwrap();
    m.service.vieillir_pour_essai(VALIDITE_APERCU + Duration::from_secs(1));
    let avant = empreinte(&m.bac.0);
    let erreur = m.service.executer(apercu.id, &|_| {}).unwrap_err();
    assert_eq!(erreur.genre, GenreErreur::Expire, "la fenêtre refait l'aperçu d'elle-même (spec 031)");
    assert_eq!(empreinte(&m.bac.0), avant);
}

#[test]
fn information_jamais_preparee() {
    // Aucune règle « information » dans le catalogue de la V1 : on vérifie la règle elle-même
    // sur un catalogue d'essai.
    let toml = r#"
id = "drive"
famille = "sync"
nom = "Google Drive"
niveau = "information"
consequence = "Clean n’y touche pas."
methode = "contenu"
emplacements = ['%LOCALAPPDATA%\Google\DriveFS']
"#;
    let bac = Bac::nouveau("info");
    let env = HashMap::from([("LOCALAPPDATA".to_string(), bac.sans_prefixe("Local"))]);
    let lire = move |n: &str| env.get(n).cloned();
    let interdits = Interdits::du_systeme();
    let Ok(catalogue) = Catalogue::charger(&[("drive.toml", toml)], &interdits, &lire) else {
        // Une règle qui vise DriveFS est refusée dès le chargement : encore mieux.
        return;
    };
    let service = Service::nouveau(
        interdits,
        catalogue,
        Box::new(lire),
        Box::new(clean_core::corbeille::CorbeilleWindows),
        Journal { chemin: bac.0.join("j.jsonl") },
        bac.0.join("m.json"),
        "C:\\".into(),
    );
    let erreur = service.preparer(&["drive".to_string()]).unwrap_err();
    assert!(erreur.contains("information"), "{erreur}");
}

#[test]
fn vider_la_corbeille_exige_la_confirmation() {
    let m = monde("vidage");
    let apercu = m.service.preparer(&["npm".to_string()]).unwrap();
    m.service.executer(apercu.id, &|_| {}).unwrap();
    assert_eq!(fs::read_dir(&m.corbeille).unwrap().count(), 2);

    assert!(m.service.vider_corbeille(42).is_err(), "sans jeton : refus");
    assert_eq!(*m.vidages.lock().unwrap(), 0);
    assert_eq!(fs::read_dir(&m.corbeille).unwrap().count(), 2);

    let demande = m.service.demander_vidage().unwrap();
    m.service.vieillir_pour_essai(VALIDITE_JETON + Duration::from_secs(1));
    assert!(m.service.vider_corbeille(demande.jeton).is_err(), "jeton trop ancien : refus");

    let demande = m.service.demander_vidage().unwrap();
    // Spec 025 : la progression part de 0 et finit à la place occupée avant.
    let avancees = std::sync::Mutex::new(Vec::new());
    m.service.vider_corbeille_avec(demande.jeton, &|a| avancees.lock().unwrap().push((a.fait, a.total))).unwrap();
    let avancees = avancees.into_inner().unwrap();
    assert_eq!(avancees.first().map(|a| a.0), Some(0));
    let (fait, total) = *avancees.last().unwrap();
    assert!(total > 0 && fait == total, "{avancees:?}");
    assert!(avancees.windows(2).all(|w| w[1].0 >= w[0].0), "ne recule pas : {avancees:?}");
    assert_eq!(*m.vidages.lock().unwrap(), 1);
    assert_eq!(fs::read_dir(&m.corbeille).unwrap().count(), 0);
    assert!(m.service.vider_corbeille(demande.jeton).is_err(), "un jeton sert une fois");
}

#[test]
fn mesure_au_fil_de_l_eau_puis_enregistree() {
    let m = monde("mesure");
    assert!(m.service.derniere_mesure().is_none());
    let recues = Mutex::new(Vec::new());
    let mesure = m.service.mesurer(&|l| recues.lock().unwrap().push(l.id.clone())).unwrap();
    let recues = recues.into_inner().unwrap();
    assert_eq!(recues.len(), m.service.catalogue().len(), "une ligne par règle");
    let npm = mesure.lignes.iter().find(|l| l.id == "npm").unwrap();
    assert!(npm.taille >= 30_000);
    let temp = mesure.lignes.iter().find(|l| l.id == "temp").unwrap();
    assert!(temp.taille < 100_000, "Temp ne compte pas claude : {}", temp.taille);
    assert_eq!(m.service.derniere_mesure(), Some(mesure), "la dernière mesure est relue à l’ouverture");
}

#[test]
fn programme_lance_depuis_la_cible_bloque() {
    let m = monde("programme");
    let outil = npm(&m).join(r"_cacache\outil");
    fs::create_dir_all(&outil).unwrap();
    fs::copy(r"C:\Windows\System32\PING.EXE", outil.join("ping-essai.exe")).unwrap();
    let mut enfant = std::process::Command::new(outil.join("ping-essai.exe"))
        .args(["-n", "30", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let apercu = m.service.preparer(&["npm".to_string()]).unwrap();
    let bloque = apercu.blocages.iter().any(|b| b.contains("ping-essai.exe"));
    let resultat = m.service.executer(apercu.id, &|_| {});
    let _ = enfant.kill();
    let _ = enfant.wait();
    assert!(bloque, "{:?}", apercu.blocages);
    // Spec 031 : ce que le programme retient reste, avec sa raison ; le reste part.
    let rapport = resultat.unwrap();
    assert!(npm(&m).join("_cacache").exists(), "le dossier utilisé par le programme reste");
    assert!(rapport.mis_de_cote.iter().any(|x| x.raison.contains("ping-essai.exe")), "{rapport:?}");
    assert_eq!(rapport.deplaces, 1, "l'autre élément part : {rapport:?}");
}

/// Spec 031 : un emplacement disparu depuis l'analyse est écarté, nommé ; les autres continuent.
#[test]
fn un_emplacement_disparu_est_ecarte_sans_bloquer_les_autres() {
    let m = monde("ecarte");
    m.bac.fichier(r"Utilisateur\.cache\huggingface\hub\models--org--a\blobs\x", &[1u8; 4000]);
    let mesure = m.service.mesurer(&|_| {}).unwrap();
    let hf = mesure.lignes.iter().find(|l| l.id == "huggingface").unwrap();
    let a = hf.emplacements[0].cle.clone();
    let apercu = m
        .service
        .preparer(&[
            format!("huggingface/{a}"),
            "huggingface/0123456789abcdef".into(),
            "npm".into(),
            "google-drive".into(),
        ])
        .unwrap();
    assert_eq!(apercu.groupes.len(), 2, "{apercu:?}");
    assert_eq!(apercu.ecartes.len(), 2, "{:?}", apercu.ecartes);
    assert!(
        apercu
            .ecartes
            .iter()
            .any(|e| e.cle.as_deref() == Some("0123456789abcdef") && e.raison.contains("n’existe plus"))
    );
    assert!(apercu.ecartes.iter().any(|e| e.regle == "google-drive" && e.raison.contains("information")));
    // Plus rien ne reste : refus, avec les raisons.
    let refus = m.service.preparer(&["huggingface/0123456789abcdef".into()]).unwrap_err();
    assert!(refus.contains("Aucun des éléments cochés") && refus.contains("n’existe plus"), "{refus}");
}

#[test]
fn aucune_commande_ne_prend_de_chemin() {
    let source = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs")).unwrap();
    let mut commandes = 0;
    for bloc in source.split("#[tauri::command]").skip(1) {
        commandes += 1;
        let signature = bloc.split('{').next().unwrap();
        let parametres =
            signature.split('(').nth(1).unwrap().split(')').next().unwrap().replace("State<'_, Etat>", "State");
        for parametre in parametres.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let permis = parametre.starts_with("etat: State")
                || parametre.starts_with("app: AppHandle")
                || parametre == "id: u64"
                || parametre == "jeton: u64"
                || parametre == "regles: Vec<String>"
                || parametre == "regle: String"
                || parametre == "cle: Option<String>"
                // Un volume (« C: »), vérifié par clean_core::disque::verifier_volume, puis des numéros de nœuds.
                || parametre == "volume: String"
                || parametre == "generation: u32"
                || parametre == "noeud: u32"
                // Réglages (spec 007) : une liste nommée (enum), un numéro, la fenêtre (pour le
                // sélecteur de Windows), un délai et une taille vérifiés dans leur liste fermée.
                || parametre == "liste: Liste"
                || parametre == "index: u32"
                || parametre == "fenetre: WebviewWindow"
                || parametre == "jours: u32"
                || parametre == "actif: bool"
                // Spec 024 : vérification à l'ouverture (revérifiée par le cœur) ou au clic.
                || parametre == "ouverture: bool"
                || parametre == "go: u32"
                // Disques virtuels (spec 008) : `wsl:{GUID}` ou `docker`, vérifié par
                // clean_core::virtuels::id_valide puis retrouvé dans le catalogue.
                || parametre == "disque: String"
                // Doublons (spec 009) : des clés opaques de la dernière recherche, un nombre borné.
                || parametre == "copies: Vec<String>"
                || parametre == "nombre: u32"
                // Entretien (specs 010 à 014) : un identifiant retrouvé dans la dernière liste
                // (programme, entrée du démarrage) ou vérifié par logiciels::verifier_id, des
                // clés opaques de restes, des identifiants winget de la dernière recherche, des
                // cases cochées, un outil de Windows d'une liste fermée.
                || parametre == "id: String"
                || parametre == "cles: Vec<String>"
                || parametre == "ids: Vec<String>"
                || parametre == "activer: bool"
                || parametre == "oui: bool"
                || parametre == "accepter_sources: bool"
                || parametre == "accepter_licences: bool"
                || parametre == "outil: String"
                // Vitesse (spec 015) : mesurer aussi le processeur, ou non ; spec 020 : un geste d'une
                // liste fermée (enum), fait seulement si la dernière mesure le propose.
                || parametre == "processus: bool"
                || parametre == "geste: Geste"
                // Spec 023 : laisser de côté ce que retiennent les programmes ouverts, ou non.
                || parametre == "laisser: Option<bool>"
                // Spec 028 : l'icône dossier donne la règle et la clé opaque d'un emplacement,
                // retrouvé dans le catalogue par Service::dossier_emplacement.
                || parametre == "cle: String";
            assert!(permis, "paramètre non prévu dans une commande : {parametre}");
        }
    }
    assert!(commandes >= 10, "{commandes} commandes trouvées");
}

/// La fenêtre n'a ni fichiers, ni shell, ni réseau.
#[test]
fn aucune_permission_dangereuse() {
    let racine = env!("CARGO_MANIFEST_DIR");
    let cargo = fs::read_to_string(format!("{racine}/Cargo.toml")).unwrap();
    // Un seul greffon : la mise à jour de Clean (ADR 0012), appelée par le cœur, jamais par la fenêtre.
    let greffons: Vec<&str> =
        cargo.lines().filter(|l| l.starts_with("tauri-plugin-")).map(|l| l.split(' ').next().unwrap()).collect();
    assert_eq!(greffons, ["tauri-plugin-updater"]);
    let conf = fs::read_to_string(format!("{racine}/tauri.conf.json")).unwrap();
    let conf: serde_json::Value = serde_json::from_str(&conf).unwrap();
    let csp = conf["app"]["security"]["csp"].as_str().unwrap();
    assert!(csp.contains("default-src 'self'"), "{csp}");
    for interdit in ["https:", "http://localhost", "*", "unsafe-eval"] {
        assert!(!csp.contains(interdit), "CSP trop large ({interdit}) : {csp}");
    }
    assert_eq!(conf["app"]["withGlobalTauri"], false);
    for entree in fs::read_dir(format!("{racine}/capabilities")).unwrap().flatten() {
        let texte = fs::read_to_string(entree.path()).unwrap();
        let capacite: serde_json::Value = serde_json::from_str(&texte).unwrap();
        for permission in capacite["permissions"].as_array().unwrap() {
            let nom = permission.as_str().unwrap_or_default();
            assert!(nom.starts_with("core:"), "permission non prévue : {nom}");
            for interdit in ["fs:", "shell:", "http:", "opener:", "process:"] {
                assert!(!nom.contains(interdit), "permission dangereuse : {nom}");
            }
        }
    }
}

/// Spec 003 : un emplacement se choisit seul par sa clé, jamais par son chemin.
#[test]
fn un_seul_emplacement_par_sa_cle() {
    let m = monde("cle");
    m.bac.fichier(r"Utilisateur\.cache\huggingface\hub\models--org--a\blobs\x", &[1u8; 4000]);
    m.bac.fichier(r"Utilisateur\.cache\huggingface\hub\models--org--b\blobs\y", &[2u8; 4000]);
    m.bac.fichier(r"Utilisateur\AppData\Local\Google\DriveFS\cache\z", b"drive");
    let mesure = m.service.mesurer(&|_| {}).unwrap();
    let hf = mesure.lignes.iter().find(|l| l.id == "huggingface").unwrap();
    assert_eq!(hf.emplacements.len(), 2);
    let a = hf.emplacements.iter().find(|e| e.libelle.as_deref() == Some("models--org--a")).unwrap();
    assert!(a.cle.chars().all(|c| c.is_ascii_hexdigit()) && a.cle.len() == 16, "clé opaque : {}", a.cle);

    let apercu = m.service.preparer(&[format!("huggingface/{}", a.cle)]).unwrap();
    assert_eq!(apercu.groupes.len(), 1);
    m.service.executer(apercu.id, &|_| {}).unwrap();
    let hub = m.bac.0.join(r"Utilisateur\.cache\huggingface\hub");
    assert!(!hub.join("models--org--a").exists());
    assert!(hub.join("models--org--b").exists(), "l’autre modèle reste");

    assert!(m.service.preparer(&["huggingface/0123456789abcdef".to_string()]).is_err(), "clé inconnue");
    assert!(m.service.preparer(&["google-drive".to_string()]).is_err(), "information seulement");
    let drive = mesure.lignes.iter().find(|l| l.id == "google-drive").unwrap();
    assert!(drive.emplacements.iter().all(|e| e.information));
}

#[test]
fn les_liens_viennent_du_catalogue() {
    let m = monde("liens");
    assert_eq!(m.service.lien("epic", None).unwrap(), "com.epicgames.launcher://store");
    assert!(m.service.lien("npm", None).is_err());
    assert!(m.service.lien("inconnue", None).is_err());
}

/// « Tout le disque » : un parcours, des niveaux qui ne bougent rien, et la règle du catalogue
/// retrouvée pour un dossier connu.
#[test]
fn tout_le_disque_niveau_par_niveau() {
    use clean_app::vue_disque::Cible;
    let m = monde("disque");
    m.service.mesurer(&|_| {}).unwrap();
    let avant = empreinte(&m.bac.0);
    let racine = m.bac.0.join("Utilisateur");
    let vus = Mutex::new(0u32);
    let resume = m.service.scanner_disque(Cible::Dossier(racine.clone()), &|_| *vus.lock().unwrap() += 1).unwrap();
    assert!(*vus.lock().unwrap() >= 1, "au moins un avancement");
    assert!(resume.complet);
    assert_eq!(resume.fichiers, 4);

    let n0 = m.service.niveau_disque(resume.generation, 0).unwrap();
    assert_eq!(n0.elements[0].nom, "AppData");
    assert_eq!(n0.taille, resume.taille);
    assert_eq!(n0.fil.len(), 1);
    let appdata = &n0.elements[0];
    assert_eq!(appdata.sous[0].nom, "Local", "un niveau d’avance pour la carte");
    // Spec 027 : la répartition par famille vient des emplacements du catalogue (npm, Temp).
    assert!(!appdata.parts.is_empty(), "{appdata:?}");
    assert!(appdata.parts.iter().map(|p| p.taille).sum::<u64>() <= appdata.taille);
    assert!(appdata.parts.windows(2).all(|w| w[0].taille >= w[1].taille), "triées");
    assert_eq!(appdata.sous[0].parts, appdata.parts, "tout est dans Local");
    let local = m.service.niveau_disque(resume.generation, appdata.noeud).unwrap();
    let local = m.service.niveau_disque(resume.generation, local.elements[0].noeud).unwrap();
    assert_eq!(local.fil.len(), 3);
    let npm = local.elements.iter().find(|e| e.nom == "npm-cache").unwrap();
    assert_eq!(npm.regle.as_deref(), Some("npm"), "dossier du catalogue reconnu");
    let temp = local.elements.iter().find(|e| e.nom == "Temp").unwrap();
    assert_eq!(temp.regle.as_deref(), Some("temp"));

    // Un fichier n'est pas un niveau ; une génération périmée est refusée.
    let fichier = local.elements.iter().find(|e| e.genre == clean_core::disque::Genre::Fichier);
    if let Some(f) = fichier {
        assert!(m.service.niveau_disque(resume.generation, f.noeud).is_err());
    }
    assert!(m.service.niveau_disque(resume.generation + 1, 0).is_err());
    assert!(m.service.niveau_disque(resume.generation, u32::MAX - 1).is_err());
    assert!(m.service.chemin_disque(resume.generation, npm.noeud).unwrap().ends_with("npm-cache"));
    assert_eq!(empreinte(&m.bac.0), avant, "« Tout le disque » a modifié le disque");

    // Un deuxième parcours remplace le premier.
    let second = m.service.scanner_disque(Cible::Dossier(racine), &|_| {}).unwrap();
    assert!(m.service.niveau_disque(resume.generation, 0).is_err());
    assert!(m.service.niveau_disque(second.generation, 0).is_ok());
    // Un volume qui n'en est pas un est refusé.
    assert!(m.service.scanner_disque(Cible::Volume(r"C:\Windows".into()), &|_| {}).is_err());
}

/// Spec 027 : les noms connus donnent une famille, sans lire aucun fichier.
#[test]
fn familles_par_nom() {
    use clean_app::vue_disque::famille_par_nom;
    use clean_core::catalogue::Famille;
    use clean_core::disque::Genre;
    assert_eq!(famille_par_nom("node_modules", Genre::Dossier, false), Some(Famille::Dev));
    assert_eq!(famille_par_nom("SteamApps", Genre::Dossier, false), Some(Famille::Jeux));
    assert_eq!(famille_par_nom("OneDrive - Exemple", Genre::Dossier, false), Some(Famille::Sync));
    assert_eq!(famille_par_nom("modele.GGUF", Genre::Fichier, false), Some(Famille::Ia));
    assert_eq!(famille_par_nom("Windows", Genre::Dossier, true), Some(Famille::Systeme));
    assert_eq!(famille_par_nom("Windows", Genre::Dossier, false), None, "ailleurs qu’à la racine");
    assert_eq!(famille_par_nom("node_modules", Genre::Fichier, false), None);
    assert_eq!(famille_par_nom("photos", Genre::Dossier, false), None);
}

/// L'aide du scan rapide, lancée pour de vrai (sans l'invite : `eleve` à faux). Sans droits, elle
/// le dit par le tube ; en administrateur (intégration continue), elle renvoie l'arbre du volume.
#[test]
fn scan_rapide_par_l_aide() {
    let m = monde("rapide");
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_clean-app"));
    let volume = std::env::var("CLEAN_ESSAI_MFT_VOLUME").unwrap_or_else(|_| "C:".into());
    let vus = Mutex::new(0u32);
    let resultat = m.service.scan_rapide(&volume, &exe, false, &|_| *vus.lock().unwrap() += 1);
    if clean_core::eleve::peut_lire_la_mft(&volume) {
        let resume = resultat.unwrap().expect("un arbre");
        assert!(resume.rapide && resume.complet && resume.fichiers > 0 && resume.date > 0);
        let n0 = m.service.niveau_disque(resume.generation, 0).unwrap();
        assert!(n0.elements.iter().any(|e| e.nom == clean_core::mft::SYSTEME_DE_FICHIERS));
    } else {
        let erreur = resultat.unwrap_err();
        assert!(erreur.contains("administrateur"), "{erreur}");
    }
    // Un volume refusé ne lance rien.
    assert!(m.service.scan_rapide(r"C:\Windows", &exe, false, &|_| {}).is_err());
    let volumes = m.service.volumes_disque();
    assert!(volumes.iter().any(|v| v.racine == "C:\\" && v.ntfs));
}

/// Spec 007 : un dossier exclu (qui contient une cible du catalogue et un build) est absent de la
/// mesure, de l'aperçu et de l'arbre ; il est montré dans l'arbre, jamais lu.
#[test]
fn dossiers_exclus_absents_de_la_mesure_de_l_apercu_et_de_l_arbre() {
    use clean_app::vue_disque::Cible;
    use clean_app::vue_reglages::Liste;
    let mut m = monde("exclus");
    m.bac.fichier(r"Utilisateur\Archives\ancien\Cargo.toml", b"[package]");
    m.bac.fichier(r"Utilisateur\Archives\ancien\target\debug\app.exe", &[4u8; 2000]);
    let mesure = m.service.mesurer(&|_| {}).unwrap();
    let ligne = |mesure: &clean_app::service::MesureSauvee, id: &str| {
        mesure.lignes.iter().find(|l| l.id == id).map(|l| l.emplacements.len()).unwrap_or(0)
    };
    assert_eq!(ligne(&mesure, "rust-target"), 1, "sans réglage, le build est vu");
    assert!(ligne(&mesure, "npm") > 0);
    let avant = m.service.scanner_disque(Cible::Dossier(m.bac.0.join("Utilisateur")), &|_| {}).unwrap();

    let archives = m.bac.0.join(r"Utilisateur\Archives");
    let cache = npm(&m);
    selecteur(&mut m, vec![Some(archives.clone()), Some(archives), Some(cache), None]);
    assert_eq!(m.service.ajouter_dossier(Liste::Exclus, None), Ok(true));
    assert_eq!(m.service.ajouter_dossier(Liste::Exclus, None), Ok(false), "déjà dans la liste");
    assert_eq!(m.service.ajouter_dossier(Liste::Exclus, None), Ok(true));
    assert_eq!(m.service.ajouter_dossier(Liste::Exclus, None), Ok(false), "sélecteur annulé");
    assert_eq!(m.service.reglages().exclus.len(), 2);

    let avant_disque = empreinte(&m.bac.0);
    let mesure = m.service.mesurer(&|_| {}).unwrap();
    assert_eq!(ligne(&mesure, "rust-target"), 0, "build exclu");
    assert_eq!(ligne(&mesure, "npm"), 0, "cache exclu");
    for id in ["npm", "rust-target"] {
        let apercu = m.service.preparer(&[id.to_string()]).unwrap();
        assert_eq!(apercu.elements, 0, "{id} : {apercu:?}");
    }
    let resume = m.service.scanner_disque(Cible::Dossier(m.bac.0.join("Utilisateur")), &|_| {}).unwrap();
    assert!(resume.fichiers < avant.fichiers && resume.taille < avant.taille, "{resume:?} / {avant:?}");
    let n0 = m.service.niveau_disque(resume.generation, 0).unwrap();
    let a = n0.elements.iter().find(|e| e.nom == "Archives").unwrap();
    assert!(a.exclu && a.taille == 0 && a.nombre == 0, "{a:?}");
    let empreinte_apres = empreinte(&m.bac.0);
    let sans_donnees = |e: &BTreeMap<String, Vec<u8>>| {
        e.iter().filter(|(k, _)| !k.starts_with("donnees")).map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>()
    };
    assert_eq!(sans_donnees(&empreinte_apres), sans_donnees(&avant_disque), "rien n'a bougé sur le disque");

    // Gardé sur le disque, retiré par son numéro ; un numéro inconnu est refusé.
    let lus = clean_core::reglages::Reglages::lire(&m.service.fichier_reglages);
    assert_eq!(lus.exclus.len(), 2);
    assert!(m.service.retirer_dossier(Liste::Exclus, 7).is_err());
    m.service.retirer_dossier(Liste::Exclus, 1).unwrap();
    assert_eq!(m.service.reglages().exclus.len(), 1);
    assert!(m.service.fichier_reglages.with_extension("json.bak").exists());
    assert!(ligne(&m.service.mesurer(&|_| {}).unwrap(), "npm") > 0, "npm de nouveau analysé");
}

/// Spec 007 : un dossier de projets ajouté est cherché ; une racine de disque, le profil ou un
/// dossier système ne peuvent l'être (ils peuvent être exclus) ; délais et choix fermés.
#[test]
fn dossiers_de_projets_et_choix_fermes() {
    use clean_app::vue_reglages::Liste;
    let mut m = monde("projets");
    m.bac.fichier(r"Projets\outil\Cargo.toml", b"[package]");
    m.bac.fichier(r"Projets\outil\target\x", &[5u8; 1000]);
    let windows = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()));
    let profil = PathBuf::from(std::env::var("USERPROFILE").unwrap());
    let projets = m.bac.0.join("Projets");
    selecteur(
        &mut m,
        vec![
            Some(PathBuf::from(r"C:\")),
            Some(windows.clone()),
            Some(profil),
            Some(windows),
            Some(PathBuf::from("relatif")),
            Some(projets),
        ],
    );
    for _ in 0..3 {
        let refus = m.service.ajouter_dossier(Liste::Projets, None).unwrap_err();
        assert!(refus.contains("ne peut pas servir de dossier de projets"), "{refus}");
    }
    assert_eq!(m.service.ajouter_dossier(Liste::Exclus, None), Ok(true), "un dossier système peut être exclu");
    assert!(m.service.ajouter_dossier(Liste::Projets, None).is_err(), "chemin relatif");
    assert_eq!(m.service.ajouter_dossier(Liste::Projets, None), Ok(true));
    let r = m.service.reglages();
    assert_eq!(r.projets.len(), 1);
    assert!(r.profil.ends_with("Utilisateur"));

    let mesure = m.service.mesurer(&|_| {}).unwrap();
    let cibles = &mesure.lignes.iter().find(|l| l.id == "rust-target").unwrap().emplacements;
    assert_eq!(cibles.iter().filter_map(|e| e.libelle.as_deref()).collect::<Vec<_>>(), ["outil"]);

    assert!(m.service.regler_delai(12).is_err());
    m.service.regler_delai(30).unwrap();
    assert_eq!(m.service.reglages().dormant_jours, 30);
    m.service.regler_scan_ouverture(true).unwrap();
    assert!(m.service.reglages().scan_rapide_ouverture);
}

/// Spec 024, ADR 0012 : sans votre réponse, ou après « Ne pas vérifier », rien ne part à l'ouverture.
#[test]
fn mise_a_jour_de_clean_seulement_avec_votre_accord() {
    let m = monde("maj-clean");
    assert_eq!(m.service.reglages().verifier_maj_clean, None);
    assert!(!m.service.verification_permise_a_l_ouverture());
    m.service.regler_verif_maj_clean(false).unwrap();
    assert_eq!(m.service.reglages().verifier_maj_clean, Some(false));
    assert!(!m.service.verification_permise_a_l_ouverture());
    m.service.regler_verif_maj_clean(true).unwrap();
    assert!(m.service.verification_permise_a_l_ouverture());
    assert_eq!(clean_core::reglages::Reglages::lire(&m.service.fichier_reglages).verifier_maj_clean, Some(true));
}

/// Spec 007 : un fichier de réglages corrompu donne les valeurs par défaut sans planter, et il est
/// gardé en `.bak` au premier changement.
#[test]
fn reglages_corrompus_valeurs_par_defaut_et_bak() {
    let corrompu = r#"{"format":1,"exclus":["C:\\Vid"#;
    let m = monde_avec("corrompu", |bac| bac.fichier(r"donnees\reglages.json", corrompu.as_bytes()));
    let r = m.service.reglages();
    assert!(r.exclus.is_empty() && r.projets.is_empty() && r.dormant_jours == 90 && !r.scan_rapide_ouverture);
    m.service.regler_delai(365).unwrap();
    assert_eq!(fs::read_to_string(m.service.fichier_reglages.with_extension("json.bak")).unwrap(), corrompu);
    assert_eq!(clean_core::reglages::Reglages::lire(&m.service.fichier_reglages).dormant_jours, 365);
}

/// Spec 007 : la taille de la corbeille est bornée par le cœur ; quand tout ne tient pas,
/// l'aperçu propose la plus petite taille qui suffit, puis se refait.
#[test]
fn agrandir_la_corbeille_borne_et_propose() {
    let m = monde("agrandir");
    let r = m.service.reglages();
    let c = r.corbeille.unwrap();
    assert!(c.par_defaut);
    assert_eq!(c.choix.iter().map(|x| x.go).collect::<Vec<_>>(), [48, 100, 250]);
    assert!(m.service.agrandir_corbeille(47).is_err(), "hors des valeurs proposées");
    assert!(m.service.agrandir_corbeille(u32::MAX).is_err());
    for choix in &c.choix {
        match &choix.refus {
            Some(_) => assert!(m.service.agrandir_corbeille(choix.go).is_err(), "{choix:?}"),
            None => {
                let apres = m.service.agrandir_corbeille(choix.go).unwrap();
                assert_eq!(apres.max, u64::from(choix.go) << 30);
                assert!(!apres.par_defaut);
            }
        }
    }

    // Une corbeille trop petite : l'aperçu bloque et propose la taille qui suffit.
    *m.max.lock().unwrap() = Some(1000);
    let apercu = m.service.preparer(&["npm".to_string()]).unwrap();
    assert!(apercu.blocages.iter().any(|b| b.contains("Tout ne tient pas")), "{:?}", apercu.blocages);
    let total = clean_core::corbeille::espace_volume("C:\\").unwrap().1;
    let attendu = clean_core::corbeille::taille_suffisante(apercu.taille, total, 0);
    assert_eq!(apercu.agrandir, attendu);
    if let Some(go) = apercu.agrandir {
        m.service.agrandir_corbeille(go).unwrap();
        let refait = m.service.preparer(&["npm".to_string()]).unwrap();
        assert!(refait.blocages.is_empty(), "{:?}", refait.blocages);
        assert_eq!(refait.agrandir, None);
    }
}

/// Un projet Rust daté : `jours` depuis sa dernière modification.
fn projet_rust(bac: &Bac, nom: &str, jours: u64) {
    let racine = format!(r"Utilisateur\www\{nom}");
    bac.fichier(&format!(r"{racine}\target\debug\app.exe"), &[7u8; 5000]);
    bac.fichier(&format!(r"{racine}\Cargo.toml"), b"[package]");
    vieillir_fichier(&bac.0.join(&racine).join("Cargo.toml"), jours);
}

fn vieillir_fichier(chemin: &Path, jours: u64) {
    let date = std::time::SystemTime::now() - Duration::from_secs(jours * 86_400);
    fs::OpenOptions::new().write(true).open(chemin).unwrap().set_modified(date).unwrap();
}

/// Spec 042 : une règle entière ne prend jamais un projet en cours ; sa clé seule le peut. Un projet
/// coché quand il dormait, et qui a repris depuis, est écarté.
#[test]
fn un_projet_en_cours_ne_part_que_choisi_seul() {
    let m = monde("projets-en-cours");
    projet_rust(&m.bac, "actif", 0);
    projet_rust(&m.bac, "ancien", 200);
    let mesure = m.service.mesurer(&|_| {}).unwrap();
    let ligne = mesure.lignes.iter().find(|l| l.id == "rust-target").unwrap();
    let trouver = |nom: &str| ligne.emplacements.iter().find(|e| e.libelle.as_deref() == Some(nom)).unwrap().clone();
    let (actif, ancien) = (trouver("actif"), trouver("ancien"));
    assert!(!actif.dormant && ancien.dormant);

    let entiere = m.service.preparer(&["rust-target".to_string()]).unwrap();
    assert_eq!(entiere.groupes.len(), 1, "{:?}", entiere.groupes);
    assert!(entiere.groupes[0].emplacement.contains("ancien"));
    assert_eq!(entiere.ecartes.len(), 1);
    assert_eq!(entiere.ecartes[0].cle.as_deref(), Some(actif.cle.as_str()));
    assert!(entiere.ecartes[0].raison.contains("Projet en cours"));

    let seul = m.service.preparer(&[format!("rust-target/{}", actif.cle)]).unwrap();
    assert!(seul.groupes[0].emplacement.contains("actif"), "choisi un par un, il part");

    // Le projet dormant reprend après l'analyse : sa case ne vaut plus.
    vieillir_fichier(&m.bac.0.join(r"Utilisateur\www\ancien\Cargo.toml"), 0);
    let refus = m.service.preparer(&[format!("rust-target/{}", ancien.cle)]).unwrap_err();
    assert!(refus.contains("a repris depuis l’analyse"), "{refus}");
    assert!(m.service.preparer(&["rust-target".to_string()]).unwrap_err().contains("Projet en cours"));
    assert!(m.bac.0.join(r"Utilisateur\www\ancien\target").exists(), "préparer ne bouge rien");
}

/// Spec 042 : les navigateurs de Playwright servent à tous les projets ; ils ne partent en groupe
/// que si aucun projet n'est en cours.
#[test]
fn les_navigateurs_de_test_suivent_les_projets() {
    let m = monde("navigateurs-de-test");
    m.bac.fichier(r"Utilisateur\AppData\Local\ms-playwright\chromium-1255\chrome.exe", &[1u8; 9000]);
    projet_rust(&m.bac, "projet", 0);
    let regle = m.service.catalogue().into_iter().find(|r| r.id == "playwright").unwrap();
    assert!(regle.sert_aux_projets && !regle.projets);
    let mesure = m.service.mesurer(&|_| {}).unwrap();
    let cle = mesure.lignes.iter().find(|l| l.id == "playwright").unwrap().emplacements[0].cle.clone();
    assert!(m.service.preparer(&["playwright".to_string()]).unwrap_err().contains("Sert à vos projets en cours"));
    assert_eq!(m.service.preparer(&[format!("playwright/{cle}")]).unwrap().groupes.len(), 1);
    // Plus aucun projet en cours : la règle entière se prépare.
    vieillir_fichier(&m.bac.0.join(r"Utilisateur\www\projet\Cargo.toml"), 200);
    m.service.mesurer(&|_| {}).unwrap();
    assert_eq!(m.service.preparer(&["playwright".to_string()]).unwrap().groupes.len(), 1);
}

/// Spec 042 : la corbeille de chaque disque concerné, le débordement dit avant l'envoi, et une
/// corbeille illisible qui bloque au lieu de rassurer.
#[test]
fn la_corbeille_qui_deborde_est_annoncee() {
    let m = monde("deborde");
    let lot = m.service.preparer(&["npm".to_string()]).unwrap().corbeilles[0].lot;
    assert!(lot >= 30_000, "{lot}");
    // La corbeille factice compte un octet par élément déjà dedans.
    for i in 0..50 {
        fs::write(m.corbeille.join(format!("ancien-{i}")), b"x").unwrap();
    }
    *m.max.lock().unwrap() = Some(lot + 10);
    let apercu = m.service.preparer(&["npm".to_string()]).unwrap();
    assert!(apercu.blocages.is_empty(), "{:?}", apercu.blocages);
    let alerte = apercu.corbeilles[0].alerte.clone().unwrap();
    assert!(alerte.contains("supprimera définitivement") && alerte.contains("40"), "{alerte}");
    *m.max.lock().unwrap() = Some(lot + 50);
    assert_eq!(m.service.preparer(&["npm".to_string()]).unwrap().corbeilles[0].alerte, None);

    fs::remove_dir_all(&m.corbeille).unwrap();
    let illisible = m.service.preparer(&["npm".to_string()]).unwrap();
    assert!(illisible.corbeilles.is_empty());
    assert!(illisible.blocages.iter().any(|b| b.contains("n’a pas pu être lue")), "{:?}", illisible.blocages);
}

/// Doublons (spec 009) : groupes, copie du cache en premier, copies protégées sans case, dernière
/// copie jamais retirée, fichier changé refusé, et préparer ne bouge rien.
#[test]
fn doublons_proteges_derniere_copie_et_fichiers_changes() {
    use clean_app::vue_disque::Cible;
    let modele = vec![7u8; 2 << 20];
    let autre = vec![9u8; 5 << 19];
    let m = monde_avec("doublons", |bac| {
        bac.fichier(r"Utilisateur\.cache\huggingface\hub\models--org--m\blobs\modele", &modele);
        bac.fichier(r"Utilisateur\Documents\projet-b\modele.gguf", &modele);
        bac.fichier(r"Utilisateur\OneDrive\modele.gguf", &modele);
        bac.fichier(r"Utilisateur\AppData\Local\Google\DriveFS\cache\modele.bin", &modele);
        bac.fichier(r"Utilisateur\Downloads\video.mp4", &autre);
        bac.fichier(r"Utilisateur\Documents\video.mp4", &autre);
    });
    m.service.mesurer(&|_| {}).unwrap();
    let utilisateur = m.bac.0.join("Utilisateur");
    let resume = m.service.scanner_disque(Cible::Dossier(utilisateur.clone()), &|_| {}).unwrap();
    let avant = empreinte(&utilisateur);
    let vus = Mutex::new(0u32);
    let r = m.service.chercher_doublons(resume.generation, 1 << 20, &|_| *vus.lock().unwrap() += 1).unwrap();
    assert!(*vus.lock().unwrap() >= 1);
    assert!(r.complet);
    assert_eq!(r.groupes.len(), 2, "{r:?}");
    assert_eq!(empreinte(&utilisateur), avant, "chercher des doublons a modifié le disque");

    // Le modèle : 4 copies, celle du cache d'abord, les copies synchronisées à la fin et sans case.
    let g = &r.groupes[0];
    assert_eq!(g.copies.len(), 4);
    assert_eq!(g.copies[0].regle.as_deref(), Some("huggingface"));
    assert!(g.copies[0].se_retelecharge && g.copies[0].protegee.is_none());
    assert!(!g.copies[1].se_retelecharge && g.copies[1].protegee.is_none(), "{:?}", g.copies[1]);
    assert!(g.copies[2].protegee.is_some() && g.copies[3].protegee.is_some(), "{g:?}");
    assert!(g.copies.iter().any(|c| c.dossier.ends_with("OneDrive") && c.protegee.is_some()));
    assert!(g.copies.iter().any(|c| c.regle.as_deref() == Some("google-drive") && c.protegee.is_some()));
    assert_eq!(g.recuperable, 2 * (2 << 20), "les deux copies libres, les protégées restent");
    let cles: Vec<String> = g.copies.iter().map(|c| c.cle.clone()).collect();

    // Refus : copie protégée, toutes les copies, clé inconnue ou d'une ancienne recherche.
    assert!(m.service.preparer_doublons(std::slice::from_ref(&cles[2])).is_err());
    assert!(m.service.preparer_doublons(&cles).is_err(), "la dernière copie ne part jamais");
    assert!(m.service.preparer_doublons(&[]).is_err());
    assert!(m.service.preparer_doublons(&["1:0:0".into()]).is_err());
    assert!(m.service.preparer_doublons(&["x".into()]).is_err());
    let apercu = m.service.preparer_doublons(&cles[..2]).unwrap();
    assert_eq!(apercu.elements, 2, "{apercu:?}");
    assert!(apercu.blocages.is_empty(), "{:?}", apercu.blocages);
    assert_eq!(empreinte(&utilisateur), avant, "préparer a modifié le disque");

    // La vidéo : la copie gardée change après l'aperçu → rien ne part.
    let video = &r.groupes[1];
    let telecharge = video.copies.iter().find(|c| c.dossier.ends_with("Downloads")).unwrap();
    let apercu = m.service.preparer_doublons(std::slice::from_ref(&telecharge.cle)).unwrap();
    std::thread::sleep(Duration::from_millis(20));
    m.bac.fichier(r"Utilisateur\Documents\video.mp4", &autre);
    // Spec 031 : seul ce groupe est écarté, avec sa raison ; rien d'autre ne bloque.
    let rapport = m.service.executer(apercu.id, &|_| {}).unwrap();
    assert_eq!(rapport.deplaces, 0, "{rapport:?}");
    assert_eq!(rapport.mis_de_cote.len(), 1, "{rapport:?}");
    assert!(rapport.mis_de_cote[0].raison.contains("copie gardée"), "{rapport:?}");
    assert!(utilisateur.join(r"Downloads\video.mp4").exists());
    // La copie à retirer change : refus dès l'aperçu.
    std::thread::sleep(Duration::from_millis(20));
    m.bac.fichier(r"Utilisateur\Downloads\video.mp4", &autre);
    assert!(m.service.preparer_doublons(std::slice::from_ref(&telecharge.cle)).is_err());

    // Nouvelle recherche : les anciennes clés ne servent plus ; la copie part, l'autre reste.
    let r2 = m.service.chercher_doublons(resume.generation, 1 << 20, &|_| {}).unwrap();
    assert!(
        m.service.preparer_doublons(std::slice::from_ref(&telecharge.cle)).is_err(),
        "clé d'une ancienne recherche"
    );
    let video = r2.groupes.iter().find(|g| g.copies.iter().any(|c| c.nom == "video.mp4")).unwrap();
    let telecharge = video.copies.iter().find(|c| c.dossier.ends_with("Downloads")).unwrap();
    let apercu = m.service.preparer_doublons(std::slice::from_ref(&telecharge.cle)).unwrap();
    let rapport = m.service.executer(apercu.id, &|_| {}).unwrap();
    assert_eq!(rapport.deplaces, 1, "{rapport:?}");
    assert!(!utilisateur.join(r"Downloads\video.mp4").exists());
    assert!(utilisateur.join(r"Documents\video.mp4").exists());
    let journal = m.service.journal();
    assert_eq!(journal[0].nom, "Doublons");

    // Les plus gros fichiers, avec la règle du catalogue.
    let gros = m.service.gros_fichiers(resume.generation, 3).unwrap();
    assert_eq!(gros.len(), 3);
    assert!(gros[0].taille >= gros[1].taille && gros[1].taille >= gros[2].taille);
    let gros = m.service.gros_fichiers(resume.generation, 6).unwrap();
    assert!(gros.iter().any(|f| f.regle.as_deref() == Some("huggingface")));
    assert!(m.service.gros_fichiers(resume.generation + 1, 3).is_err());
}

/// Rappel (spec 009) : désactivé par défaut, aucune tâche sans accord ; le réglage n'est enregistré
/// que si la tâche a pu être créée ou retirée.
#[test]
fn rappel_cree_puis_retire_la_tache() {
    use clean_app::vue_rappel::Planificateur;
    struct Faux {
        appels: Arc<Mutex<Vec<String>>>,
        echoue: bool,
    }
    impl Planificateur for Faux {
        fn creer(&self, exe: &Path) -> io::Result<()> {
            self.appels.lock().unwrap().push(format!("creer {}", exe.extension().unwrap().to_string_lossy()));
            if self.echoue { Err(io::Error::other("refusé")) } else { Ok(()) }
        }
        fn supprimer(&self) -> io::Result<()> {
            self.appels.lock().unwrap().push("supprimer".into());
            if self.echoue { Err(io::Error::other("refusé")) } else { Ok(()) }
        }
    }
    let mut m = monde("rappel");
    let appels = Arc::new(Mutex::new(Vec::new()));
    m.service.planificateur = Box::new(Faux { appels: Arc::clone(&appels), echoue: false });
    assert!(!m.service.reglages().rappel, "désactivé par défaut");
    m.service.mesurer(&|_| {}).unwrap();
    assert!(appels.lock().unwrap().is_empty(), "aucune tâche sans accord");

    m.service.regler_rappel(true).unwrap();
    assert!(m.service.reglages().rappel);
    let fichier = m.bac.0.join(r"donnees\reglages.json");
    assert!(clean_core::reglages::Reglages::lire(&fichier).rappel, "réglage enregistré");
    m.service.regler_rappel(false).unwrap();
    assert!(!m.service.reglages().rappel);
    assert_eq!(*appels.lock().unwrap(), ["creer exe", "supprimer"]);

    // La tâche refusée : le réglage ne change pas.
    m.service.planificateur = Box::new(Faux { appels: Arc::clone(&appels), echoue: true });
    assert!(m.service.regler_rappel(true).unwrap_err().contains("n’a pas pu être programmé"));
    assert!(!m.service.reglages().rappel);
    assert!(!clean_core::reglages::Reglages::lire(&fichier).rappel);
}

/// Rappel : le chiffre vient de la dernière mesure (règles qui passent par la corbeille).
#[test]
fn rappel_compte_ce_qui_se_vide_dans_la_derniere_mesure() {
    let m = monde("rappel-mesure");
    let mesure = m.service.mesurer(&|_| {}).unwrap();
    let recuperable = clean_app::vue_rappel::recuperable(&mesure, &m.service.catalogue);
    let total: u64 = mesure.lignes.iter().map(|l| l.taille).sum();
    assert!(recuperable >= 30_000, "npm et Temp comptés : {recuperable}");
    assert!(recuperable <= total);
    let sauvee = m.service.derniere_mesure().unwrap();
    assert_eq!(clean_app::vue_rappel::recuperable(&sauvee, &m.service.catalogue), recuperable);
    // Le bilan donne aussi la part qui se recrée seule, le chiffre de la barre latérale.
    let se_recree = clean_app::vue_rappel::se_recree(&mesure, &m.service.catalogue);
    let barre: u64 = mesure
        .lignes
        .iter()
        .filter(|l| {
            m.service.catalogue.regle(&l.id).is_some_and(|r| r.niveau == clean_core::catalogue::Niveau::SeRecree)
        })
        .map(|l| l.taille)
        .sum();
    assert!(se_recree > 0 && se_recree <= recuperable && se_recree <= barre, "{se_recree} {recuperable} {barre}");
    let bilan = m.service.bilan();
    assert_eq!(bilan.se_recree, Some(se_recree));
    assert_eq!(bilan.recuperable, Some(recuperable));
}

/// Spec 028 : l'icône dossier n'envoie que la règle et la clé ; le chemin vient du catalogue.
#[test]
fn le_dossier_d_un_emplacement_vient_du_catalogue() {
    let m = monde("dossier-emplacement");
    m.bac.fichier(r"Utilisateur\.cache\huggingface\hub\models--org--a\blobs\x", &[1u8; 4000]);
    let mesure = m.service.mesurer(&|_| {}).unwrap();
    let hf = mesure.lignes.iter().find(|l| l.id == "huggingface").unwrap();
    let a = &hf.emplacements[0];
    let chemin = m.service.dossier_emplacement("huggingface", &a.cle).unwrap();
    assert!(chemin.ends_with("models--org--a"), "{}", chemin.display());
    assert!(m.service.dossier_emplacement("huggingface", "0000000000000000").is_err(), "clé inconnue");
    assert!(m.service.dossier_emplacement("npm", &a.cle).is_err(), "clé d’une autre règle");
    assert!(m.service.dossier_emplacement("inconnue", &a.cle).is_err());
}

// ---------------------------------------------------------------------------------------------
// Dépôts git (spec 033, ADR 0014), sur un vrai dépôt du bac à sable
// ---------------------------------------------------------------------------------------------

fn git(dossier: &Path, args: &[&str]) {
    let s = std::process::Command::new("git")
        .args(["-c", "user.name=Essai", "-c", "user.email=essai@exemple.invalid", "-c", "core.hooksPath=NUL"])
        .args(["-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false"])
        .arg("-C")
        .arg(dossier)
        .args(args)
        .env("GIT_AUTHOR_DATE", "2026-01-01T12:00:00")
        .env("GIT_COMMITTER_DATE", "2026-01-01T12:00:00")
        .output()
        .unwrap();
    assert!(s.status.success(), "git {args:?} : {}", String::from_utf8_lossy(&s.stderr));
}

/// Vieillit la date de modification d'un dossier (une copie de travail « touchée » il y a longtemps).
fn vieillir_dossier(dossier: &Path) {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
    let f = fs::OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(dossier)
        .unwrap();
    f.set_modified(std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_760_000_000)).unwrap();
}

#[test]
fn depots_copie_fusionnee_a_la_corbeille_branche_retiree_puis_remise() {
    if clean_core::git::Git::trouver().is_none() {
        eprintln!("git introuvable : test sauté");
        return;
    }
    let m = monde("depots");
    let depot = PathBuf::from(m.bac.sans_prefixe(r"Utilisateur\projets\site"));
    fs::create_dir_all(&depot).unwrap();
    git(&depot, &["init", "-q"]);
    fs::write(depot.join("a.txt"), "a").unwrap();
    git(&depot, &["add", "."]);
    git(&depot, &["commit", "-q", "-m", "a"]);
    git(&depot, &["branch", "fusionnee"]);
    let copie = depot.join(r".claude\worktrees\tache");
    git(&depot, &["worktree", "add", "-q", "-b", "claude/tache", copie.to_str().unwrap()]);
    let modifiee = depot.join(r".claude\worktrees\brouillon");
    git(&depot, &["worktree", "add", "-q", "-b", "claude/brouillon", modifiee.to_str().unwrap()]);
    fs::write(modifiee.join("brouillon.txt"), "en cours").unwrap();
    vieillir_dossier(&copie);
    vieillir_dossier(&modifiee);

    let vue = m.service.depots();
    assert!(!vue.git_absent);
    assert_eq!(vue.depots.len(), 1);
    let d = &vue.depots[0];
    assert_eq!(d.defaut.as_deref(), Some("main"));
    let tache = d.copies.iter().find(|c| c.chemin.ends_with("tache")).unwrap();
    assert!(tache.proposee, "{tache:?}");
    let brouillon = d.copies.iter().find(|c| c.chemin.ends_with("brouillon")).unwrap();
    assert!(!brouillon.proposee && brouillon.fichiers_modifies == 1);
    let fusionnee = d.branches.iter().find(|b| b.nom == "fusionnee").unwrap();
    assert!(fusionnee.proposee);
    assert_eq!(vue.copies_proposees, 1);

    // Une clé inconnue est refusée ; la copie modifiée n'est jamais retirée, même demandée.
    assert!(m.service.nettoyer_depots(&["inconnue".into()]).is_err());
    let r = m.service.nettoyer_depots(&[tache.cle.clone(), brouillon.cle.clone(), fusionnee.cle.clone()]).unwrap();
    assert!(r.lignes[0].fait, "{:?}", r.lignes[0]);
    assert!(!r.lignes[1].fait && r.lignes[1].message.contains("changé"), "{:?}", r.lignes[1]);
    assert!(r.lignes[2].fait, "{:?}", r.lignes[2]);
    assert!(!copie.exists(), "dossier à la corbeille");
    assert!(modifiee.join("brouillon.txt").exists());
    assert!(fs::read_dir(&m.corbeille).unwrap().count() >= 1);

    let vue = m.service.depots();
    assert!(!vue.depots[0].copies.iter().any(|c| c.chemin.ends_with("tache")), "inscription élaguée");
    assert!(!vue.depots[0].branches.iter().any(|b| b.nom == "fusionnee"));
    assert_eq!(vue.retirees.len(), 1);
    m.service.remettre_branche(&vue.retirees[0].cle).unwrap();
    let vue = m.service.depots();
    assert!(vue.depots[0].branches.iter().any(|b| b.nom == "fusionnee"));
    assert!(vue.retirees.is_empty());
    let journal = m.service.journal();
    assert!(journal.iter().any(|e| e.regle == "depots" && e.nom == "Dépôts git" && e.action == "corbeille"));
}
