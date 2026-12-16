//! Entretien du PC (specs 010 à 014) côté service, avec un faux Windows : rien n'est désinstallé,
//! réglé, cherché ni mis à jour pour de vrai. On vérifie ce que la fenêtre peut et ne peut pas
//! obtenir.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use clean_app::service::Service;
use clean_app::systeme::Systeme;
use clean_core::catalogue::{Catalogue, INTEGRE};
use clean_core::categories::Categorie;
use clean_core::chemins::{self, Interdits};
use clean_core::corbeille::{Corbeille, EtatCorbeille, Garde, ResultatRecyclage};
use clean_core::demarrage::{self, Entree, Etat, Niveau, Retrait, Source, ValeurRun};
use clean_core::journal::Journal;
use clean_core::logiciels::{self, Analyse, ErreurLogiciels, Issue, MiseAJour};
use clean_core::pilotes;
use clean_core::programmes::{Desinstallation, Lancement, Origine, Programme, Protection};
use clean_core::sante;
use clean_core::vitesse::{self, Verdict};

static COMPTEUR: AtomicU64 = AtomicU64::new(0);

/// Ce que le faux Windows a reçu.
#[derive(Default)]
struct Appels {
    desinstallations: Mutex<Vec<String>>,
    reglages: Mutex<Vec<(String, bool)>>,
    mises_a_jour: Mutex<Vec<(String, bool)>>,
    recherches_logiciels: AtomicUsize,
    recherches_pilotes: AtomicUsize,
    /// Mesures de la vitesse, avec ou sans les processus.
    mesures_vitesse: Mutex<Vec<bool>>,
    /// Icônes lues (spec 018).
    icones: Mutex<Vec<clean_core::icones::Source>>,
    /// Gestes de la vitesse demandés au faux Windows (spec 020).
    gestes: Mutex<Vec<vitesse::Geste>>,
    /// Lectures de la durée du démarrage.
    durees: AtomicUsize,
    /// Valeurs `Run` retirées puis remises (spec 032).
    retraits_run: Mutex<Vec<String>>,
    /// Lectures des exclusions de Defender (aide élevée, spec 034).
    exclusions: AtomicUsize,
    remises_run: Mutex<Vec<String>>,
    /// Appels à l'aide élevée du démarrage (spec 036) : identifiants et état voulu.
    eleve_demarrage: Mutex<Vec<(Vec<String>, bool)>>,
    /// L'invite de Windows est refusée.
    refuser_invite: AtomicBool,
    /// `schtasks` refuse sans droits.
    tache_refusee: AtomicBool,
}

struct FauxWindows {
    appels: Arc<Appels>,
    programmes: Vec<Programme>,
    /// Programmes encore installés (les autres sont « désinstallés »).
    installes: Arc<Mutex<Vec<String>>>,
    entrees: Arc<Mutex<Vec<Entree>>>,
    analyse: Analyse,
    /// Code d'échec rendu par winget pour un identifiant.
    echecs: HashMap<String, u32>,
    en_cours: Vec<PathBuf>,
    /// La clé `Run` factice de l'utilisateur (spec 032).
    run: Arc<Mutex<Vec<ValeurRun>>>,
    /// Le dossier Démarrage factice, dans le bac à sable.
    dossier_demarrage: PathBuf,
}

