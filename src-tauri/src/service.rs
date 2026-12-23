//! Ce que la fenêtre peut demander au cœur, sans rien savoir de Tauri : testable avec une
//! corbeille factice.
//!
//! Règle d'or : la fenêtre ne transmet jamais un chemin. Elle nomme des règles, reçoit un
//! aperçu identifié, et ne peut faire exécuter que cet aperçu, une seule fois.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use clean_core::apercu::{self, Apercu};
use clean_core::catalogue::{self, Catalogue, Famille, Niveau, Perimetre};
use clean_core::chemins::Interdits;
use clean_core::corbeille::{self, Corbeille, EtatCorbeille, Prevision};
use clean_core::fermeture::{self, Cible, Fermeture};
use clean_core::journal::Journal;
use clean_core::mesure::mesurer_emplacement_rapide;
use clean_core::reglages::{self, Reglages};
use clean_core::virtuels::{self, Outils};

/// Attente des programmes priés de se fermer (spec 023, ADR 0011).
pub const ATTENTE_FERMETURE: Duration = Duration::from_secs(8);

/// Un aperçu sert une fois, et dans les dix minutes.
pub const VALIDITE_APERCU: Duration = Duration::from_secs(10 * 60);
/// La confirmation du vidage de la corbeille vaut deux minutes.
pub const VALIDITE_JETON: Duration = Duration::from_secs(2 * 60);

pub type Env = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;
/// Le sélecteur de dossiers : un titre et la fenêtre parente (HWND) ; `None` si l'utilisateur annule.
pub type Selecteur = Box<dyn Fn(&str, Option<isize>) -> io::Result<Option<std::path::PathBuf>> + Send + Sync>;

// ---------------------------------------------------------------------------------------------
// Ce que reçoit la fenêtre
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct RegleVue {
    pub id: String,
    pub nom: String,
    pub famille: Famille,
    pub niveau: Niveau,
    /// Ce que c'est, en une phrase (spec 028).
    pub explication: Option<String>,
    pub consequence: String,
    /// Texte du bouton qui ouvre l'outil concerné (lanceur de jeux), s'il y en a un.
    pub lien_texte: Option<String>,
    /// Disques virtuels (spec 008) : pas de case, un bouton « Compacter… » par disque.
    pub compacter: bool,
    /// Ses emplacements sont des dossiers de projets, en cours ou dormants (spec 042).
    pub projets: bool,
    /// Outil partagé par les projets : traité comme eux tant que l'un d'eux est en cours (spec 042).
    pub sert_aux_projets: bool,
}

