//! « Espace disque » (spec 005) côté application : un parcours à la fois, l'arbre gardé en
//! mémoire, et la fenêtre ne reçoit que le niveau affiché, avec un niveau d'avance pour la carte.
//! Comme ailleurs, la fenêtre ne donne jamais de chemin : un volume (« C: »), puis des numéros de
//! nœuds valables pour une génération d'arbre.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use clean_core::catalogue::Famille;
use clean_core::disque::{self, Arbre, Avancee, ErreurDisque, Genre, Progression};
use clean_core::eleve::{self, ErreurRapide};

use crate::service::Service;

/// Au plus tant d'éléments par niveau (les autres sont totalisés), et tant de sous-éléments
/// par dossier pour dessiner la carte un niveau plus bas.
pub const ELEMENTS_MAX: usize = 5000;
pub const SOUS_ELEMENTS_MAX: usize = 40;

/// Nœuds classés à leur nom, partagés entre les appels d'une même génération.
type Classes = Arc<Vec<(u32, Famille)>>;

#[derive(Default)]
pub struct EtatDisque {
    arbre: Mutex<Option<Arc<Arbre>>>,
    generation: AtomicU32,
    en_cours: Mutex<Option<Arc<Progression>>>,
    /// Les dossiers et fichiers reconnus à leur nom (spec 027), classés une fois par génération.
    noms: Mutex<Option<(u32, Classes)>>,
}

/// Ce qu'on parcourt : un volume (la fenêtre) ou un dossier (les tests).
pub enum Cible {
    Volume(String),
    Dossier(PathBuf),
}