impl Systeme for FauxWindows {
    fn lire_valeur_run(&self, nom: &str) -> Option<ValeurRun> {
        self.run.lock().unwrap().iter().find(|v| v.nom == nom).cloned()
    }
    fn retirer_valeur_run(&self, attendue: &ValeurRun) -> io::Result<()> {
        let mut run = self.run.lock().unwrap();
        if !run.contains(attendue) {
            return Err(io::Error::other("l'entrée a changé"));
        }
        run.retain(|v| v != attendue);
        self.appels.retraits_run.lock().unwrap().push(attendue.nom.clone());
        self.entrees.lock().unwrap().retain(|e| !(e.source == Source::HkcuRun && e.nom == attendue.nom));
        Ok(())
    }
    fn remettre_valeur_run(&self, v: &ValeurRun) -> io::Result<()> {
        let mut run = self.run.lock().unwrap();
        if run.iter().any(|x| x.nom == v.nom) {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, "nom pris"));
        }
        run.push(v.clone());
        self.appels.remises_run.lock().unwrap().push(v.nom.clone());
        Ok(())
    }
    fn raccourci_demarrage(&self, nom: &str) -> Option<PathBuf> {
        Some(self.dossier_demarrage.join(nom))
    }
    fn programmes(&self) -> (Vec<Programme>, Option<String>) {
        (self.programmes.clone(), None)
    }
    fn desinstaller(&self, p: &Programme) -> Result<(Lancement, Option<u32>), String> {
        self.appels.desinstallations.lock().unwrap().push(p.id.clone());
        self.installes.lock().unwrap().retain(|i| i != &p.id);
        Ok((Lancement::Assistant, Some(0)))
    }
    fn encore_installe(&self, p: &Programme) -> bool {
        self.installes.lock().unwrap().contains(&p.id)
    }
    fn executables_en_cours(&self) -> Vec<PathBuf> {
        self.en_cours.clone()
    }
    fn demarrage(&self, _annule: &AtomicBool) -> Result<(Vec<Entree>, Option<String>), String> {
        Ok((self.entrees.lock().unwrap().clone(), None))
    }
    fn regler_demarrage(&self, source: Source, nom: &str, activer: bool) -> io::Result<Option<Vec<u8>>> {
        self.appels.reglages.lock().unwrap().push((format!("{}:{nom}", source.nom()), activer));
        for e in self.entrees.lock().unwrap().iter_mut().filter(|e| e.nom == nom) {
            e.etat = if activer { Etat::Activee } else { Etat::Desactivee };
        }
        Ok(Some(vec![2, 0, 0, 0]))
    }
    fn regler_tache(&self, chemin: &str, activer: bool) -> io::Result<()> {
        if self.appels.tache_refusee.load(Ordering::SeqCst) {
            return Err(io::Error::other("Accès refusé."));
        }
        self.appels.reglages.lock().unwrap().push((format!("tache:{chemin}"), activer));
        for e in self.entrees.lock().unwrap().iter_mut().filter(|e| e.source == Source::Tache && e.nom == chemin) {
            e.etat = if activer { Etat::Activee } else { Etat::Desactivee };
        }
        Ok(())
    }
    fn regler_demarrage_eleve(
        &self,
        ids: &[String],
        activer: bool,
    ) -> Result<Option<Vec<clean_core::reglage_demarrage::Resultat>>, String> {
        self.appels.eleve_demarrage.lock().unwrap().push((ids.to_vec(), activer));
        if self.appels.refuser_invite.load(Ordering::SeqCst) {
            return Ok(None);
        }
        // La même règle que la vraie aide, sur la liste du faux Windows.
        let entrees = self.entrees.lock().unwrap().clone();
        let r = clean_core::reglage_demarrage::appliquer(ids, activer, &entrees, &|e, a| {
            for x in self.entrees.lock().unwrap().iter_mut().filter(|x| x.id == e.id) {
                x.etat = if a { Etat::Activee } else { Etat::Desactivee };
            }
            Ok((e.source != Source::Tache).then(|| vec![2, 0, 0, 0]))
        });
        Ok(Some(r))
    }
    fn chercher_logiciels(&self, _accepter: bool, _annule: &AtomicBool) -> Result<Analyse, ErreurLogiciels> {
        self.appels.recherches_logiciels.fetch_add(1, Ordering::SeqCst);
        Ok(self.analyse.clone())
    }
    fn mettre_a_jour(&self, m: &MiseAJour, accepter_licences: bool) -> Issue {
        self.appels.mises_a_jour.lock().unwrap().push((m.id.clone(), accepter_licences));
        match self.echecs.get(&m.id) {
            // La même lecture des codes que le vrai winget.
            Some(&code) => logiciels::issue(Some(code)),
            None => Issue::Faite,
        }
    }
    fn chercher_pilotes(&self, _annule: &AtomicBool) -> Result<pilotes::Recherche, pilotes::ErreurPilotes> {
        self.appels.recherches_pilotes.fetch_add(1, Ordering::SeqCst);
        Ok(pilotes::Recherche { pilotes: Vec::new(), gere: false, note: Some(pilotes::RIEN_DE_PLUS_RECENT.into()) })
    }
    fn sante(&self, _annule: &AtomicBool) -> Result<Vec<sante::EtatVolume>, String> {
        let etat = sante::Etat::Avertissement;
        Ok(vec![sante::EtatVolume {
            volume: "C:".into(),
            support: Some("SSD".into()),
            etat,
            phrase: etat.phrase().into(),
        }])
    }
    fn vitesse(&self, processus: bool, _annule: &AtomicBool) -> Result<vitesse::Releve, String> {
        self.appels.mesures_vitesse.lock().unwrap().push(processus);
        const GO: u64 = 1024 * 1024 * 1024;
        Ok(vitesse::Releve {
            depuis_demarrage: Some(3600),
            redemarrage_attendu: Some(true),
            memoire_totale: Some(16 * GO),
            memoire_libre: Some(GO),
            programmes: processus.then(|| {
                vec![vitesse::Programme { nom: "programme-a".into(), processus: 2, memoire: 4 * GO, processeur: 3.0 }]
            }),
            // Un plan du fabricant qui bride le processeur sur secteur, et TRIM coupé sur un SSD :
            // la mesure propose le plan Équilibré et TRIM (spec 020).
            alimentation: Some(vitesse::Alimentation {
                plan: Some("00000000-0000-0000-0000-00000000000a".into()),
                ..Default::default()
            }),
            branche: Some(true),
            plan_processeur: Some((80, 0)),
            equilibre_processeur: Some((100, 2)),
            trim_coupe: Some(true),
            disque_systeme: Some("ssd".into()),
            ..Default::default()
        })
    }
    fn icone(&self, source: &clean_core::icones::Source) -> Option<Vec<u8>> {
        self.appels.icones.lock().unwrap().push(source.clone());
        match source {
            clean_core::icones::Source::Fichier { chemin, .. } if chemin.starts_with(r"C:\Exemple") => {
                Some(b"\x89PNG\r\n\x1a\nfaux".to_vec())
            }
            _ => None,
        }
    }
    fn geste(&self, g: vitesse::Geste) -> Result<String, String> {
        self.appels.gestes.lock().unwrap().push(g);
        match g {
            vitesse::Geste::ReactiverTrim => Err("Invite refusée\u{a0}: rien n'a changé.".into()),
            _ => Ok(format!("{} : fait.", g.nom())),
        }
    }
    fn duree_demarrage(&self) -> Result<Option<clean_core::diagnostic::DureeDemarrage>, String> {
        self.appels.durees.fetch_add(1, Ordering::SeqCst);
        Ok(Some(clean_core::diagnostic::DureeDemarrage {
            demarrages: vec![clean_core::diagnostic::Demarrage {
                date: 1_700_000_000,
                duree_ms: 42_000,
                apres_session_ms: 12_000,
            }],
            ..Default::default()
        }))
    }
    fn etat_defender(&self) -> Result<clean_core::defender::EtatDefender, String> {
        Ok(clean_core::defender::EtatDefender {
            temps_reel: true,
            mode: clean_core::defender::Mode::Actif,
            age_definitions: Some(1),
            derniere_analyse: None,
        })
    }
    /// Spec 034 : une exclusion large (le profil), une ciblée ; la deuxième lecture est refusée (UAC).
    fn exclusions_defender(
        &self,
        env: clean_core::catalogue::Environnement<'_>,
    ) -> Result<Option<Vec<clean_core::defender::Exclusion>>, String> {
        use clean_core::defender::{GenreExclusion, classer};
        if self.appels.exclusions.fetch_add(1, Ordering::SeqCst) > 0 {
            return Ok(None);
        }
        Ok(Some(vec![
            classer(GenreExclusion::Chemin, r"C:\Users", env)?,
            classer(GenreExclusion::Extension, "vhdx", env)?,
        ]))
    }
    fn ports(&self) -> Result<Vec<clean_core::ports::Ecoute>, String> {
        Ok(clean_core::ports::depuis_json(serde_json::json!([
            {"protocole": "TCP", "adresse": "0.0.0.0", "port": 8080, "pid": 7, "nom": "serveur", "chemin": r"C:\Outils\serveur.exe"},
            {"protocole": "TCP", "adresse": "::", "port": 8080, "pid": 7, "nom": "serveur", "chemin": r"C:\Outils\serveur.exe"},
            {"protocole": "TCP", "adresse": "127.0.0.1", "port": 5173, "pid": 8, "nom": "node", "chemin": r"C:\Outils\node.exe"},
            {"protocole": "TCP", "adresse": "0.0.0.0", "port": 445, "pid": 4}
        ])))
    }
    /// Spec 029 : « Exemple » lancé il y a 300 jours, « Logiciel ouvert » hier.
    fn lancements(&self) -> Vec<clean_core::usage::Lancement> {
        let maintenant = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        self.programmes
            .iter()
            .filter_map(|p| {
                let jours = match p.nom.as_str() {
                    "Exemple" => 300,
                    "Logiciel ouvert" => 1,
                    _ => return None,
                };
                let exe = p.emplacement.as_ref()?.join("appli.exe");
                Some(clean_core::usage::Lancement {
                    cible: exe.display().to_string().to_lowercase(),
                    dernier: maintenant - jours * 86_400,
                    nombre: 4,
                })
            })
            .collect()
    }
    fn inscriptions_securite(&self) -> Vec<clean_core::securite::Inscription> {
        let i = |genre: &str, nom: &str, chemin: Option<&str>| clean_core::securite::Inscription {
            genre: genre.into(),
            nom: nom.into(),
            etat: 0x1000,
            chemin: chemin.map(str::to_string),
        };
        vec![
            i("AntiVirusProduct", "Défense intégrée", Some(r"C:\present\defense.exe")),
            i("AntiVirusProduct", "Antivirus Exemple", Some(r"C:\absent\av.exe")),
            i("FirewallProduct", "Antivirus Exemple", None),
        ]
    }
    fn executable_present(&self, chemin: &str) -> bool {
        chemin.contains("present")
    }
}

struct CorbeilleFactice;