/// Ce qu'on sait d'un disque virtuel au moment de la mesure.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VirtuelMesure {
    /// `wsl:{GUID}` ou `docker` : ce que la fenêtre renvoie pour préparer le compactage.
    pub id: String,
    /// Espace utilisé à l'intérieur, lu seulement si la distribution (ou Docker) tourne déjà.
    pub utilise: Option<u64>,
    pub en_cours: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EmplacementMesure {
    /// Identifiant opaque pour choisir cet emplacement seul (jamais un chemin).
    #[serde(default)]
    pub cle: String,
    pub chemin: String,
    #[serde(default)]
    pub libelle: Option<String>,
    pub taille: u64,
    pub fichiers: u64,
    pub modifie: Option<u64>,
    /// Montré, jamais proposé.
    #[serde(default)]
    pub information: bool,
    /// Dernière modification du projet voisin, et s'il dort depuis plus que le délai réglé.
    #[serde(default)]
    pub projet_modifie: Option<u64>,
    #[serde(default)]
    pub dormant: bool,
    /// Date propre (dernière partie d'un jeu).
    #[serde(default)]
    pub date: Option<u64>,
    /// Un lien ouvre l'outil concerné pour cet emplacement (désinstaller ce jeu avec Steam).
    #[serde(default)]
    pub lien: bool,
    /// Disque virtuel (spec 008).
    #[serde(default)]
    pub virtuel: Option<VirtuelMesure>,
    /// Dernière utilisation (distribution WSL, spec 035).
    #[serde(default)]
    pub utilise_le: Option<u64>,
    /// Commandes à copier et à lancer vous-même (spec 035) : Clean ne les lance jamais.
    #[serde(default)]
    pub commandes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LigneMesure {
    pub id: String,
    pub taille: u64,
    pub fichiers: u64,
    pub modifie: Option<u64>,
    pub emplacements: Vec<EmplacementMesure>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MesureSauvee {
    /// Secondes depuis 1970.
    pub horodatage: u64,
    pub duree_ms: u64,
    pub lignes: Vec<LigneMesure>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Espace {
    pub volume: String,
    pub libre: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ElementVue {
    pub chemin: String,
    pub taille: u64,
    pub fichiers: u64,
    pub dossier: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LaisseVue {
    pub chemin: String,
    pub raison: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GroupeApercu {
    pub regle: String,
    pub nom: String,
    pub emplacement: String,
    pub elements: Vec<ElementVue>,
    pub laisses: Vec<LaisseVue>,
    pub taille: u64,
    /// L'emplacement n'a pas pu être préparé (dossier interdit, disparu…).
    pub refus: Option<String>,
}

/// Un élément coché écarté à la préparation, avec sa raison (spec 031) : les autres continuent.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EcarteVue {
    pub regle: String,
    pub nom: String,
    pub cle: Option<String>,
    pub raison: String,
}

/// Un élément laissé de côté au moment de mettre à la corbeille (spec 031) : programme rouvert
/// depuis l'aperçu, copie d'un doublon qui a changé. Le reste part.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MisDeCoteVue {
    pub nom: String,
    pub chemin: String,
    pub raison: String,
}

/// Ce qui empêche toute une mise à la corbeille, typé pour la fenêtre (spec 031) : elle peut
/// refaire l'aperçu d'elle-même (`expire`) ou relancer sans l'élément `cle`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ErreurNettoyage {
    pub genre: GenreErreur,
    pub message: String,
    pub cle: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum GenreErreur {
    /// L'aperçu a plus de dix minutes : à refaire.
    Expire,
    /// L'aperçu n'existe pas ou a déjà servi.
    Introuvable,
    General,
}

impl ErreurNettoyage {
    fn new(genre: GenreErreur, message: impl Into<String>) -> Self {
        Self { genre, message: message.into(), cle: None }
    }
}

impl std::fmt::Display for ErreurNettoyage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<String> for ErreurNettoyage {
    fn from(message: String) -> Self {
        Self::new(GenreErreur::General, message)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ApercuVue {
    pub id: u64,
    /// Les éléments cochés écartés à la préparation, avec leur raison (spec 031).
    pub ecartes: Vec<EcarteVue>,
    pub groupes: Vec<GroupeApercu>,
    pub taille: u64,
    pub fichiers: u64,
    pub elements: usize,
    pub programmes: Vec<String>,
    /// Une corbeille par disque concerné (spec 042).
    pub corbeilles: Vec<CorbeilleVue>,
    /// Quand tout ne tient pas ou déborderait : la plus petite taille proposée (en Go) qui suffirait
    /// (specs 007 et 042).
    pub agrandir: Option<u32>,
    /// Ce qui empêche d'agir (programme ouvert, corbeille trop petite ou désactivée).
    pub blocages: Vec<String>,
    /// Les programmes ouverts qui bloquent, décrits (spec 023).
    pub bloquants: Vec<BloquantVue>,
    /// Préparé en laissant de côté ce que retiennent les programmes ouverts.
    pub laisser: bool,
}

/// La corbeille d'un disque concerné par l'aperçu, et ce que le lot y ferait (spec 042).
#[derive(Debug, Clone, Serialize)]
pub struct CorbeilleVue {
    #[serde(flatten)]
    pub etat: EtatCorbeille,
    /// La place que ce lot y prendrait.
    pub lot: u64,
    /// Ce lot la ferait déborder : ce que Windows supprimerait définitivement, en clair.
    pub alerte: Option<String>,
}

/// Un programme ouvert qui bloque l'aperçu (spec 023).
#[derive(Debug, Clone, Serialize)]
pub struct BloquantVue {
    pub nom: String,
    pub exemplaires: usize,
    /// Noms des règles dont il retient des éléments.
    pub regles: Vec<String>,
    pub elements: usize,
    pub taille: u64,
    /// Clean peut lui demander de se fermer (une fenêtre, ni protégé ni Clean ; ADR 0011).
    pub fermable: bool,
}

/// Avancement de la préparation d'un aperçu (spec 023) : `fait` sur `total`, pondérés par les
/// fichiers de chaque emplacement à la dernière analyse ; les fichiers déjà mesurés ; la règle
/// en cours.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AvanceeApercu {
    pub fait: u64,
    pub total: u64,
    pub fichiers: u64,
    pub nom: String,
}

/// Avancée du vidage de la corbeille (spec 025) : la place libérée sur la place occupée avant.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AvanceeVidage {
    pub fait: u64,
    pub total: u64,
}

/// Part faite : les emplacements finis, plus les fichiers comptés dans celui en cours, sans
/// atteindre son poids avant qu'il soit fini.
pub(crate) fn part_faite(faits: u64, courant: u64, comptes: u64) -> u64 {
    faits + comptes.min(courant.saturating_sub(1))
}

#[derive(Debug, Clone, Serialize)]
pub struct SauteVue {
    pub chemin: String,
    pub taille: u64,
    pub raison: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct RapportVue {
    pub deplace: u64,
    pub deplaces: usize,
    pub saute: u64,
    pub sautes: Vec<SauteVue>,
    /// Supprimés définitivement par Windows malgré tout : alerte.
    pub definitifs: Vec<String>,
    pub erreurs: Vec<String>,
    /// Déjà supprimés par leur programme avant le clic (spec 025) : ni retirés, ni refusés.
    pub disparus: usize,
    /// Laissés de côté au moment d'agir, le reste étant parti (spec 031).
    pub mis_de_cote: Vec<MisDeCoteVue>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EntreeJournal {
    pub horodatage: u64,
    pub regle: String,
    pub nom: String,
    /// « corbeille », « compacte » (spec 008), « definitif » (Docker), « desinstalle » (010),
    /// « demarrage-desactive » ou « demarrage-reactive » (011), « mis-a-jour » (012), « geste » (020).
    pub action: String,
    /// Ce qui s'est passé, en clair, pour les actions de l'entretien.
    pub detail: Option<String>,
    pub deplace: u64,
    pub saute: u64,
    /// Compactage : place rendue à Windows ; Docker : ce qu'il dit avoir retiré.
    pub libere: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DemandeVidage {
    pub jeton: u64,
    pub volume: String,
    pub taille: u64,
}

/// Avancement d'une mise à la corbeille, groupe par groupe.
#[derive(Debug, Clone, Serialize)]
pub struct Avancement {
    pub fait: usize,
    pub total: usize,
    pub nom: String,
}

// ---------------------------------------------------------------------------------------------
// Le service
// ---------------------------------------------------------------------------------------------

struct ApercuGarde {
    cree: Instant,
    regles: Vec<(String, Apercu)>,
    /// Programmes à fermer de la règle de chaque aperçu gardé (même ordre que `regles`).
    programmes: Vec<Vec<String>>,
    /// Processus qui bloquaient, seuls à pouvoir être priés de se fermer (ADR 0011).
    cibles: Vec<Cible>,
    /// Doublons (spec 009) : revérifiés juste avant de déplacer quoi que ce soit.
    controles: Vec<crate::vue_doublons::Controle>,
    /// Les mesures de l'aperçu, pour laisser de côté sans tout remesurer (spec 025).
    brut: Option<Brut>,
}

/// Une ligne de l'aperçu : l'indice de sa mesure, ou le refus de l'emplacement.
#[derive(Clone)]
enum Ligne {
    Apercu(usize),
    Refus(String),
}

/// Les mesures d'un aperçu avant de laisser quoi que ce soit de côté (spec 025).
#[derive(Clone)]
struct Brut {
    choix: Vec<Choix>,
    lignes: Vec<(usize, PathBuf, Ligne)>,
    tous: Vec<Apercu>,
    programmes_de: Vec<Vec<String>>,
    ecartes: Vec<EcarteVue>,
}

/// Ce qu'un aperçu doit préparer : une règle (ou les doublons), et ses emplacements.
#[derive(Clone)]
pub(crate) struct Choix {
    pub regle: String,
    pub nom: String,
    pub exclure: Vec<String>,
    /// Programmes à fermer avant de vider (règle du catalogue).
    pub programmes: Vec<String>,
    pub emplacements: Vec<catalogue::Emplacement>,
}

pub struct Service {
    pub interdits: Arc<Interdits>,
    pub catalogue: Catalogue,
    pub env: Env,
    pub corbeille: Box<dyn Corbeille + Send + Sync>,
    pub journal: Journal,
    /// `%LOCALAPPDATA%\Clean\derniere-mesure.json`.
    pub fichier_mesure: PathBuf,
    /// Volume du catalogue (« C:\ »).
    pub volume: String,
    apercus: Mutex<HashMap<u64, ApercuGarde>>,
    jetons: Mutex<HashMap<u64, Instant>>,
    compteur: AtomicU64,
    mesure_en_cours: AtomicBool,
    /// Délai avant qu'un projet soit dit « dormant », en jours.
    pub dormant_jours: std::sync::atomic::AtomicU32,
    /// « Espace disque » : l'arbre du dernier parcours (spec 005).
    pub disque: crate::vue_disque::EtatDisque,
    /// `%LOCALAPPDATA%\Clean\reglages.json` (spec 007), à côté de la dernière mesure.
    pub fichier_reglages: PathBuf,
    pub(crate) reglages: Mutex<Reglages>,
    /// Le sélecteur de dossiers de Windows ; un faux dans les tests.
    pub selecteur: Selecteur,
    /// WSL et Docker (spec 008) ; des faux dans les tests.
    pub outils: Box<dyn Outils>,
    pub(crate) apercus_virtuels: Mutex<HashMap<u64, crate::vue_virtuels::GardeVirtuel>>,
    /// Doublons (spec 009) : la dernière recherche et celle en cours.
    pub doublons: crate::vue_doublons::EtatDoublons,
    /// Tâche planifiée du rappel (spec 009) ; un faux dans les tests.
    pub planificateur: Box<dyn crate::vue_rappel::Planificateur>,
    /// Programmes, démarrage, mises à jour, état des disques (specs 010 à 014) ; un faux dans les tests.
    pub systeme: Box<dyn crate::systeme::Systeme>,
    pub entretien: crate::systeme::EtatEntretien,
}

/// Délai par défaut avant qu'un projet soit dit « dormant ».
pub const DORMANT_PAR_DEFAUT: u32 = reglages::DELAI_PAR_DEFAUT;

fn erreur(message: impl Into<String>) -> String {
    message.into()
}

fn maintenant() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub(crate) fn affichable(chemin: &std::path::Path) -> String {
    let texte = chemin.display().to_string();
    texte.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(texte)
}

impl Service {
    pub fn nouveau(
        interdits: Interdits,
        catalogue: Catalogue,
        env: Env,
        corbeille: Box<dyn Corbeille + Send + Sync>,
        journal: Journal,
        fichier_mesure: PathBuf,
        volume: String,
    ) -> Service {
        let fichier_reglages = fichier_mesure.with_file_name("reglages.json");
        let lus = Reglages::lire(&fichier_reglages);
        Service {
            interdits: Arc::new(interdits),
            catalogue,
            env,
            corbeille,
            journal,
            fichier_mesure,
            volume,
            apercus: Mutex::new(HashMap::new()),
            jetons: Mutex::new(HashMap::new()),
            compteur: AtomicU64::new(1),
            mesure_en_cours: AtomicBool::new(false),
            dormant_jours: std::sync::atomic::AtomicU32::new(lus.dormant_jours),
            disque: crate::vue_disque::EtatDisque::default(),
            fichier_reglages,
            reglages: Mutex::new(lus),
            selecteur: Box::new(reglages::choisir_dossier),
            outils: Box::new(virtuels::OutilsReels { exe: std::env::current_exe().unwrap_or_default() }),
            apercus_virtuels: Mutex::new(HashMap::new()),
            doublons: crate::vue_doublons::EtatDoublons::default(),
            planificateur: Box::new(crate::vue_rappel::PlanificateurWindows),
            systeme: Box::new(crate::systeme::SystemeWindows),
            entretien: crate::systeme::EtatEntretien::default(),
        }
    }

    pub(crate) fn prochain_id(&self) -> u64 {
        // Mélangé à l'heure pour qu'un identifiant d'une session précédente ne serve pas.
        (maintenant() << 20) ^ self.compteur.fetch_add(1, Ordering::SeqCst)
    }

    /// Ce que les réglages changent au catalogue : dossiers de projets et dossiers exclus.
    pub fn perimetre(&self) -> Perimetre {
        let r = self.reglages.lock().map(|r| r.clone()).unwrap_or_default();
        Perimetre {
            projets: r.projets.iter().map(PathBuf::from).collect(),
            exclus: r.exclus(),
            conversations_jours: Some(r.conversations_jours),
        }
    }

    pub fn catalogue(&self) -> Vec<RegleVue> {
        self.catalogue
            .regles
            .iter()
            .map(|r| RegleVue {
                id: r.id.clone(),
                nom: r.nom.clone(),
                famille: r.famille,
                niveau: r.niveau,
                explication: r.explication.clone(),
                consequence: r.consequence.clone(),
                lien_texte: r.lien_texte.clone(),
                compacter: r.methode == catalogue::Methode::Compacter,
                projets: r.recherche.as_ref().is_some_and(|x| x.projet),
                sert_aux_projets: r.sert_aux_projets,
            })
            .collect()
    }

    pub fn derniere_mesure(&self) -> Option<MesureSauvee> {
        let texte = fs::read_to_string(&self.fichier_mesure).ok()?;
        serde_json::from_str(&texte).ok()
    }

    /// Un projet modifié avant cette date (secondes depuis 1970) dort ; après, il est en cours.
    fn limite_dormant(&self) -> u64 {
        maintenant().saturating_sub(u64::from(self.dormant_jours.load(Ordering::SeqCst)) * 86_400)
    }

    /// Mesure tout le catalogue ; `rappel` reçoit chaque règle dès qu'elle est mesurée.
    /// Une seule mesure à la fois.
    pub fn mesurer(&self, rappel: &(dyn Fn(&LigneMesure) + Sync)) -> Result<MesureSauvee, String> {
        if self.mesure_en_cours.swap(true, Ordering::SeqCst) {
            return Err(erreur("Une mesure est déjà en cours."));
        }
        let debut = Instant::now();
        let env: &(dyn Fn(&str) -> Option<String> + Sync) = &*self.env;
        let limite = self.limite_dormant();
        let perimetre = self.perimetre();
        let mut lignes: Vec<LigneMesure> = self
            .catalogue
            .regles
            .par_iter()
            .map(|regle| {
                let trouves = self.catalogue.emplacements_dans(regle, env, &perimetre);
                let virtuels = self.etat_virtuels(regle, &trouves);
                let mut emplacements: Vec<EmplacementMesure> = trouves
                    .into_iter()
                    .map(|e| {
                        let m = mesurer_emplacement_rapide(&e, &regle.exclure);
                        EmplacementMesure {
                            cle: e.cle(),
                            chemin: affichable(if e.fichiers.len() == 1 { &e.fichiers[0] } else { &e.chemin }),
                            libelle: e.libelle.clone(),
                            taille: m.taille,
                            fichiers: m.fichiers,
                            modifie: m.modifie,
                            information: e.information || regle.niveau == Niveau::Information,
                            projet_modifie: e.projet_modifie,
                            dormant: e.projet_modifie.is_some_and(|d| d < limite),
                            date: e.date,
                            lien: e.lien.is_some() || regle.lien.is_some(),
                            virtuel: e.virtuel.as_ref().and_then(|id| virtuels.iter().find(|v| &v.id == id).cloned()),
                            utilise_le: e.utilise_le,
                            commandes: e.commandes.clone(),
                        }
                    })
                    .collect();
                emplacements.sort_by_key(|e| std::cmp::Reverse(e.taille));
                let ligne = LigneMesure {
                    id: regle.id.clone(),
                    taille: emplacements.iter().map(|e| e.taille).sum(),
                    fichiers: emplacements.iter().map(|e| e.fichiers).sum(),
                    modifie: emplacements.iter().filter_map(|e| e.modifie).max(),
                    emplacements,
                };
                rappel(&ligne);
                ligne
            })
            .collect();
        lignes.sort_by_key(|l| std::cmp::Reverse(l.taille));
        let mesure = MesureSauvee { horodatage: maintenant(), duree_ms: debut.elapsed().as_millis() as u64, lignes };
        self.mesure_en_cours.store(false, Ordering::SeqCst);
        if let Some(dossier) = self.fichier_mesure.parent() {
            let _ = fs::create_dir_all(dossier);
        }
        if let Ok(texte) = serde_json::to_string(&mesure) {
            let _ = fs::write(&self.fichier_mesure, texte);
        }
        Ok(mesure)
    }

    pub fn espace(&self) -> Result<Espace, String> {
        let (libre, total) = corbeille::espace_volume(&self.volume).map_err(|e| e.to_string())?;
        Ok(Espace { volume: self.volume.clone(), libre, total })
    }

    pub fn etat_corbeille(&self) -> Result<EtatCorbeille, String> {
        self.corbeille.etat(&self.volume).map_err(|e| e.to_string())
    }

    /// Les emplacements choisis : « regle » (tous ceux qu'on peut vider) ou « regle/cle » (un seul).
    /// Un élément qui ne peut pas partir est écarté avec sa raison, sans arrêter les autres
    /// (spec 031) ; `Err` seulement si plus rien ne reste.
    #[allow(clippy::type_complexity)]
    fn choisir(
        &self,
        choix: &[String],
    ) -> Result<(Vec<(&catalogue::Regle, Vec<catalogue::Emplacement>)>, Vec<EcarteVue>), String> {
        let mut retenus: Vec<(&catalogue::Regle, Vec<catalogue::Emplacement>)> = Vec::new();
        let mut ecartes: Vec<EcarteVue> = Vec::new();
        let perimetre = self.perimetre();
        let limite = self.limite_dormant();
        let en_cours = |e: &catalogue::Emplacement| e.projet_modifie.is_some_and(|d| d >= limite);
        // Ce que la dernière analyse montrait : sur quoi les cases ont été cochées (spec 042).
        let montres: Vec<EmplacementMesure> = self
            .derniere_mesure()
            .map(|m| m.lignes.into_iter().flat_map(|l| l.emplacements).collect())
            .unwrap_or_default();
        let un_projet_en_cours = montres.iter().any(|e| e.projet_modifie.is_some() && !e.dormant);
        for texte in choix {
            let (id, cle) = match texte.split_once('/') {
                Some((id, cle)) => (id, Some(cle)),
                None => (texte.as_str(), None),
            };
            let mut ecarter = |nom: &str, raison: String| {
                ecartes.push(EcarteVue {
                    regle: id.to_string(),
                    nom: nom.to_string(),
                    cle: cle.map(str::to_string),
                    raison,
                });
            };
            let Some(regle) = self.catalogue.regle(id) else {
                ecarter(id, "Règle inconnue de ce catalogue.".into());
                continue;
            };
            if regle.niveau == Niveau::Information {
                ecarter(&regle.nom, "En information seulement : Clean n’y touche pas.".into());
                continue;
            }
            if regle.methode == catalogue::Methode::Compacter {
                ecarter(
                    &regle.nom,
                    "Ne passe jamais par la corbeille : il se compacte, par son bouton « Compacter… ».".into(),
                );
                continue;
            }
            let tous = self.catalogue.emplacements_dans(regle, &*self.env, &perimetre);
            let choisis: Vec<catalogue::Emplacement> = match cle {
                // Une règle entière est un choix de groupe : les projets en cours n'en font jamais
                // partie, ils se cochent un par un (spec 042).
                None => {
                    let (laisses, choisis): (Vec<_>, Vec<_>) = tous
                        .into_iter()
                        .filter(|e| !e.information)
                        .partition(|e| en_cours(e) || (regle.sert_aux_projets && un_projet_en_cours));
                    ecartes.extend(laisses.iter().map(|e| EcarteVue {
                        regle: id.to_string(),
                        nom: match &e.libelle {
                            Some(l) => format!("{} : {l}", regle.nom),
                            None => regle.nom.clone(),
                        },
                        cle: Some(e.cle()),
                        raison: if regle.sert_aux_projets {
                            "Sert à vos projets en cours : à cocher à part.".into()
                        } else {
                            "Projet en cours : à cocher à part.".into()
                        },
                    }));
                    if choisis.is_empty() && !laisses.is_empty() {
                        continue;
                    }
                    choisis
                }
                Some(cle) => match tous.into_iter().find(|e| e.cle() == cle) {
                    None => {
                        ecarter(&regle.nom, "Cet emplacement n’existe plus depuis l’analyse : relancez-la.".into());
                        continue;
                    }
                    Some(e) if e.information => {
                        ecarter(&regle.nom, "Cet emplacement est montré seulement.".into());
                        continue;
                    }
                    // Coché alors qu'il dormait, et le projet a repris depuis (spec 042).
                    Some(e) if en_cours(&e) && montres.iter().any(|m| m.cle == cle && m.dormant) => {
                        ecarter(
                            e.libelle.as_deref().unwrap_or(&regle.nom),
                            "Ce projet a repris depuis l’analyse : relancez-la.".into(),
                        );
                        continue;
                    }
                    Some(e) => vec![e],
                },
            };
            match retenus.iter_mut().find(|(r, _)| r.id == regle.id) {
                Some((_, liste)) => {
                    for e in choisis {
                        if !liste.iter().any(|x| x.cle() == e.cle()) {
                            liste.push(e);
                        }
                    }
                }
                None => retenus.push((regle, choisis)),
            }
        }
        if retenus.is_empty() && !ecartes.is_empty() {
            let raisons: Vec<String> = ecartes.iter().map(|e| format!("{} : {}", e.nom, e.raison)).collect();
            return Err(format!("Aucun des éléments cochés ne peut partir. {}", raisons.join(" ")));
        }
        Ok((retenus, ecartes))
    }

    /// Prépare l'aperçu exact de ce qui est coché (règles entières ou emplacements). Ne modifie rien.
    pub fn preparer(&self, regles: &[String]) -> Result<ApercuVue, String> {
        self.preparer_avec(regles, false, &|_| {})
    }

    /// Comme [`Service::preparer`] ; `laisser` laisse de côté ce que retiennent les programmes
    /// ouverts (spec 023), `avancement` reçoit la progression.
    pub fn preparer_avec(
        &self,
        regles: &[String],
        laisser: bool,
        avancement: &(dyn Fn(AvanceeApercu) + Sync),
    ) -> Result<ApercuVue, String> {
        if regles.is_empty() {
            return Err(erreur("Aucune règle cochée."));
        }
        let mut choix = Vec::new();
        let (retenus, ecartes) = self.choisir(regles)?;
        for (regle, emplacements) in retenus {
            choix.push(Choix {
                regle: regle.id.clone(),
                nom: regle.nom.clone(),
                exclure: regle.exclure.clone(),
                programmes: regle.programmes.clone(),
                emplacements,
            });
        }
        self.preparer_choix(choix, Vec::new(), ecartes, laisser, avancement)
    }

    /// Mesure chaque emplacement, en envoyant la progression au plus cinq fois par seconde.
    fn mesurer_emplacements<'c>(
        &self,
        choix: &'c [Choix],
        avancement: &(dyn Fn(AvanceeApercu) + Sync),
    ) -> Vec<(usize, &'c catalogue::Emplacement, Result<Apercu, clean_core::chemins::Refus>)> {
        // Poids de chaque emplacement : ses fichiers à la dernière analyse (1 au moins).
        let connus: HashMap<String, u64> = self
            .derniere_mesure()
            .map(|m| {
                m.lignes.into_iter().flat_map(|l| l.emplacements.into_iter().map(|e| (e.cle, e.fichiers))).collect()
            })
            .unwrap_or_default();
        let taches: Vec<(usize, &catalogue::Emplacement)> =
            choix.iter().enumerate().flat_map(|(i, c)| c.emplacements.iter().map(move |e| (i, e))).collect();
        let poids: Vec<u64> = taches.iter().map(|(_, e)| connus.get(&e.cle()).copied().unwrap_or(0).max(1)).collect();
        let total: u64 = poids.iter().sum();
        let compteur = AtomicU64::new(0);
        // (poids des emplacements finis, poids de celui en cours, fichiers des emplacements finis, nom)
        let suivi = Mutex::new((0u64, 0u64, 0u64, String::new()));
        let fini = AtomicBool::new(false);
        let envoyer = |faits: u64, courant: u64, cumul: u64, nom: &str| {
            let comptes = compteur.load(Ordering::Relaxed);
            avancement(AvanceeApercu {
                fait: part_faite(faits, courant, comptes),
                total,
                fichiers: cumul + comptes,
                nom: nom.to_string(),
            });
        };
        let mut resultats = Vec::with_capacity(taches.len());
        std::thread::scope(|s| {
            s.spawn(|| {
                let mut tours = 0u32;
                while !fini.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(50));
                    tours += 1;
                    if tours.is_multiple_of(4)
                        && !fini.load(Ordering::Relaxed)
                        && let Ok(g) = suivi.lock()
                    {
                        envoyer(g.0, g.1, g.2, &g.3);
                    }
                }
            });
            for (k, (i, e)) in taches.iter().enumerate() {
                let nom = choix[*i].nom.clone();
                let (faits, cumul) = match suivi.lock() {
                    Ok(mut g) => {
                        compteur.store(0, Ordering::Relaxed);
                        g.1 = poids[k];
                        g.3.clone_from(&nom);
                        (g.0, g.2)
                    }
                    Err(_) => (0, 0),
                };
                envoyer(faits, poids[k], cumul, &nom);
                let r = apercu::preparer_compte(e, &choix[*i].exclure, &self.interdits, Some(&compteur));
                if let Ok(mut g) = suivi.lock() {
                    g.0 += poids[k];
                    g.1 = 0;
                    g.2 += compteur.swap(0, Ordering::Relaxed);
                }
                resultats.push((*i, *e, r));
            }
            fini.store(true, Ordering::Relaxed);
        });
        let fichiers = suivi.lock().map(|g| g.2).unwrap_or(0);
        avancement(AvanceeApercu { fait: total, total, fichiers, nom: String::new() });
        resultats
    }

    /// L'aperçu exact de ces emplacements, gardé pour une seule exécution. Ne modifie rien.
    /// `laisser` : laisse de côté ce que retiennent les programmes ouverts (spec 023).
    pub(crate) fn preparer_choix(
        &self,
        choix: Vec<Choix>,
        controles: Vec<crate::vue_doublons::Controle>,
        ecartes: Vec<EcarteVue>,
        laisser: bool,
        avancement: &(dyn Fn(AvanceeApercu) + Sync),
    ) -> Result<ApercuVue, String> {
        let mut lignes: Vec<(usize, PathBuf, Ligne)> = Vec::new();
        let mut tous: Vec<Apercu> = Vec::new();
        let mut programmes_de: Vec<Vec<String>> = Vec::new();
        for (i, emplacement, r) in self.mesurer_emplacements(&choix, avancement) {
            match r {
                Ok(a) => {
                    lignes.push((i, emplacement.chemin.clone(), Ligne::Apercu(tous.len())));
                    tous.push(a);
                    programmes_de.push(choix[i].programmes.clone());
                }
                Err(refus) => lignes.push((i, emplacement.chemin.clone(), Ligne::Refus(refus.to_string()))),
            }
        }
        self.assembler(Brut { choix, lignes, tous, programmes_de, ecartes }, controles, laisser)
    }

    /// Laisse de côté ce que retiennent les programmes ouverts dans l'aperçu `id`, sans
    /// remesurer (spec 025) : l'aperçu est consommé et remplacé par un nouveau.
    pub fn laisser_de_cote(&self, id: u64) -> Result<ApercuVue, String> {
        self.reprendre_apercu(id, true)
    }

    /// Relit les programmes ouverts pour l'aperçu `id`, sans remesurer (spec 028) : après avoir
    /// fermé soi-même un programme, l'aperçu se débloque. Consommé et remplacé par un nouveau.
    pub fn reverifier(&self, id: u64) -> Result<ApercuVue, String> {
        self.reprendre_apercu(id, false)
    }

    fn reprendre_apercu(&self, id: u64, laisser: bool) -> Result<ApercuVue, String> {
        let garde = {
            let mut table = self.apercus.lock().map_err(|_| erreur("État interne illisible."))?;
            match table.get(&id) {
                None => return Err(erreur("Cet aperçu n’existe pas ou a déjà servi. Revoyez l’aperçu.")),
                // Déjà laissé de côté : l'aperçu reste valable tel quel.
                Some(g) if g.brut.is_none() => return Err(erreur("Ces éléments sont déjà laissés de côté.")),
                Some(_) => table.remove(&id),
            }
        }
        .ok_or_else(|| erreur("Cet aperçu n’existe pas ou a déjà servi. Revoyez l’aperçu."))?;
        if garde.cree.elapsed() >= VALIDITE_APERCU {
            return Err(erreur("Cet aperçu a plus de dix minutes. Revoyez l’aperçu."));
        }
        let brut = garde.brut.ok_or_else(|| erreur("Cet aperçu ne peut plus changer. Revoyez l’aperçu."))?;
        self.assembler(brut, garde.controles, laisser)
    }

    /// Construit l'aperçu à partir de ses mesures ; `laisser` laisse de côté ce que retiennent
    /// les programmes ouverts (relus à chaque fois).
    fn assembler(
        &self,
        brut: Brut,
        controles: Vec<crate::vue_doublons::Controle>,
        laisser: bool,
    ) -> Result<ApercuVue, String> {
        let garde_brut = (!laisser).then(|| brut.clone());
        let Brut { choix, lignes, mut tous, programmes_de, ecartes } = brut;
        let processus = apercu::en_cours();
        let mut trouves = apercu::bloquants(&tous, &programmes_de, &processus);
        let mut sautes: Vec<(usize, String)> = Vec::new();
        if laisser && !trouves.is_empty() {
            sautes = apercu::laisser_de_cote(&mut tous, &trouves);
        }
        // Les aperçus gardés (sans ceux laissés de côté en entier), et la règle de chacun.
        let gardes_idx: Vec<usize> = (0..tous.len()).filter(|k| !sautes.iter().any(|(s, _)| s == k)).collect();
        let mut origine: Vec<usize> = Vec::new();
        for (i, _, ligne) in &lignes {
            if let Ligne::Apercu(k) = ligne
                && gardes_idx.contains(k)
            {
                origine.push(*i);
            }
        }
        let apercus: Vec<Apercu> = gardes_idx.iter().map(|&k| tous[k].clone()).collect();
        let programmes: Vec<Vec<String>> = gardes_idx.iter().map(|&k| programmes_de[k].clone()).collect();
        if laisser {
            trouves = apercu::bloquants(&apercus, &programmes, &processus);
        }

        let mut groupes = Vec::new();
        for (i, chemin, ligne) in &lignes {
            let regle = &choix[*i];
            let groupe = match ligne {
                Ligne::Apercu(k) => match sautes.iter().find(|(s, _)| s == k) {
                    Some((_, programme)) => GroupeApercu {
                        regle: regle.regle.clone(),
                        nom: regle.nom.clone(),
                        emplacement: affichable(&tous[*k].emplacement),
                        elements: Vec::new(),
                        laisses: Vec::new(),
                        taille: 0,
                        refus: Some(format!("laissé de côté : {programme} est ouvert")),
                    },
                    None => {
                        let a = &tous[*k];
                        GroupeApercu {
                            regle: regle.regle.clone(),
                            nom: regle.nom.clone(),
                            emplacement: affichable(&a.emplacement),
                            elements: a
                                .elements
                                .iter()
                                .map(|e| ElementVue {
                                    chemin: affichable(&e.chemin),
                                    taille: e.mesure.taille,
                                    fichiers: e.mesure.fichiers,
                                    dossier: e.dossier,
                                })
                                .collect(),
                            laisses: a
                                .laisses
                                .iter()
                                .map(|l| LaisseVue { chemin: affichable(&l.chemin), raison: l.raison.clone() })
                                .collect(),
                            taille: a.taille,
                            refus: None,
                        }
                    }
                },
                Ligne::Refus(refus) => GroupeApercu {
                    regle: regle.regle.clone(),
                    nom: regle.nom.clone(),
                    emplacement: affichable(chemin),
                    elements: Vec::new(),
                    laisses: Vec::new(),
                    taille: 0,
                    refus: Some(refus.clone()),
                },
            };
            groupes.push(groupe);
        }

        let avec_fenetre = if trouves.is_empty() { Default::default() } else { fermeture::processus_avec_fenetre() };
        let moi = std::process::id();
        let mut cibles: Vec<Cible> = Vec::new();
        let bloquants: Vec<BloquantVue> = trouves
            .iter()
            .map(|b| {
                let mut retenus: Vec<(usize, usize)> = b.elements.clone();
                for &k in &b.apercus {
                    retenus.extend((0..apercus[k].elements.len()).map(|j| (k, j)));
                }
                retenus.sort_unstable();
                retenus.dedup();
                let mut regles: Vec<String> = Vec::new();
                for &(k, _) in &retenus {
                    let nom = &choix[origine[k]].nom;
                    if !regles.contains(nom) {
                        regles.push(nom.clone());
                    }
                }
                let taille = retenus.iter().map(|&(k, j)| apercus[k].elements[j].mesure.taille).sum();
                let mut fermable = false;
                for &pid in &b.pids {
                    let cible = Cible { pid, nom: b.nom.clone() };
                    fermable |= fermeture::fermable(&cible, &avec_fenetre, moi);
                    cibles.push(cible);
                }
                BloquantVue {
                    nom: b.nom.clone(),
                    exemplaires: b.pids.len(),
                    regles,
                    elements: retenus.len(),
                    taille,
                    fermable,
                }
            })
            .collect();
        let noms_programmes: Vec<String> = bloquants
            .iter()
            .map(|b| if b.exemplaires > 1 { format!("{} ({} fois)", b.nom, b.exemplaires) } else { b.nom.clone() })
            .collect();
        let taille: u64 = apercus.iter().map(|a| a.taille).sum();
        let fichiers: u64 = apercus.iter().map(|a| a.fichiers).sum();
        let elements: usize = apercus.iter().map(|a| a.elements.len()).sum();
        let gardes: Vec<(String, Apercu)> =
            origine.iter().zip(apercus).map(|(&i, a)| (choix[i].regle.clone(), a)).collect();

        let mut blocages = Vec::new();
        if !noms_programmes.is_empty() {
            blocages.push(format!("Fermez d’abord : {}.", noms_programmes.join(", ")));
        }
        // La corbeille de chaque disque concerné : chacune a sa propre taille (spec 042).
        let mut lots: BTreeMap<String, u64> = BTreeMap::new();
        for (_, a) in gardes.iter().filter(|(_, a)| !a.elements.is_empty()) {
            // Disque inconnu : chaîne vide, dont l'état ne se lit pas ; l'aperçu bloque.
            *lots.entry(corbeille::volume_de(&a.emplacement).unwrap_or_default()).or_default() += a.place;
        }
        let mut corbeilles = Vec::new();
        let mut agrandir = None;
        for (volume, lot) in lots {
            let nom = volume.trim_end_matches('\\').to_string();
            let Ok(etat) = self.corbeille.etat(&volume) else {
                blocages.push(format!(
                    "La corbeille de {} n’a pas pu être lue : Clean ne peut pas dire si Windows y garderait ces fichiers ou les supprimerait définitivement.",
                    if nom.is_empty() { "ce disque" } else { &nom }
                ));
                continue;
            };
            let prevision = etat.prevoir(lot);
            match prevision {
                Prevision::Desactivee => blocages.push(format!(
                    "La corbeille de {nom} est désactivée : Windows supprimerait définitivement."
                )),
                Prevision::TropPetite => blocages.push(format!(
                    "Tout ne tient pas dans la corbeille de {nom} : {} au plus pour {} à déplacer. Agrandissez-la ou cochez moins à la fois.",
                    clean_core::format::taille(etat.max),
                    clean_core::format::taille(lot)
                )),
                Prevision::Deborde(_) | Prevision::Tient => {}
            }
            // Clean ne règle que la corbeille du disque du catalogue.
            if matches!(prevision, Prevision::TropPetite | Prevision::Deborde(_))
                && volume.eq_ignore_ascii_case(&self.volume)
            {
                let total = corbeille::espace_volume(&volume).map(|(_, t)| t).unwrap_or(0);
                let suffisante = |besoin| corbeille::taille_suffisante(besoin, total, etat.occupee);
                agrandir = suffisante(etat.occupee.saturating_add(lot));
                if agrandir.is_none() && prevision == Prevision::TropPetite {
                    agrandir = suffisante(lot);
                }
            }
            corbeilles.push(CorbeilleVue { alerte: etat.alerte_debordement(lot), etat, lot });
        }
        if elements == 0 {
            blocages.push("Rien à mettre à la corbeille.".into());
        }

        let id = self.prochain_id();
        if let Ok(mut table) = self.apercus.lock() {
            table.retain(|_, g| g.cree.elapsed() < VALIDITE_APERCU);
            table.insert(
                id,
                ApercuGarde { cree: Instant::now(), regles: gardes, programmes, cibles, controles, brut: garde_brut },
            );
        }
        Ok(ApercuVue {
            id,
            ecartes,
            groupes,
            taille,
            fichiers,
            elements,
            programmes: noms_programmes,
            corbeilles,
            agrandir,
            blocages,
            bloquants,
            laisser,
        })
    }

    /// Demande aux programmes qui bloquaient l'aperçu `id` de se fermer, comme un clic sur leur
    /// croix (ADR 0011), puis attend 8 secondes au plus. L'aperçu est consommé : la fenêtre en
    /// prépare un nouveau. Seuls les processus notés par l'aperçu sont concernés.
    pub fn fermer_bloquants(&self, id: u64) -> Result<Fermeture, String> {
        let garde = self
            .apercus
            .lock()
            .map_err(|_| erreur("État interne illisible."))?
            .remove(&id)
            .ok_or_else(|| erreur("Cet aperçu n’existe pas ou a déjà servi. Revoyez l’aperçu."))?;
        if garde.cree.elapsed() >= VALIDITE_APERCU {
            return Err(erreur("Cet aperçu a plus de dix minutes. Revoyez l’aperçu."));
        }
        if garde.cibles.is_empty() {
            return Err(erreur("Aucun programme ne bloquait cet aperçu."));
        }
        let resultat = fermeture::fermer(&garde.cibles, ATTENTE_FERMETURE);
        if !resultat.demandes.is_empty() {
            let _ = self.journal.ecrire_fermeture(&resultat.demandes, &resultat.fermes);
        }
        Ok(resultat)
    }

    /// Met à la corbeille exactement ce que l'aperçu `id` listait. L'aperçu est consommé, même
    /// en cas de refus : il faut en préparer un nouveau. Un programme rouvert depuis l'aperçu ou
    /// un doublon qui a changé ne bloque plus tout : ces éléments sont laissés de côté et le
    /// reste part (spec 031). Seul un aperçu expiré ou introuvable arrête tout.
    pub fn executer(&self, id: u64, avancement: &dyn Fn(Avancement)) -> Result<RapportVue, ErreurNettoyage> {
        let garde = self
            .apercus
            .lock()
            .map_err(|_| ErreurNettoyage::new(GenreErreur::General, "État interne illisible."))?
            .remove(&id)
            .ok_or_else(|| {
                ErreurNettoyage::new(
                    GenreErreur::Introuvable,
                    "Cet aperçu n’existe pas ou a déjà servi. Revoyez l’aperçu.",
                )
            })?;
        if garde.cree.elapsed() >= VALIDITE_APERCU {
            return Err(ErreurNettoyage::new(
                GenreErreur::Expire,
                "Cet aperçu a plus de dix minutes. Revoyez l’aperçu.",
            ));
        }
        let mut regles = garde.regles;
        let mut mis_de_cote: Vec<MisDeCoteVue> = Vec::new();
        // Un programme rouvert depuis l'aperçu : ce qu'il retient reste, le reste part.
        let mut apercus: Vec<Apercu> = regles.iter().map(|(_, a)| a.clone()).collect();
        let trouves = apercu::bloquants(&apercus, &garde.programmes, &apercu::en_cours());
        if !trouves.is_empty() {
            let avant: Vec<usize> = apercus.iter().map(|a| a.laisses.len()).collect();
            for (k, programme) in apercu::laisser_de_cote(&mut apercus, &trouves) {
                mis_de_cote.push(MisDeCoteVue {
                    nom: self.nom_regle(&regles[k].0),
                    chemin: affichable(&apercus[k].emplacement),
                    raison: format!("{programme} s’est rouvert depuis l’aperçu"),
                });
                apercus[k].elements.clear();
                apercus[k].totaliser();
            }
            for (k, a) in apercus.iter().enumerate() {
                for l in a.laisses.iter().skip(avant[k]) {
                    mis_de_cote.push(MisDeCoteVue {
                        nom: self.nom_regle(&regles[k].0),
                        chemin: affichable(&l.chemin),
                        raison: format!("{}, rouvert depuis l’aperçu", l.raison),
                    });
                }
            }
            for (r, a) in regles.iter_mut().zip(apercus) {
                r.1 = a;
            }
        }
        // Doublons : seul le groupe dont une copie a changé est écarté.
        for controle in &garde.controles {
            if let Err(raison) = controle.verifier() {
                let partent = controle.chemins_partants();
                for (_, a) in regles.iter_mut() {
                    let avant = a.elements.len();
                    a.elements.retain(|e| !partent.contains(&e.chemin.as_path()));
                    if a.elements.len() != avant {
                        a.totaliser();
                    }
                }
                mis_de_cote.push(MisDeCoteVue { nom: controle.nom().to_string(), chemin: String::new(), raison });
            }
        }
        let mut rapport = RapportVue { mis_de_cote, ..RapportVue::default() };
        let total = regles.len();
        for (i, (regle, apercu)) in regles.iter().enumerate() {
            let nom = self.nom_regle(regle);
            avancement(Avancement { fait: i, total, nom: nom.clone() });
            if apercu.elements.is_empty() {
                continue;
            }
            match corbeille::executer(apercu, &self.interdits, self.corbeille.as_ref()) {
                Ok(r) => {
                    if let Err(e) = self.journal.ecrire(regle, &apercu.emplacement, &r) {
                        rapport.erreurs.push(format!("Journal non écrit : {e}"));
                    }
                    rapport.deplace += r.total_deplace;
                    rapport.deplaces += r.deplaces.len();
                    rapport.saute += r.total_saute;
                    rapport.sautes.extend(r.sautes.iter().map(|s| SauteVue {
                        chemin: affichable(&s.chemin),
                        taille: s.taille,
                        raison: s.raison.clone(),
                    }));
                    rapport.definitifs.extend(r.definitifs.iter().map(|c| affichable(c)));
                    rapport.disparus += r.disparus.len();
                    if !r.definitifs.is_empty() {
                        // Windows a supprimé sans corbeille : on s'arrête aussitôt.
                        break;
                    }
                }
                Err(e) => rapport.erreurs.push(format!("{nom} : {e}")),
            }
        }
        avancement(Avancement { fait: total, total, nom: String::new() });
        Ok(rapport)
    }

    /// Le lien qui ouvre l'outil d'une règle ou d'un de ses emplacements (lanceur de jeux,
    /// réglages de Windows). Jamais une page web ni un fichier : le lien est revérifié ici.
    pub fn lien(&self, regle: &str, cle: Option<&str>) -> Result<String, String> {
        let regle = self.catalogue.regle(regle).ok_or_else(|| format!("Règle inconnue : {regle}."))?;
        let lien = match cle {
            Some(cle) => self
                .catalogue
                .emplacements(regle, &*self.env)
                .into_iter()
                .find(|e| e.cle() == cle)
                .and_then(|e| e.lien)
                .or_else(|| regle.lien.clone()),
            None => regle.lien.clone(),
        };
        lien.filter(|l| catalogue::lien_permis(l)).ok_or_else(|| erreur("Aucun lien pour cet emplacement."))
    }

    /// Le dossier d'un emplacement du Nettoyage (spec 028) : la fenêtre ne donne que la règle et
    /// la clé ; le chemin vient du catalogue, avec les réglages, et doit encore exister.
    pub fn dossier_emplacement(&self, regle: &str, cle: &str) -> Result<PathBuf, String> {
        let r = self.catalogue.regle(regle).ok_or_else(|| format!("Règle inconnue : {regle}."))?;
        let e = self
            .catalogue
            .emplacements_dans(r, &*self.env, &self.perimetre())
            .into_iter()
            .find(|e| e.cle() == cle)
            .ok_or_else(|| erreur("Cet emplacement n’est plus là : relancez l’analyse."))?;
        if !e.chemin.exists() {
            return Err(erreur("Ce dossier n’existe plus : relancez l’analyse."));
        }
        Ok(e.chemin)
    }

    /// Nom affiché d'une règle du journal (« Doublons » n'est pas une règle du catalogue).
    fn nom_regle(&self, regle: &str) -> String {
        match self.catalogue.regle(regle) {
            Some(r) => r.nom.clone(),
            None if regle == crate::vue_doublons::REGLE => crate::vue_doublons::NOM.into(),
            None if regle == crate::vue_depots::REGLE => crate::vue_depots::NOM.into(),
            None => regle.to_string(),
        }
    }

    pub fn journal(&self) -> Vec<EntreeJournal> {
        let lignes = self.journal.lire().unwrap_or_default();
        let mut entrees: Vec<EntreeJournal> = lignes
            .iter()
            .map(|l| {
                let regle = l["regle"].as_str().unwrap_or_default().to_string();
                let action = l["action"].as_str().unwrap_or("corbeille").to_string();
                let libere = match action.as_str() {
                    "compacte" => l["avant"].as_u64().unwrap_or(0).saturating_sub(l["apres"].as_u64().unwrap_or(0)),
                    "definitif" => l["recupere"].as_u64().unwrap_or(0),
                    _ => 0,
                };
                let detail = match action.as_str() {
                    "desinstalle" => Some(format!("Désinstallé : {}", l["issue"].as_str().unwrap_or("retiré"))),
                    "demarrage-desactive" => Some("Ne se lance plus à l’ouverture de session".to_string()),
                    "demarrage-reactive" => Some("Se lance de nouveau à l’ouverture de session".to_string()),
                    "demarrage-retire" => Some(if l["valeur"].is_object() {
                        "Entrée retirée : programme introuvable. « Remettre l’entrée » dans l’écran Démarrage"
                            .to_string()
                    } else {
                        "Raccourci mis à la corbeille : programme introuvable".to_string()
                    }),
                    "demarrage-remis" => Some("Entrée remise au démarrage, à l’identique".to_string()),
                    "branche-retiree" => Some(format!(
                        "Branche {} retirée, dernier commit {}",
                        l["branche"].as_str().unwrap_or("?"),
                        l["sha"].as_str().map_or("?", |s| s.get(..8).unwrap_or(s))
                    )),
                    "branche-remise" => Some(format!("Branche {} remise", l["branche"].as_str().unwrap_or("?"))),
                    "branche-non-retiree" => Some("git a refusé : la branche est restée".to_string()),
                    "demarrage-non-retire" => Some("Retrait échoué : l’entrée est restée".to_string()),
                    "fermeture" => {
                        let liste = |cle: &str| {
                            l[cle]
                                .as_array()
                                .map(|v| v.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "))
                                .unwrap_or_default()
                        };
                        let fermes = liste("fermes");
                        Some(if fermes.is_empty() {
                            format!("Fermeture demandée à {}, sans effet", liste("demandes"))
                        } else {
                            format!("Fermés à votre demande : {fermes}")
                        })
                    }
                    "geste" => {
                        let message = l["message"].as_str().unwrap_or_default();
                        Some(match l["issue"].as_str() {
                            Some("fait") => message.to_string(),
                            _ => format!("Échec\u{a0}: {message}"),
                        })
                    }
                    "mis-a-jour" => Some(format!(
                        "{} → {} : {}",
                        l["avant"].as_str().unwrap_or("?"),
                        l["apres"].as_str().unwrap_or("?"),
                        match l["issue"].as_str() {
                            Some("faite") => "fait".to_string(),
                            Some("redemarrage") => "redémarrage nécessaire".to_string(),
                            _ => format!("échec, {}", l["message"].as_str().unwrap_or("raison inconnue")),
                        }
                    )),
                    _ => None,
                };
                let nom = match l["nom"].as_str() {
                    Some(n) if detail.is_some() => n.to_string(),
                    _ => self.nom_regle(&regle),
                };
                EntreeJournal {
                    horodatage: l["horodatage"].as_u64().unwrap_or(0),
                    nom,
                    detail,
                    regle,
                    action,
                    deplace: l["rapport"]["total_deplace"].as_u64().unwrap_or(0),
                    saute: l["rapport"]["total_saute"].as_u64().unwrap_or(0),
                    libere,
                }
            })
            .collect();
        entrees.reverse();
        entrees
    }

    /// Première moitié du vidage : la fenêtre de confirmation reçoit un jeton.
    pub fn demander_vidage(&self) -> Result<DemandeVidage, String> {
        let etat = self.etat_corbeille()?;
        let jeton = self.prochain_id();
        if let Ok(mut jetons) = self.jetons.lock() {
            jetons.retain(|_, cree| cree.elapsed() < VALIDITE_JETON);
            jetons.insert(jeton, Instant::now());
        }
        Ok(DemandeVidage { jeton, volume: self.volume.clone(), taille: etat.occupee })
    }

    /// Seconde moitié : vide la corbeille, seulement avec un jeton valide, une fois.
    pub fn vider_corbeille(&self, jeton: u64) -> Result<u64, String> {
        self.vider_corbeille_avec(jeton, &|_| {})
    }

    /// Comme [`Service::vider_corbeille`] ; `avancement` reçoit la place libérée, relue dans la
    /// corbeille toutes les 300 ms pendant que Windows la vide (spec 025).
    pub fn vider_corbeille_avec(&self, jeton: u64, avancement: &(dyn Fn(AvanceeVidage) + Sync)) -> Result<u64, String> {
        let cree = self
            .jetons
            .lock()
            .map_err(|_| erreur("État interne illisible."))?
            .remove(&jeton)
            .ok_or_else(|| erreur("Confirmation absente ou déjà utilisée : rien n’a été vidé."))?;
        if cree.elapsed() >= VALIDITE_JETON {
            return Err(erreur("Confirmation trop ancienne : rien n’a été vidé."));
        }
        let avant = self.etat_corbeille()?.occupee;
        avancement(AvanceeVidage { fait: 0, total: avant });
        let fini = AtomicBool::new(false);
        let resultat = std::thread::scope(|s| {
            s.spawn(|| {
                while !fini.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(300));
                    if fini.load(Ordering::Relaxed) {
                        break;
                    }
                    if let Ok(e) = self.corbeille.etat(&self.volume) {
                        avancement(AvanceeVidage { fait: avant.saturating_sub(e.occupee).min(avant), total: avant });
                    }
                }
            });
            let r = self.corbeille.vider(&self.volume);
            fini.store(true, Ordering::Relaxed);
            r
        });
        if let Err(e) = resultat {
            // Vidée en partie (spec 040) : la place libérée est relue et dite.
            let apres = self.corbeille.etat(&self.volume).map(|e| e.occupee).unwrap_or(avant);
            let libere = avant.saturating_sub(apres);
            return Err(if libere > 0 {
                format!("Corbeille vidée en partie : {} libérés. {e}.", clean_core::format::taille(libere))
            } else {
                format!("La corbeille n’a pas été vidée : {e}")
            });
        }
        avancement(AvanceeVidage { fait: avant, total: avant });
        Ok(avant)
    }
}

impl Service {
    /// Pour les tests : fait vieillir les aperçus et jetons en cours.
    #[doc(hidden)]
    pub fn vieillir_pour_essai(&self, de: Duration) {
        if let Ok(mut table) = self.apercus.lock() {
            for g in table.values_mut() {
                g.cree = g.cree.checked_sub(de).unwrap_or(g.cree);
            }
        }
        if let Ok(mut jetons) = self.jetons.lock() {
            for cree in jetons.values_mut() {
                *cree = cree.checked_sub(de).unwrap_or(*cree);
            }
        }
    }
}

/// Chemins par défaut : `%LOCALAPPDATA%\Clean\…`.
pub fn dossier_donnees() -> io::Result<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join("Clean"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "LOCALAPPDATA absent"))
}

#[cfg(test)]
mod tests {
    use super::part_faite;

    #[test]
    fn la_part_faite_n_atteint_le_poids_qu_a_la_fin() {
        assert_eq!(part_faite(0, 100, 0), 0);
        assert_eq!(part_faite(0, 100, 40), 40);
        assert_eq!(part_faite(0, 100, 500), 99, "plus de fichiers qu'à la dernière analyse");
        assert_eq!(part_faite(250, 1, 9), 250, "poids inconnu : avance à la fin seulement");
    }
}