/// Un volume qu'on peut parcourir ; le scan rapide n'est possible qu'en NTFS.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VolumeDisque {
    pub racine: String,
    pub ntfs: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResumeDisque {
    pub generation: u32,
    pub racine: String,
    pub taille: u64,
    pub fichiers: u64,
    pub dossiers: u64,
    pub illisibles: u64,
    pub liens: u64,
    pub complet: bool,
    pub duree_ms: u64,
    /// Vrai pour un scan rapide (MFT), daté de `date` (secondes depuis 1970).
    pub rapide: bool,
    pub date: u64,
    /// Enregistrements de la MFT ignorés parce qu'invalides.
    pub rejetes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Fil {
    pub noeud: u32,
    pub nom: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SousElement {
    pub nom: String,
    pub taille: u64,
    pub genre: Genre,
    /// Répartition par famille (spec 027), de la plus grosse à la plus petite.
    pub parts: Vec<PartFamille>,
}

/// La place d'une famille dans un élément : emplacements du catalogue et noms connus (spec 027).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct PartFamille {
    pub famille: Famille,
    pub taille: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ElementDisque {
    pub noeud: u32,
    pub nom: String,
    pub genre: Genre,
    pub taille: u64,
    pub modifie: u32,
    pub illisible: bool,
    /// Dossier exclu par les réglages : montré, jamais lu (spec 007).
    pub exclu: bool,
    /// Nombre d'enfants directs (dossier).
    pub nombre: u32,
    /// Règle du catalogue qui couvre cet élément, et sa famille (couleur de la carte).
    pub regle: Option<String>,
    pub famille: Option<Famille>,
    /// Répartition par famille (spec 027), de la plus grosse à la plus petite.
    pub parts: Vec<PartFamille>,
    /// Les plus gros enfants (dossier), pour la carte.
    pub sous: Vec<SousElement>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NiveauDisque {
    pub generation: u32,
    pub noeud: u32,
    pub chemin: String,
    pub fil: Vec<Fil>,
    pub taille: u64,
    pub elements: Vec<ElementDisque>,
    /// Ce qui dépasse `ELEMENTS_MAX`, totalisé.
    pub autres: u32,
    pub autres_taille: u64,
}

/// Quelle règle du catalogue couvre un chemin : l'emplacement mesuré le plus proche au-dessus.
pub(crate) struct Couverture {
    regles: HashMap<String, (String, Famille)>,
    racine: String,
}

impl Couverture {
    pub(crate) fn regle(&self, chemin: &Path) -> Option<(String, Famille)> {
        if self.regles.is_empty() {
            return None;
        }
        let mut c = sans_prefixe(chemin).to_lowercase();
        loop {
            if let Some(r) = self.regles.get(&c) {
                return Some(r.clone());
            }
            let coupe = c.rfind('\\')?;
            if coupe < self.racine.len().saturating_sub(1) {
                return None;
            }
            c.truncate(coupe);
        }
    }
}

/// Dossiers reconnus à leur nom, à toute profondeur (spec 027). Comparés sans tenir compte de la casse.
const DOSSIERS: &[(&str, Famille)] = &[
    ("node_modules", Famille::Dev),
    (".git", Famille::Dev),
    (".cargo", Famille::Dev),
    (".rustup", Famille::Dev),
    (".npm", Famille::Dev),
    (".pnpm-store", Famille::Dev),
    (".gradle", Famille::Dev),
    (".m2", Famille::Dev),
    (".nuget", Famille::Dev),
    (".venv", Famille::Dev),
    ("__pycache__", Famille::Dev),
    (".ollama", Famille::Ia),
    ("huggingface", Famille::Ia),
    (".lmstudio", Famille::Ia),
    ("steamapps", Famille::Jeux),
    ("steamlibrary", Famille::Jeux),
    ("epic games", Famille::Jeux),
    ("riot games", Famille::Jeux),
    ("gog galaxy", Famille::Jeux),
    ("xboxgames", Famille::Jeux),
    ("onedrive", Famille::Sync),
    ("dropbox", Famille::Sync),
    ("google drive", Famille::Sync),
    ("icloud drive", Famille::Sync),
];

/// À la racine d'un volume seulement : Windows et ses fichiers.
const RACINE: &[(&str, Famille)] = &[
    ("windows", Famille::Systeme),
    ("windows.old", Famille::Systeme),
    ("system volume information", Famille::Systeme),
    ("recovery", Famille::Systeme),
    ("$recycle.bin", Famille::Systeme),
    ("$windows.~bt", Famille::Systeme),
    ("$winreagent", Famille::Systeme),
    ("pagefile.sys", Famille::Systeme),
    ("hiberfil.sys", Famille::Systeme),
    ("swapfile.sys", Famille::Systeme),
];

/// Fichiers reconnus à leur extension : modèles d'IA, disques virtuels (WSL, Docker).
const EXTENSIONS: &[(&str, Famille)] = &[
    ("gguf", Famille::Ia),
    ("safetensors", Famille::Ia),
    ("ckpt", Famille::Ia),
    ("onnx", Famille::Ia),
    ("vhdx", Famille::Dev),
];

/// La famille d'un nœud d'après son nom seul, ou `None`.
pub fn famille_par_nom(nom: &str, genre: Genre, a_la_racine: bool) -> Option<Famille> {
    let cherche =
        |liste: &[(&str, Famille)], n: &str| liste.iter().find(|(m, _)| n.eq_ignore_ascii_case(m)).map(|x| x.1);
    if let Some(f) = cherche(RACINE, nom).filter(|_| a_la_racine) {
        return Some(f);
    }
    match genre {
        Genre::Dossier => cherche(DOSSIERS, nom).or_else(|| {
            // « OneDrive - Entreprise » est aussi un dossier OneDrive.
            let n = nom.get(..8)?;
            n.eq_ignore_ascii_case("onedrive").then_some(Famille::Sync)
        }),
        Genre::Fichier => cherche(EXTENSIONS, nom.rsplit_once('.')?.1),
        _ => None,
    }
}

/// Les nœuds reconnus à leur nom, les plus hauts seulement (on ne descend pas dans un dossier reconnu).
fn classer_noms(arbre: &Arbre) -> Vec<(u32, Famille)> {
    let mut trouves = Vec::new();
    let mut pile = vec![0u32];
    while let Some(i) = pile.pop() {
        for e in arbre.enfants(i) {
            let Some(n) = arbre.noeud(e) else { continue };
            if let Some(f) = famille_par_nom(arbre.nom_brut(e), n.genre, i == 0) {
                trouves.push((e, f));
            } else if n.genre == Genre::Dossier && n.nombre > 0 {
                pile.push(e);
            }
        }
    }
    trouves
}

/// Ajoute une part à une répartition.
fn ajouter(parts: &mut Vec<PartFamille>, famille: Famille, taille: u64) {
    match parts.iter_mut().find(|p| p.famille == famille) {
        Some(p) => p.taille += taille,
        None => parts.push(PartFamille { famille, taille }),
    }
}

fn trier(mut parts: Vec<PartFamille>) -> Vec<PartFamille> {
    parts.retain(|p| p.taille > 0);
    parts.sort_by_key(|p| std::cmp::Reverse(p.taille));
    parts
}

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn sans_prefixe(chemin: &Path) -> String {
    let texte = chemin.display().to_string();
    texte.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(texte)
}

impl Service {
    /// Volumes qu'on peut parcourir : disques fixes locaux en NTFS ou ReFS.
    pub fn volumes_disque(&self) -> Vec<VolumeDisque> {
        disque::volumes().into_iter().map(|r| VolumeDisque { ntfs: disque::est_ntfs(&r), racine: r }).collect()
    }

    /// Parcourt la cible ; `rappel` reçoit l'avancement cinq fois par seconde. Un seul parcours à
    /// la fois ; [`Service::annuler_disque`] l'arrête et garde l'arbre partiel.
    pub fn scanner_disque(&self, cible: Cible, rappel: &(dyn Fn(&Avancee) + Sync)) -> Result<ResumeDisque, String> {
        let exclus = self.exclus();
        let travail = |p: &Progression| {
            match &cible {
                Cible::Volume(v) => disque::parcourir_volume_sans(v, p, &exclus),
                Cible::Dossier(d) => disque::parcourir_sans(d, p, &exclus),
            }
            .map(Some)
            .map_err(|e| match e {
                ErreurDisque::Refuse(m) => format!("Clean ne parcourt pas ce volume : {m}."),
                e => e.to_string(),
            })
        };
        self.parcourir_avec(&travail, rappel)?.ok_or_else(|| "Analyse arrêtée.".into())
    }

    /// Scan rapide (spec 006) : relance cet exécutable par l'invite UAC (`eleve`) pour lire la MFT
    /// du volume. `Ok(None)` si l'invite est refusée : rien ne change, en silence. L'arbre reçu
    /// remplace celui du parcours standard.
    pub fn scan_rapide(
        &self,
        volume: &str,
        exe: &Path,
        eleve: bool,
        rappel: &(dyn Fn(&Avancee) + Sync),
    ) -> Result<Option<ResumeDisque>, String> {
        // L'aide élevée ne reçoit aucun chemin : les dossiers exclus sont retirés ici, à réception.
        let exclus = self.exclus();
        let travail = |p: &Progression| match eleve::scan_rapide(exe, volume, eleve, p) {
            Ok(mut a) => {
                a.exclure(&exclus);
                Ok(Some(a))
            }
            Err(ErreurRapide::Refusee) | Err(ErreurRapide::Annulee) => Ok(None),
            Err(e) => Err(format!("Le scan rapide n’a pas abouti : {e}.")),
        };
        self.parcourir_avec(&travail, rappel)
    }

    /// Un parcours à la fois, avancée relayée, arbre gardé : commun aux deux scans.
    fn parcourir_avec(
        &self,
        travail: &(dyn Fn(&Progression) -> Result<Option<Arbre>, String> + Sync),
        rappel: &(dyn Fn(&Avancee) + Sync),
    ) -> Result<Option<ResumeDisque>, String> {
        let progression = Arc::new(Progression::default());
        {
            let mut en_cours = verrou(&self.disque.en_cours);
            if en_cours.is_some() {
                return Err("Une analyse du disque est déjà en cours.".into());
            }
            *en_cours = Some(Arc::clone(&progression));
        }
        let resultat = std::thread::scope(|s| {
            let fil = s.spawn(|| travail(&progression));
            while !fil.is_finished() {
                std::thread::sleep(Duration::from_millis(200));
                rappel(&progression.instantane());
            }
            fil.join()
        });
        *verrou(&self.disque.en_cours) = None;
        let arbre = match resultat {
            Ok(Ok(Some(a))) => a,
            Ok(Ok(None)) => return Ok(None),
            Ok(Err(e)) => return Err(e),
            Err(_) => return Err("L’analyse du disque s’est arrêtée sur une erreur.".into()),
        };
        rappel(&progression.instantane());
        let generation = self.disque.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let resume = ResumeDisque {
            generation,
            racine: sans_prefixe(&arbre.racine),
            taille: arbre.taille(),
            fichiers: arbre.fichiers,
            dossiers: arbre.dossiers,
            illisibles: arbre.illisibles,
            liens: arbre.liens,
            complet: arbre.complet,
            duree_ms: arbre.duree_ms,
            rapide: arbre.rapide,
            date: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
            rejetes: arbre.rejetes,
        };
        *verrou(&self.disque.arbre) = Some(Arc::new(arbre));
        Ok(Some(resume))
    }

    pub fn annuler_disque(&self) {
        if let Some(p) = verrou(&self.disque.en_cours).as_ref() {
            p.annuler();
        }
    }

    pub(crate) fn arbre(&self, generation: u32) -> Result<Arc<Arbre>, String> {
        if generation != self.disque.generation.load(Ordering::SeqCst) {
            return Err("Cette analyse a été remplacée par une plus récente.".into());
        }
        verrou(&self.disque.arbre).clone().ok_or_else(|| "Aucune analyse du disque pour l’instant.".into())
    }

    /// Chemins des emplacements de la dernière mesure du catalogue → règle et famille.
    fn regles_par_chemin(&self) -> HashMap<String, (String, Famille)> {
        let mut carte = HashMap::new();
        let Some(mesure) = self.derniere_mesure() else { return carte };
        for ligne in mesure.lignes {
            let Some(regle) = self.catalogue.regle(&ligne.id) else { continue };
            for e in ligne.emplacements {
                carte.insert(e.chemin.to_lowercase(), (regle.id.clone(), regle.famille));
            }
        }
        carte
    }

    /// Les règles du catalogue qui couvrent des chemins de cet arbre (dernière mesure).
    pub(crate) fn couverture(&self, arbre: &Arbre) -> Couverture {
        Couverture { regles: self.regles_par_chemin(), racine: sans_prefixe(&arbre.racine).to_lowercase() }
    }

    /// Les nœuds classés pour cet arbre : noms connus (une fois par génération), puis emplacements
    /// de la dernière mesure du catalogue, qui l'emportent.
    fn classes(&self, generation: u32, arbre: &Arbre) -> HashMap<u32, Famille> {
        let noms = {
            let mut cache = verrou(&self.disque.noms);
            match cache.as_ref() {
                Some((g, v)) if *g == generation => Arc::clone(v),
                _ => {
                    let v = Arc::new(classer_noms(arbre));
                    *cache = Some((generation, Arc::clone(&v)));
                    v
                }
            }
        };
        let mut classes: HashMap<u32, Famille> = noms.iter().copied().collect();
        let racine = sans_prefixe(&arbre.racine).to_lowercase();
        for (chemin, (_, famille)) in self.regles_par_chemin() {
            let Some(relatif) = chemin.strip_prefix(racine.as_str()) else { continue };
            let relatif = relatif.trim_start_matches('\\');
            if relatif.is_empty() {
                continue;
            }
            if let Some(n) = arbre.trouver(&arbre.racine.join(relatif)) {
                classes.insert(n, famille);
            }
        }
        classes
    }

    /// Répartition par famille des éléments du niveau `noeud` et de leurs enfants (spec 027) :
    /// chaque nœud classé compte dans l'élément et le sous-élément qui le contiennent, sauf s'il
    /// est déjà dans un nœud classé plus haut. Rend aussi la famille du niveau entier s'il est
    /// lui-même dans un nœud classé.
    fn repartition(
        &self,
        generation: u32,
        arbre: &Arbre,
        noeud: u32,
    ) -> (Option<Famille>, HashMap<u32, Vec<PartFamille>>) {
        let classes = self.classes(generation, arbre);
        let mut c = noeud;
        loop {
            if let Some(&f) = classes.get(&c) {
                return (Some(f), HashMap::new());
            }
            match arbre.noeud(c) {
                Some(n) if n.parent != disque::AUCUN => c = n.parent,
                _ => break,
            }
        }
        let mut parts: HashMap<u32, Vec<PartFamille>> = HashMap::new();
        let mut chaine = Vec::new();
        for (&n, &famille) in &classes {
            let Some(taille) = arbre.noeud(n).map(|x| x.taille) else { continue };
            chaine.clear();
            chaine.push(n);
            let mut c = n;
            let mut garde = false;
            while let Some(x) = arbre.noeud(c) {
                if x.parent == disque::AUCUN {
                    break;
                }
                c = x.parent;
                if c == noeud {
                    garde = true;
                    break;
                }
                if classes.contains_key(&c) {
                    break;
                }
                chaine.push(c);
            }
            if !garde {
                continue;
            }
            // chaine = [n, …, élément] : l'élément est le dernier, son enfant l'avant-dernier.
            for &x in chaine.iter().rev().take(2) {
                ajouter(parts.entry(x).or_default(), famille, taille);
            }
        }
        (None, parts.into_iter().map(|(k, v)| (k, trier(v))).collect())
    }

    /// Un dossier de l'arbre : ses éléments du plus gros au plus petit (avec un niveau d'avance
    /// pour la carte), le fil d'Ariane, et la règle du catalogue de chacun s'il y en a une.
    pub fn niveau_disque(&self, generation: u32, noeud: u32) -> Result<NiveauDisque, String> {
        let arbre = self.arbre(generation)?;
        let n = *arbre.noeud(noeud).ok_or("Élément inconnu : relancez l’analyse.")?;
        if n.genre != Genre::Dossier {
            return Err("Cet élément n’est pas un dossier.".into());
        }
        let couverture = self.couverture(&arbre);
        let (tout, mut parts) = self.repartition(generation, &arbre, noeud);
        let mut parts_de = |i: u32, taille: u64| match tout {
            Some(f) => trier(vec![PartFamille { famille: f, taille }]),
            None => parts.remove(&i).unwrap_or_default(),
        };
        let tries = arbre.enfants_tries(noeud);
        let elements: Vec<ElementDisque> = tries
            .iter()
            .take(ELEMENTS_MAX)
            .filter_map(|&e| {
                let m = arbre.noeud(e)?;
                let regle = couverture.regle(&arbre.chemin(e));
                let sous = if m.genre == Genre::Dossier {
                    arbre
                        .enfants_tries(e)
                        .into_iter()
                        .take(SOUS_ELEMENTS_MAX)
                        .filter_map(|s| {
                            let x = arbre.noeud(s)?;
                            Some(SousElement {
                                nom: arbre.nom(s),
                                taille: x.taille,
                                genre: x.genre,
                                parts: parts_de(s, x.taille),
                            })
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                Some(ElementDisque {
                    noeud: e,
                    nom: arbre.nom(e),
                    genre: m.genre,
                    taille: m.taille,
                    modifie: m.modifie,
                    illisible: m.drapeaux & disque::ILLISIBLE != 0,
                    exclu: m.drapeaux & disque::EXCLU != 0,
                    nombre: m.nombre,
                    famille: regle.as_ref().map(|r| r.1),
                    regle: regle.map(|r| r.0),
                    parts: parts_de(e, m.taille),
                    sous,
                })
            })
            .collect();
        let autres = tries.len().saturating_sub(ELEMENTS_MAX);
        let autres_taille =
            tries.iter().skip(ELEMENTS_MAX).filter_map(|&e| arbre.noeud(e)).map(|m| m.taille).sum::<u64>();
        Ok(NiveauDisque {
            generation,
            noeud,
            chemin: sans_prefixe(&arbre.chemin(noeud)),
            fil: arbre.ancetres(noeud).into_iter().map(|a| Fil { noeud: a, nom: arbre.nom(a) }).collect(),
            taille: n.taille,
            elements,
            autres: autres as u32,
            autres_taille,
        })
    }

    /// Le chemin d'un élément, pour l'ouvrir dans l'Explorateur (jamais pour agir dessus).
    pub fn chemin_disque(&self, generation: u32, noeud: u32) -> Result<PathBuf, String> {
        let arbre = self.arbre(generation)?;
        arbre.noeud(noeud).ok_or("Élément inconnu : relancez l’analyse.")?;
        let chemin = arbre.chemin(noeud);
        if std::fs::symlink_metadata(&chemin).is_err() {
            return Err("Cet élément n’existe plus.".into());
        }
        Ok(chemin)
    }
}