impl Corbeille for CorbeilleFactice {
    fn etat(&self, volume: &str) -> io::Result<EtatCorbeille> {
        Ok(EtatCorbeille {
            volume: volume.into(),
            max: u64::MAX / 2,
            occupee: 0,
            desactivee: false,
            max_par_defaut: true,
        })
    }
    fn recycler(&self, chemins: &[PathBuf], garde: Garde) -> io::Result<Vec<ResultatRecyclage>> {
        // Seul le raccourci du dossier Démarrage factice (spec 032) part, et il est retiré du bac.
        assert!(
            chemins.iter().all(|c| {
                let t = c.to_string_lossy();
                t.contains(r"\clean-essai\") && t.contains(r"\Demarrage\")
            }),
            "BANC D’ESSAI : rien d’autre ne part à la corbeille dans ces tests"
        );
        Ok(chemins
            .iter()
            .map(|c| {
                let issue = if garde(c) {
                    fs::remove_file(c).unwrap();
                    clean_core::corbeille::Issue::Corbeille(c.clone())
                } else {
                    clean_core::corbeille::Issue::Refuse
                };
                ResultatRecyclage { chemin: c.clone(), issue }
            })
            .collect())
    }
}

struct Monde {
    racine: PathBuf,
    service: Service,
    appels: Arc<Appels>,
    installes: Arc<Mutex<Vec<String>>>,
    entrees: Arc<Mutex<Vec<Entree>>>,
}

impl Drop for Monde {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.racine);
    }
}

fn programme(id: &str, nom: &str, emplacement: Option<&Path>, desinstallation: Desinstallation) -> Programme {
    Programme {
        id: id.into(),
        origine: Origine::Utilisateur,
        cle: nom.into(),
        nom: nom.into(),
        editeur: Some("Éditeur Exemple".into()),
        version: Some("1.0".into()),
        date: None,
        date_approximative: true,
        emplacement: emplacement.map(Path::to_path_buf),
        taille_declaree: None,
        dossier_donnees: None,
        dossier_paquet: None,
        desinstallation,
        protection: None,
        lanceur: None,
        display_icon: None,
    }
}

fn entree(source: Source, nom: &str, niveau: Niveau) -> Entree {
    Entree {
        id: format!("{}:{nom}", source.nom()),
        source,
        nom: nom.into(),
        nom_affiche: nom.into(),
        commande: format!(r#""C:\Exemple\{nom}.exe""#),
        cible: Some(PathBuf::from(format!(r"C:\Exemple\{nom}.exe"))),
        cible_existe: true,
        script_inconnu: false,
        editeur: None,
        etat: Etat::Activee,
        niveau,
        conseil: String::new(),
        systeme: false,
        declencheurs: Vec::new(),
        pour_tous: source.reglable_par_clean(),
        introuvable: false,
        retrait: source.retrait(),
        commandes_retrait: Vec::new(),
        // Une tâche de votre compte ; les entrées de la machine demandent l'administrateur.
        reglage: source.reglage(source != Source::Tache && !source.reglable_par_clean()),
        verrouille: false,
    }
}

/// Une entrée dont le programme est introuvable (spec 032).
fn orpheline(source: Source, nom: &str) -> Entree {
    Entree {
        cible_existe: false,
        introuvable: true,
        commandes_retrait: vec![format!("reg delete … /v '{nom}' /f")],
        ..entree(source, nom, Niveau::Desactivable)
    }
}

fn maj(nom: &str, id: &str) -> MiseAJour {
    MiseAJour {
        nom: nom.into(),
        nom_tronque: false,
        id: id.into(),
        version: "1.0".into(),
        disponible: "2.0".into(),
        source: "winget".into(),
        explicite: false,
    }
}

fn monde() -> Monde {
    monde_avec(Vec::new())
}

/// Le monde d'essai, avec des programmes de plus dans la liste.
fn monde_avec(en_plus: Vec<Programme>) -> Monde {
    let n = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let racine = std::env::temp_dir().join("clean-essai").join(format!("entretien-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&racine);
    let local = racine.join(r"Utilisateur\AppData\Local");
    let roaming = racine.join(r"Utilisateur\AppData\Roaming");
    for d in [local.join(r"Programs\Exemple"), roaming.join("Exemple"), local.join("Ouvert")] {
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("fichier.txt"), b"contenu").unwrap();
    }
    let racine = fs::canonicalize(&racine).unwrap();
    let sans = |p: PathBuf| {
        let t = p.display().to_string();
        t.strip_prefix(r"\\?\").unwrap_or(&t).to_string()
    };
    let local = PathBuf::from(sans(racine.join(r"Utilisateur\AppData\Local")));
    let env: HashMap<String, String> = HashMap::from([
        ("USERPROFILE".to_string(), sans(racine.join("Utilisateur"))),
        ("LOCALAPPDATA".to_string(), local.display().to_string()),
        ("APPDATA".to_string(), sans(racine.join(r"Utilisateur\AppData\Roaming"))),
        ("TEMP".to_string(), local.join("Temp").display().to_string()),
    ]);
    let lire = move |n: &str| env.get(n).cloned();
    let interdits = Interdits::du_systeme();
    let catalogue = Catalogue::charger(INTEGRE, &interdits, &lire).unwrap();
    let mut service = Service::nouveau(
        interdits,
        catalogue,
        Box::new(lire),
        Box::new(CorbeilleFactice),
        Journal { chemin: racine.join(r"donnees\journal.jsonl") },
        racine.join(r"donnees\derniere-mesure.json"),
        "C:\\".to_string(),
    );
    let commande = |exe: &str| Desinstallation::Commande { exe: PathBuf::from(exe), arguments: "/x".into() };
    let mut protege = programme("hkcu:Protege", "Protégé", None, commande(r"C:\P\u.exe"));
    let mut exemple =
        programme("hkcu:Exemple", "Exemple", Some(&local.join(r"Programs\Exemple")), commande(r"C:\E\u.exe"));
    exemple.display_icon = Some(r#""C:\Exemple\exemple.exe",0"#.into());
    let mut ouvert = programme("hkcu:Ouvert", "Logiciel ouvert", Some(&local.join("Ouvert")), commande(r"C:\O\u.exe"));
    ouvert.display_icon = Some(r"C:\Exemple\ouvert.exe".into());
    protege.protection = Some(Protection::NecessaireAClean);
    let programmes = vec![
        exemple,
        ouvert,
        protege,
        programme("hkcu:Rien", "Sans commande", None, Desinstallation::Parametres { raison: "aucune".into() }),
    ]
    .into_iter()
    .chain(en_plus)
    .collect::<Vec<_>>();
    let appels = Arc::new(Appels::default());
    let entrees = Arc::new(Mutex::new(vec![
        entree(Source::HkcuRun, "Moi", Niveau::Desactivable),
        entree(Source::HklmRun, "Machine", Niveau::Desactivable),
        entree(Source::Tache, "Tache", Niveau::AVousDeVoir),
    ]));
    let installes = Arc::new(Mutex::new(programmes.iter().map(|p| p.id.clone()).collect::<Vec<_>>()));
    let dossier_demarrage = racine.join("Demarrage");
    fs::create_dir_all(&dossier_demarrage).unwrap();
    service.systeme = Box::new(FauxWindows {
        appels: Arc::clone(&appels),
        programmes,
        installes: Arc::clone(&installes),
        entrees: Arc::clone(&entrees),
        analyse: Analyse {
            mises_a_jour: vec![
                maj("App Installer", "Microsoft.AppInstaller"),
                maj("Éditeur de texte", "Exemple.Editeur"),
                maj("Logiciel ouvert", "Exemple.Ouvert"),
                maj("Exemple Desktop Runtime", "Exemple.Runtime"),
                maj("Encore ouvert", "Exemple.Verrouille"),
            ],
            illisibles: 1,
            versions_inconnues: Some(3),
            illisible: false,
        },
        echecs: HashMap::from([
            ("Exemple.Verrouille".to_string(), 0x8A15_0101),
            ("Exemple.Runtime".to_string(), 0x8A15_010B),
        ]),
        en_cours: vec![local.join(r"Ouvert\ouvert.exe")],
        run: Arc::new(Mutex::new(Vec::new())),
        dossier_demarrage,
    });
    Monde { racine, service, appels, installes, entrees }
}

#[test]
fn ouvrir_les_ecrans_ne_cherche_rien_sur_le_reseau() {
    let m = monde();
    let _ = m.service.bilan();
    let _ = m.service.programmes();
    let _ = m.service.demarrage().unwrap();
    let _ = m.service.sante_disques().unwrap();
    assert_eq!(m.appels.recherches_logiciels.load(Ordering::SeqCst), 0);
    assert_eq!(m.appels.recherches_pilotes.load(Ordering::SeqCst), 0);
    assert_eq!(m.service.bilan().logiciels_cherches_le, None, "« Pas encore cherchées »");
}

#[test]
fn sante_en_alerte_sans_note() {
    let m = monde();
    let s = m.service.sante_disques().unwrap();
    assert!(s[0].alerte && s[0].phrase.contains("Sauvegardez"));
}

#[test]
fn les_anciennes_versions_viennent_avec_la_liste() {
    let version = |id: &str, nom: &str, v: &str| {
        let exe = Desinstallation::Commande { exe: PathBuf::from(r"C:\A\u.exe"), arguments: "/x".into() };
        let mut p = programme(id, nom, None, exe);
        p.version = Some(v.into());
        p
    };
    let m = monde_avec(vec![
        version("hklm:A26", "Atelier 2026", "27.11"),
        version("hklm:A27", "Atelier 2027", "28.0"),
        version("hklm:P1", "Petit outil", "1.2"),
        version("hklm:P2", "Petit outil", "1.10"),
    ]);
    let liste = m.service.programmes();
    let ancienne = |id: &str| liste.programmes.iter().find(|p| p.id == id).unwrap().ancienne.clone();
    let a = ancienne("hklm:A26").expect("Atelier 2026 est une ancienne version");
    assert_eq!((a.recente_id.as_str(), a.recente.as_str()), ("hklm:A27", "Atelier 2027 28.0"));
    assert_eq!(a.niveau, clean_core::anciennes::Niveau::AVerifier, "famille inconnue");
    assert!(!a.conseil.is_empty());
    assert_eq!(ancienne("hklm:P1").unwrap().recente, "Petit outil 1.10", "1.10 est plus récent que 1.2");
    for id in ["hklm:A27", "hklm:P2", "hkcu:Exemple", "hkcu:Protege"] {
        assert!(ancienne(id).is_none(), "{id}");
    }
    // Une ancienne version se désinstalle comme les autres : par l'assistant de l'éditeur.
    m.service.desinstaller_programme("hklm:A26").unwrap();
    assert_eq!(*m.appels.desinstallations.lock().unwrap(), ["hklm:A26"]);
}

#[test]
fn desinstaller_seulement_ce_que_la_liste_permet() {
    let m = monde();
    let liste = m.service.programmes();
    assert_eq!(liste.programmes.len(), 4);
    let protege = liste.programmes.iter().find(|p| p.id == "hkcu:Protege").unwrap();
    assert!(protege.refus.is_some() && protege.geste.is_none());
    assert!(m.service.desinstaller_programme("hkcu:Protege").is_err());
    assert!(m.service.desinstaller_programme("hkcu:Rien").is_err());
    assert!(m.service.desinstaller_programme("hkcu:Inconnu").is_err());
    assert!(m.service.desinstaller_programme(r"C:\Windows\System32\cmd.exe").is_err());
    assert!(m.appels.desinstallations.lock().unwrap().is_empty(), "aucun refus ne lance quoi que ce soit");
    assert!(m.service.restes_programme("hkcu:Exemple").is_err(), "pas de restes tant qu'il est installé");

    let d = m.service.desinstaller_programme("hkcu:Exemple").unwrap();
    assert!(!d.encore_installe);
    assert_eq!(d.message.as_deref(), Some("terminé"));
    assert_eq!(*m.appels.desinstallations.lock().unwrap(), ["hkcu:Exemple"]);
    assert!(!m.service.verifier_programme("hkcu:Exemple").unwrap());
    let journal = m.service.journal();
    assert_eq!(journal.iter().filter(|e| e.action == "desinstalle").count(), 1, "noté une seule fois");
}

#[test]
fn restes_avec_apercu_et_refus() {
    let m = monde();
    let _ = m.service.programmes();
    m.installes.lock().unwrap().retain(|i| i != "hkcu:Exemple");
    let restes = m.service.restes_programme("hkcu:Exemple").unwrap();
    let installation = restes.iter().find(|r| r.chemin.ends_with(r"Programs\Exemple")).unwrap();
    assert!(installation.coche && installation.deplacable, "l'ancien dossier d'installation est coché d'office");
    let reglages = restes.iter().find(|r| r.chemin.ends_with(r"Roaming\Exemple")).unwrap();
    assert!(!reglages.coche, "un dossier trouvé par son nom n'est jamais coché d'office");
    assert!(!restes.iter().any(|r| r.chemin.ends_with("Ouvert")), "jamais le dossier d'un autre programme");

    let apercu = m.service.preparer_restes("hkcu:Exemple", std::slice::from_ref(&installation.cle)).unwrap();
    assert_eq!(apercu.groupes.len(), 1);
    assert!(apercu.groupes[0].refus.is_none());
    assert!(apercu.taille > 0);
    assert!(m.service.preparer_restes("hkcu:Exemple", &["cle-inventee".into()]).is_err());
    assert!(
        m.service.preparer_restes("hkcu:Ouvert", std::slice::from_ref(&installation.cle)).is_err(),
        "clé d'un autre programme"
    );
    assert!(m.service.preparer_restes("hkcu:Exemple", &[]).is_err());
}

#[test]
fn demarrage_regle_seulement_les_entrees_de_l_utilisateur() {
    let m = monde();
    let vue = m.service.demarrage().unwrap();
    assert_eq!(vue.actives, 3);
    let moi = vue.entrees.iter().find(|e| e.entree.id == "hkcu-run:Moi").unwrap();
    assert!(moi.reglable && moi.ailleurs.is_none());
    // Spec 036 : les entrées de la machine se règlent aussi, mais par l'invite de Windows.
    let machine = vue.entrees.iter().find(|e| e.entree.id == "hklm-run:Machine").unwrap();
    assert!(machine.reglable && machine.entree.reglage == demarrage::Reglage::Administrateur);

    assert!(m.service.regler_demarrage("hklm-run:Machine", false).is_err(), "jamais sans l'invite");
    assert!(m.service.regler_demarrage("hkcu-run:Absent", false).is_err());
    assert!(m.service.regler_demarrage("n-importe-quoi", false).is_err());
    assert!(m.appels.reglages.lock().unwrap().is_empty());

    assert_eq!(m.service.regler_demarrage("hkcu-run:Moi", false).unwrap(), Etat::Desactivee);
    assert_eq!(*m.appels.reglages.lock().unwrap(), [("hkcu-run:Moi".to_string(), false)]);
    let journal = m.service.journal();
    assert_eq!(journal[0].action, "demarrage-desactive");
    assert_eq!(journal[0].nom, "Moi");
    let lignes = Journal { chemin: m.racine.join(r"donnees\journal.jsonl") }.lire().unwrap();
    assert_eq!(lignes[0]["avant"], "02000000", "la valeur d'avant est gardée");
}

#[test]
fn tache_de_votre_compte_reglee_sans_droits() {
    let m = monde();
    assert_eq!(m.service.regler_demarrage("tache:Tache", false).unwrap(), Etat::Desactivee);
    assert_eq!(*m.appels.reglages.lock().unwrap(), [("tache:Tache".to_string(), false)]);
    assert_eq!(m.service.journal()[0].action, "demarrage-desactive");
    // Windows refuse : l'erreur le dit, rien n'est noté, et l'invite n'est pas lancée d'office.
    m.appels.tache_refusee.store(true, Ordering::SeqCst);
    let err = m.service.regler_demarrage("tache:Tache", true).unwrap_err();
    assert!(err.contains("Windows a refusé"), "{err}");
    assert!(m.appels.eleve_demarrage.lock().unwrap().is_empty());
    assert_eq!(m.service.journal().len(), 1);
}

#[test]
fn entree_de_la_machine_par_l_invite() {
    let m = monde();
    let lot = m.service.regler_demarrage_eleve(&["hklm-run:Machine".into(), "hkcu-run:Moi".into()], false).unwrap();
    assert_eq!(lot.faits, ["hklm-run:Machine"]);
    assert_eq!(lot.refus.len(), 1, "votre entrée ne passe pas par l'invite");
    assert_eq!(*m.appels.eleve_demarrage.lock().unwrap(), [(vec!["hklm-run:Machine".to_string()], false)]);
    let lignes = Journal { chemin: m.racine.join(r"donnees\journal.jsonl") }.lire().unwrap();
    assert_eq!(lignes[0]["entree"], "hklm-run:Machine");
    assert_eq!(lignes[0]["avant"], "02000000");

    // Invite refusée : rien ne change, rien n'est noté.
    m.appels.refuser_invite.store(true, Ordering::SeqCst);
    let lot = m.service.regler_demarrage_eleve(&["hklm-run:Machine".into()], true).unwrap();
    assert!(lot.invite_refusee && lot.faits.is_empty());
    assert_eq!(m.service.journal().len(), 1);
}

#[test]
fn lot_conseille_puis_tout_reactiver() {
    let m = monde();
    m.entrees
        .lock()
        .unwrap()
        .push(Entree { verrouille: true, ..entree(Source::HklmRun, "Verrou", Niveau::Desactivable) });
    let lot = m.service.lot_demarrage(false).unwrap();
    // Les deux désactivables réglables ; la tâche « à vous de voir » et l'entrée verrouillée restent.
    let mut faits = lot.faits.clone();
    faits.sort();
    assert_eq!(faits, ["hkcu-run:Moi", "hklm-run:Machine"]);
    assert_eq!(m.appels.eleve_demarrage.lock().unwrap().len(), 1, "une seule invite pour le lot");
    let vue = m.service.demarrage().unwrap();
    let mut a_reactiver = vue.a_reactiver.clone();
    a_reactiver.sort();
    assert_eq!(a_reactiver, ["hkcu-run:Moi", "hklm-run:Machine"]);

    let lot = m.service.lot_demarrage(true).unwrap();
    assert_eq!(lot.faits.len(), 2);
    assert!(m.service.demarrage().unwrap().a_reactiver.is_empty());
    assert!(m.entrees.lock().unwrap().iter().all(|e| e.etat == Etat::Activee));
}

#[test]
fn reactive_toute_seule() {
    let m = monde();
    m.service.regler_demarrage("hkcu-run:Moi", false).unwrap();
    assert!(!m.service.demarrage().unwrap().entrees.iter().any(|e| e.reactive_seul));
    // Le programme se remet lui-même au démarrage, sans passer par Clean.
    m.entrees.lock().unwrap()[0].etat = Etat::Activee;
    let vue = m.service.demarrage().unwrap();
    assert!(vue.entrees.iter().find(|e| e.entree.id == "hkcu-run:Moi").unwrap().reactive_seul);
    // Réactivée par Clean : plus « toute seule ».
    m.service.regler_demarrage("hkcu-run:Moi", true).unwrap();
    assert!(!m.service.demarrage().unwrap().entrees.iter().any(|e| e.reactive_seul));
}

#[test]
fn mises_a_jour_au_clic_une_a_une() {
    let m = monde();
    assert!(
        m.service.mettre_a_jour_logiciels(&["Exemple.Editeur".into()], true, &|_| {}).is_err(),
        "pas avant une recherche"
    );
    let vue = m.service.chercher_logiciels(false).unwrap();
    assert_eq!(m.appels.recherches_logiciels.load(Ordering::SeqCst), 1);
    let ligne = |id: &str| vue.logiciels.iter().find(|l| l.mise_a_jour.id == id).unwrap();
    assert!(ligne("Exemple.Editeur").coche);
    assert!(ligne("Exemple.Ouvert").ouvert && !ligne("Exemple.Ouvert").coche, "un programme ouvert n'est pas coché");
    assert!(ligne("Exemple.Runtime").a_cocher_soi_meme && !ligne("Exemple.Runtime").coche);
    assert_eq!(vue.illisibles, 1);

    assert!(
        m.service.mettre_a_jour_logiciels(&["Exemple.Editeur".into()], false, &|_| {}).is_err(),
        "licence obligatoire"
    );
    assert!(m.service.mettre_a_jour_logiciels(&["Exemple.Invente".into()], true, &|_| {}).is_err());
    assert!(m.appels.mises_a_jour.lock().unwrap().is_empty());

    let etapes = Mutex::new(Vec::new());
    let ids = ["Microsoft.AppInstaller", "Exemple.Editeur", "Exemple.Verrouille"].map(String::from);
    let resume = m
        .service
        .mettre_a_jour_logiciels(&ids, true, &|e| etapes.lock().unwrap().push((e.id.clone(), e.etat)))
        .unwrap();
    let faites: Vec<String> = m.appels.mises_a_jour.lock().unwrap().iter().map(|(i, _)| i.clone()).collect();
    assert_eq!(faites, ["Exemple.Editeur", "Exemple.Verrouille", "Microsoft.AppInstaller"], "App Installer en dernier");
    assert!(m.appels.mises_a_jour.lock().unwrap().iter().all(|(_, licence)| *licence));
    assert_eq!(resume.faites, 2);
    assert_eq!(resume.ouverts, ["Exemple.Verrouille"]);
    assert_eq!(etapes.lock().unwrap().len(), 6, "en cours puis issue, pour chacune");
    assert_eq!(m.service.journal().iter().filter(|e| e.action == "mis-a-jour").count(), 3);
}

/// Un installateur qui redémarre le PC (0x8A15010B) arrête la file : aucun autre n'est lancé.
#[test]
fn un_installateur_qui_redemarre_arrete_la_file() {
    let m = monde();
    m.service.chercher_logiciels(false).unwrap();
    let ids = ["Exemple.Runtime", "Exemple.Editeur", "Microsoft.AppInstaller"].map(String::from);
    let etapes = Mutex::new(Vec::new());
    let resume = m
        .service
        .mettre_a_jour_logiciels(&ids, true, &|e| etapes.lock().unwrap().push((e.id.clone(), e.etat)))
        .unwrap();
    let lancees: Vec<String> = m.appels.mises_a_jour.lock().unwrap().iter().map(|(i, _)| i.clone()).collect();
    assert_eq!(lancees, ["Exemple.Runtime"]);
    assert!(resume.redemarre);
    assert_eq!((resume.faites, resume.non_lancees), (0, 2));
    let etapes = etapes.lock().unwrap();
    assert!(etapes.contains(&("Exemple.Editeur".to_string(), "non-lancee")));
    assert!(etapes.contains(&("Microsoft.AppInstaller".to_string(), "non-lancee")));
}

#[test]
fn ne_plus_proposer_dans_les_reglages() {
    let m = monde();
    m.service.ne_plus_proposer("Exemple.Editeur", true).unwrap();
    assert_eq!(m.service.reglages().ne_plus_proposer, ["Exemple.Editeur"]);
    let vue = m.service.chercher_logiciels(false).unwrap();
    assert!(vue.ecartes.iter().any(|l| l.mise_a_jour.id == "Exemple.Editeur" && !l.coche));
    assert!(!vue.logiciels.iter().any(|l| l.mise_a_jour.id == "Exemple.Editeur"));
    assert!(m.service.ne_plus_proposer("pas un id; calc", true).is_err());
    m.service.ne_plus_proposer("Exemple.Editeur", false).unwrap();
    assert!(m.service.reglages().ne_plus_proposer.is_empty());
}

#[test]
fn le_faux_ne_touche_que_son_bac() {
    let m = monde();
    // La racine est canonique (nom long) ; %TEMP% peut être en nom court (RUNNER~1 sur la CI).
    let temp = fs::canonicalize(std::env::temp_dir()).unwrap();
    assert!(chemins::est_strictement_dans(&m.racine, &temp));
    let _ = demarrage::PARAMETRES_DEMARRAGE;
}

/// Une seule recherche, une seule désinstallation à la fois ; le drapeau retombe tout seul.
/// L'écran « Vitesse » mesure et ne règle rien : aucune désinstallation, aucun réglage, aucune
/// mise à jour ; le démarrage vient de la liste de la 011 ; « Non lu » là où rien n'a été lu.
#[test]
fn la_vitesse_mesure_sans_rien_regler() {
    let m = monde();
    let v = m.service.vitesse(true).unwrap();
    assert!(v.processus);
    let id = |id: &str| v.constats.iter().find(|c| c.id == id).unwrap();
    assert_eq!(id("redemarrage").verdict, Verdict::ARegler, "mise à jour en attente");
    assert_eq!(id("memoire").verdict, Verdict::ARegler, "94 %, 1 Go disponible");
    assert_eq!(id("memoire").programmes[0].nom, "programme-a");
    assert_eq!(id("antivirus").verdict, Verdict::NonLu, "rien lu : jamais « En ordre »");
    assert_eq!(v.a_regler, v.constats.iter().filter(|c| c.verdict == Verdict::ARegler).count());
    let desactivables = m.service.demarrage().unwrap().desactivables;
    assert_eq!(id("demarrage").verdict, if desactivables > 0 { Verdict::AVousDeVoir } else { Verdict::EnOrdre });
    // Sans les processus (bilan) : pas de point Processeur.
    let b = m.service.vitesse(false).unwrap();
    assert!(b.constats.iter().all(|c| c.id != "processeur"));
    assert_eq!(*m.appels.mesures_vitesse.lock().unwrap(), [true, false]);
    assert!(m.appels.desinstallations.lock().unwrap().is_empty());
    assert!(m.appels.reglages.lock().unwrap().is_empty());
    assert!(m.appels.mises_a_jour.lock().unwrap().is_empty());
    assert_eq!(m.appels.recherches_logiciels.load(Ordering::SeqCst), 0);
    assert_eq!(m.appels.recherches_pilotes.load(Ordering::SeqCst), 0);
    assert!(m.appels.gestes.lock().unwrap().is_empty(), "mesurer ne fait aucun geste");
    assert_eq!(m.appels.durees.load(Ordering::SeqCst), 0, "ni aucune invite");
}

/// Spec 020, lot E : la fenêtre ne peut demander qu'un geste proposé par la dernière mesure ; fait,
/// il est noté au journal et n'est plus proposé ; un échec est noté et reste proposé.
#[test]
fn les_gestes_ne_viennent_que_de_la_derniere_mesure() {
    use clean_core::vitesse::Geste;
    let m = monde();
    // Avant toute mesure : rien n'est proposé.
    assert!(m.service.faire_geste(Geste::PlanEquilibre).unwrap_err().contains("mesurez de nouveau"));
    assert!(m.appels.gestes.lock().unwrap().is_empty());
    let v = m.service.vitesse(true).unwrap();
    let propose = |id: &str| v.constats.iter().find(|c| c.id == id).and_then(|c| c.geste.as_ref()).map(|g| g.id);
    assert_eq!(propose("alimentation"), Some(Geste::PlanEquilibre));
    assert_eq!(propose("optimisation"), Some(Geste::ReactiverTrim));
    // Pas proposé par cette mesure : refusé sans appel au système.
    assert!(m.service.faire_geste(Geste::AnalyseDefender).is_err());
    // Proposé : fait, noté, puis plus proposé.
    assert_eq!(m.service.faire_geste(Geste::PlanEquilibre).unwrap(), "Plan d'alimentation : fait.");
    assert!(m.service.faire_geste(Geste::PlanEquilibre).is_err(), "une seule fois par mesure");
    // L'invite refusée : noté comme un échec, toujours proposé.
    assert!(m.service.faire_geste(Geste::ReactiverTrim).unwrap_err().starts_with("Invite refusée"));
    assert!(m.service.faire_geste(Geste::ReactiverTrim).is_err());
    assert_eq!(*m.appels.gestes.lock().unwrap(), [Geste::PlanEquilibre, Geste::ReactiverTrim, Geste::ReactiverTrim]);
    let journal = m.service.journal();
    let gestes: Vec<_> = journal.iter().filter(|e| e.action == "geste").collect();
    assert_eq!(gestes.len(), 3);
    assert_eq!(gestes[2].nom, "Plan d'alimentation");
    assert_eq!(gestes[2].detail.as_deref(), Some("Plan d'alimentation : fait."));
    assert!(gestes[0].detail.as_deref().unwrap().starts_with("Échec\u{a0}: Invite refusée"));
    assert!(m.appels.desinstallations.lock().unwrap().is_empty());
    assert!(m.appels.reglages.lock().unwrap().is_empty());
    // Une nouvelle mesure propose de nouveau ce qui reste à régler.
    m.service.vitesse(true).unwrap();
    assert!(m.service.faire_geste(Geste::PlanEquilibre).is_ok());
}

/// Spec 020, lot D : la durée du démarrage n'est lue qu'à la demande.
#[test]
fn la_duree_du_demarrage_est_lue_a_la_demande() {
    let m = monde();
    let d = m.service.duree_demarrage().unwrap().unwrap();
    assert_eq!(d.demarrages[0].duree_ms, 42_000);
    assert_eq!(m.appels.durees.load(Ordering::SeqCst), 1);
    assert!(m.service.journal().is_empty(), "une lecture n'est pas notée au journal");
}

#[test]
fn une_seule_operation_a_la_fois() {
    use clean_app::systeme::EtatEntretien;
    let etat = EtatEntretien::default();
    let premiere = EtatEntretien::occuper(&etat.recherche_logiciels, "déjà").unwrap();
    assert_eq!(EtatEntretien::occuper(&etat.recherche_logiciels, "déjà").err().as_deref(), Some("déjà"));
    assert!(EtatEntretien::occuper(&etat.recherche_pilotes, "déjà").is_ok(), "drapeaux séparés");
    drop(premiere);
    assert!(EtatEntretien::occuper(&etat.recherche_logiciels, "déjà").is_ok());
}

/// Spec 019 : chaque ligne des programmes, des logiciels et du démarrage porte sa catégorie.
#[test]
fn chaque_ligne_porte_sa_categorie() {
    let m = monde();
    let programmes = m.service.programmes();
    let categorie = |id: &str| programmes.programmes.iter().find(|p| p.id == id).unwrap().categorie;
    assert_eq!(categorie("hkcu:Exemple"), Categorie::Autre);
    assert_eq!(categorie("hkcu:Ouvert"), Categorie::Autre);
    let logiciels = m.service.chercher_logiciels(false).unwrap();
    let ligne = |id: &str| logiciels.logiciels.iter().find(|l| l.mise_a_jour.id == id).unwrap().categorie;
    assert_eq!(ligne("Microsoft.AppInstaller"), Categorie::ComposantWindows);
    assert_eq!(ligne("Exemple.Runtime"), Categorie::ComposantWindows);
    let demarrage = m.service.demarrage().unwrap();
    assert!(demarrage.entrees.iter().all(|e| e.categorie == Categorie::Autre));
    // La catégorie voyage avec la vue, en kebab-case.
    let json = serde_json::to_value(&logiciels.logiciels[0]).unwrap();
    assert_eq!(json["categorie"], "composant-windows");
}

/// Spec 018 : la fenêtre n'obtient une icône que par une clé de la dernière liste du service,
/// jamais par un chemin ; 64 clés au plus par demande ; une icône lue une seule fois.
#[test]
fn les_icones_ne_viennent_que_des_listes_du_service() {
    let m = monde();
    let png = Some(clean_core::icones::data_url(b"\x89PNG\r\n\x1a\nfaux"));
    let cles = |c: &[&str]| c.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    // Liste pas encore lue : rien.
    assert_eq!(m.service.icones(&cles(&["programme:hkcu:Exemple"])), vec![None]);
    let _ = m.service.programmes();
    assert_eq!(
        m.service.icones(&cles(&[
            "programme:hkcu:Exemple",
            "programme:hkcu:Rien",
            r"programme:C:\Exemple\exemple.exe",
            r"fichier:C:\Exemple\exemple.exe",
            "programme:",
            "sans-deux-points",
        ])),
        vec![png.clone(), None, None, None, None, None]
    );
    // Déjà lue : servie par le cache, sans relire.
    assert_eq!(m.service.icones(&cles(&["programme:hkcu:Exemple"])), vec![png.clone()]);
    assert_eq!(m.appels.icones.lock().unwrap().len(), 1);
    // 64 clés au plus : les suivantes ne rendent rien.
    let beaucoup = vec!["programme:hkcu:Exemple".to_string(); 70];
    let rendues = m.service.icones(&beaucoup);
    assert_eq!(rendues.iter().filter(|r| r.is_some()).count(), clean_core::icones::LOT);
    assert!(rendues[64..].iter().all(Option::is_none));

    // Un logiciel de winget prend l'icône du programme installé de même nom.
    let _ = m.service.chercher_logiciels(false).unwrap();
    assert_eq!(
        m.service.icones(&cles(&["logiciel:Exemple.Ouvert", "logiciel:Exemple.Inconnu"])),
        vec![png.clone(), None]
    );

    // Démarrage : l'exécutable lancé ; rien pour un hôte de Windows qui lance on ne sait quoi.
    m.entrees.lock().unwrap().push(Entree {
        commande: r"C:\Windows\System32\rundll32.exe".into(),
        cible: Some(PathBuf::from(r"C:\Windows\System32\rundll32.exe")),
        ..entree(Source::HkcuRun, "Hote", Niveau::AVousDeVoir)
    });
    assert_eq!(m.service.icones(&cles(&["demarrage:hkcu-run:Moi"])), vec![None], "liste du démarrage pas encore lue");
    let vue = m.service.demarrage().unwrap();
    let id = |nom: &str| vue.entrees.iter().find(|e| e.entree.nom == nom).unwrap().entree.id.clone();
    assert_eq!(
        m.service.icones(&[format!("demarrage:{}", id("Moi")), format!("demarrage:{}", id("Hote"))]),
        vec![png, None]
    );
}

/// Spec 029 : dernière utilisation, conseils (doublon, pas utilisé, composant) et antivirus fantôme.
#[test]
fn usage_conseils_et_inscriptions_orphelines() {
    let commande = |exe: &str| Desinstallation::Commande { exe: PathBuf::from(exe), arguments: "/x".into() };
    let mut runtime =
        programme("hkcu:Runtime", "Microsoft Visual C++ 2015-2022 Redistributable", None, commande(r"C:\R\u.exe"));
    runtime.editeur = Some("Microsoft Corporation".into());
    let m = monde_avec(vec![
        programme("hkcu:Zip1", "7-Zip 24.08", None, commande(r"C:\Z\u.exe")),
        programme("hkcu:Zip2", "WinRAR 7.0", None, commande(r"C:\W\u.exe")),
        runtime,
    ]);
    let vue = m.service.programmes();
    let p = |id: &str| vue.programmes.iter().find(|p| p.id == id).unwrap();
    let genre = |id: &str| p(id).conseil.as_ref().map(|c| serde_json::to_value(c.genre).unwrap());

    let exemple = p("hkcu:Exemple");
    assert_eq!(exemple.source_utilisation, Some("menu"));
    assert_eq!(exemple.lancements, Some(4));
    assert_eq!(genre("hkcu:Exemple"), Some(serde_json::json!("inutilise")));
    assert!(exemple.conseil.as_ref().unwrap().raison.contains("mois"));
    assert!(p("hkcu:Ouvert").derniere_utilisation.is_some());
    assert_eq!(genre("hkcu:Ouvert"), None, "utilisé hier : aucun conseil");
    assert_eq!(p("hkcu:Rien").derniere_utilisation, None, "inconnue, jamais devinée");

    assert_eq!(genre("hkcu:Zip1"), Some(serde_json::json!("doublon")));
    assert!(p("hkcu:Zip1").conseil.as_ref().unwrap().raison.contains("WinRAR 7.0"));
    assert_eq!(p("hkcu:Zip2").role.as_deref(), Some("outil de compression"));
    assert!(p("hkcu:Runtime").composant);
    assert_eq!(genre("hkcu:Runtime"), Some(serde_json::json!("garder")));

    let ins = m.service.inscriptions_securite();
    let orphelines: Vec<_> = ins.iter().filter(|i| i.orpheline).collect();
    assert_eq!(orphelines.len(), 2, "{ins:?}");
    assert!(orphelines.iter().all(|i| i.nom == "Antivirus Exemple"));
    assert!(orphelines[0].commande.as_deref().unwrap().contains("Remove-CimInstance"));
    let defense = ins.iter().find(|i| i.nom == "Défense intégrée").unwrap();
    assert!(!defense.orpheline && defense.commande.is_none());
    assert_eq!(defense.etat, "Actif");
}

// ---------------------------------------------------------------------------------------------
// Entrées de démarrage orphelines (spec 032, ADR 0013)
// ---------------------------------------------------------------------------------------------

#[test]
fn retrait_note_au_journal_puis_remis_a_l_identique() {
    let m = monde();
    m.entrees.lock().unwrap().push(orpheline(Source::HkcuRun, "Ancien"));
    let valeur = ValeurRun {
        nom: "Ancien".into(),
        genre: 2,
        donnees: "250041007000700044006100740061002500".into(),
        approbation: Some("030000000000000000000000".into()),
    };
    m.service.systeme.remettre_valeur_run(&valeur).unwrap();
    m.appels.remises_run.lock().unwrap().clear();

    let vue = m.service.demarrage().unwrap();
    let e = vue.entrees.iter().find(|e| e.entree.id == "hkcu-run:Ancien").unwrap();
    assert!(e.entree.introuvable && e.entree.retrait == Retrait::Clean);

    let message = m.service.retirer_demarrage("hkcu-run:Ancien").unwrap();
    assert!(message.contains("de quoi la remettre"), "{message}");
    assert_eq!(*m.appels.retraits_run.lock().unwrap(), ["Ancien"]);
    // Noté avant le retrait, avec le type et les octets exacts.
    let lignes = m.service.journal.lire().unwrap();
    let l = lignes.iter().find(|l| l["action"] == "demarrage-retire").unwrap();
    assert_eq!(l["valeur"]["genre"], 2);
    assert_eq!(l["valeur"]["donnees"], valeur.donnees);
    assert_eq!(l["valeur"]["approbation"], "030000000000000000000000");

    let vue = m.service.demarrage().unwrap();
    assert_eq!(vue.retirees.len(), 1);
    assert!(vue.retirees[0].remettable);
    m.service.remettre_demarrage("hkcu-run:Ancien").unwrap();
    assert_eq!(m.service.systeme.lire_valeur_run("Ancien"), Some(valeur));
    assert!(m.service.demarrage().unwrap().retirees.is_empty());
    // Déjà remise : rien à refaire.
    assert!(m.service.remettre_demarrage("hkcu-run:Ancien").is_err());
}

#[test]
fn remise_refusee_si_le_nom_est_pris() {
    let m = monde();
    m.entrees.lock().unwrap().push(orpheline(Source::HkcuRun, "Ancien"));
    let valeur = ValeurRun { nom: "Ancien".into(), genre: 1, donnees: "4100".into(), approbation: None };
    m.service.systeme.remettre_valeur_run(&valeur).unwrap();
    m.service.demarrage().unwrap();
    m.service.retirer_demarrage("hkcu-run:Ancien").unwrap();
    // Le programme réinstallé a recréé son entrée.
    let nouvelle = ValeurRun { donnees: "4200".into(), ..valeur };
    m.service.systeme.remettre_valeur_run(&nouvelle).unwrap();
    let erreur = m.service.remettre_demarrage("hkcu-run:Ancien").unwrap_err();
    assert!(erreur.contains("existe déjà"), "{erreur}");
    assert_eq!(m.service.systeme.lire_valeur_run("Ancien"), Some(nouvelle), "rien n’est écrasé");
}

#[test]
fn retrait_refuse_si_le_programme_revient_ou_si_l_entree_change() {
    let m = monde();
    m.entrees.lock().unwrap().push(orpheline(Source::HkcuRun, "Ancien"));
    let valeur = ValeurRun { nom: "Ancien".into(), genre: 1, donnees: "4100".into(), approbation: None };
    m.service.systeme.remettre_valeur_run(&valeur).unwrap();
    m.service.demarrage().unwrap();

    // Le programme est revenu entre la liste et le clic.
    for e in m.entrees.lock().unwrap().iter_mut().filter(|e| e.nom == "Ancien") {
        e.cible_existe = true;
        e.introuvable = false;
    }
    let erreur = m.service.retirer_demarrage("hkcu-run:Ancien").unwrap_err();
    assert!(erreur.contains("de nouveau là"), "{erreur}");

    // L'entrée a changé de commande.
    for e in m.entrees.lock().unwrap().iter_mut().filter(|e| e.nom == "Ancien") {
        e.cible_existe = false;
        e.introuvable = true;
        e.commande = r#""C:\Autre\x.exe""#.into();
    }
    let erreur = m.service.retirer_demarrage("hkcu-run:Ancien").unwrap_err();
    assert!(erreur.contains("a changé"), "{erreur}");
    assert!(m.appels.retraits_run.lock().unwrap().is_empty());
    assert!(m.service.journal.lire().unwrap_or_default().iter().all(|l| l["action"] != "demarrage-retire"));
}

#[test]
fn retrait_refuse_hors_des_entrees_de_l_utilisateur() {
    let m = monde();
    m.entrees.lock().unwrap().push(orpheline(Source::HklmRun, "Commun"));
    m.entrees.lock().unwrap().push(orpheline(Source::Tache, r"\Editeur\Maj"));
    m.service.demarrage().unwrap();
    for id in ["hklm-run:Commun", r"tache:\Editeur\Maj", "strategie:x", "inconnue:x", "sans-deux-points"] {
        assert!(m.service.retirer_demarrage(id).is_err(), "{id}");
    }
    // Une entrée dont le programme existe n'est jamais retirée.
    assert!(m.service.retirer_demarrage("hkcu-run:Moi").is_err());
    assert!(m.appels.retraits_run.lock().unwrap().is_empty());
}

#[test]
fn raccourci_orphelin_a_la_corbeille() {
    let m = monde();
    let dossier = m.racine.join("Demarrage");
    fs::write(dossier.join("Ancien.lnk"), b"raccourci").unwrap();
    fs::write(dossier.join("Autre.lnk"), b"raccourci").unwrap();
    m.entrees.lock().unwrap().push(orpheline(Source::HkcuDossier, "Ancien.lnk"));
    m.service.demarrage().unwrap();
    let message = m.service.retirer_demarrage("hkcu-dossier:Ancien.lnk").unwrap();
    assert!(message.contains("corbeille"), "{message}");
    assert!(!dossier.join("Ancien.lnk").exists());
    assert!(dossier.join("Autre.lnk").exists(), "seul le raccourci visé part");
    let vue = m.service.demarrage().unwrap();
    assert!(!vue.retirees[0].remettable, "un raccourci se remet depuis la corbeille");
}

/// Spec 034 : les lectures de l'écran Sécurité passent par Windows (faux ici), comptent au Bilan
/// seulement une fois faites ; une invite refusée ne lit rien ; une clé inconnue est refusée.
#[test]
fn securite_lectures_et_bilan() {
    let m = monde();
    assert_eq!(m.service.bilan().securite, None, "rien avant une lecture");
    let d = m.service.etat_defender();
    assert!(d.etat.is_some_and(|e| e.temps_reel));
    let e = m.service.lire_exclusions().unwrap().unwrap();
    assert_eq!(e.larges, 1);
    assert_eq!(e.exclusions[0].classe, clean_core::defender::Classe::Large);
    assert!(e.exclusions[0].commandes[0].starts_with("Remove-MpPreference -ExclusionPath"));
    assert!(m.service.lire_exclusions().unwrap().is_none(), "invite refusée");
    let p = m.service.ports().unwrap();
    assert_eq!(p.programmes_reseau, 1);
    assert_eq!((p.ecoutes[0].port, p.ecoutes[0].reseau, p.ecoutes[0].systeme), (8080, true, false));
    // Spec 037 : un avis par écoute, « À vérifier » en tête, conseils sans fermeture forcée.
    use clean_core::ports::Verdict;
    let verdicts: Vec<(u16, Verdict)> = p.ecoutes.iter().map(|e| (e.port, e.avis.verdict)).collect();
    assert_eq!(verdicts, [(8080, Verdict::AVerifier), (5173, Verdict::Attendu), (445, Verdict::Normal)]);
    assert!(p.ecoutes[0].avis.conseils.iter().any(|c| c.contains("Fin de tâche")));
    assert_eq!(p.ecoutes[2].avis.titre, "Partage de fichiers (SMB)");
    let b = m.service.bilan().securite.unwrap();
    assert_eq!((b.secrets, b.exclusions_larges, b.programmes_reseau), (None, Some(1), Some(1)));
    assert!(m.service.fichier_securite("s0").is_err());
    assert!(m.service.fichier_securite("p999").is_err());
    assert!(m.service.fichier_securite(r"C:\Windows").is_err());
}
