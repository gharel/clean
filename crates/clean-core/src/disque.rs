//! Tout le disque (spec 005) : parcours parallèle sans droits, et arbre compact.
//!
//! Chaque dossier est lu par blocs (aucun fichier ouvert, sauf les compressés ou creux), et ses
//! entrées sont ajoutées d'un coup à l'arbre : les enfants d'un dossier sont donc contigus, et
//! toujours rangés après leur parent, ce qui permet d'agréger les tailles en un seul passage à
//! rebours. Nœuds de 32 octets dans des blocs de taille fixe, noms dans des tampons partagés :
//! aucune réallocation de tout l'arbre pendant le parcours.
//!
//! Mêmes règles que la mesure de la 001 : taille sur le disque, lien physique compté une fois,
//! jonctions et liens symboliques ni suivis ni comptés (mais montrés), fichiers « en ligne
//! seulement » comptés zéro, dossiers illisibles comptés et signalés.
//!
//! Le scan rapide (spec 006, module `mft`) produit le même arbre par [`Batisseur`], et l'aide
//! élevée le renvoie au processus principal par [`Arbre::ecrire`] et [`Arbre::lire`].

use std::collections::HashSet;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::win::{self, EntreeDossier};

/// Aucun nœud (parent de la racine).
pub const AUCUN: u32 = u32::MAX;

/// Drapeaux d'un nœud.
pub const ILLISIBLE: u8 = 1;
pub const EN_LIGNE: u8 = 2;
pub const LIEN_PHYSIQUE: u8 = 4;
pub const INACHEVE: u8 = 8;
/// Dossier exclu par les réglages (spec 007) : montré, jamais lu.
pub const EXCLU: u8 = 16;
/// Fichier interne de NTFS (`$MFT`, `$LogFile`…, spec 025) : montré dans « Métadonnées de NTFS »,
/// jamais parmi les plus gros fichiers ni les doublons (rien à mettre à la corbeille).
pub const SYSTEME: u8 = 32;

const DOSSIER: u32 = 0x10;
const ATTR_EN_LIGNE: u32 = win::ATTR_HORS_LIGNE | win::ATTR_RAPPEL_OUVERTURE | win::ATTR_RAPPEL_LECTURE;
const TAG_LIEN_SYMBOLIQUE: u32 = 0xA000_000C;
const TAG_JONCTION: u32 = 0xA000_0003;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[repr(u8)]
pub enum Genre {
    Dossier,
    Fichier,
    /// Jonction ou lien symbolique : montré, jamais suivi ni compté.
    Lien,
}

/// Un nœud de l'arbre : 32 octets.
#[derive(Debug, Clone, Copy)]
pub struct Noeud {
    /// Taille sur le disque (agrégée pour un dossier).
    pub taille: u64,
    pub parent: u32,
    /// Premier enfant et nombre d'enfants (contigus).
    pub premier: u32,
    pub nombre: u32,
    nom: u32,
    /// Dernière écriture (secondes depuis 1970) ; pour un dossier, la plus récente de son contenu.
    pub modifie: u32,
    nom_long: u16,
    pub genre: Genre,
    pub drapeaux: u8,
}

const BLOC_NOEUDS: usize = 1 << 16;
const BITS_NOMS: u32 = 20;
const BLOC_NOMS: usize = 1 << BITS_NOMS;

#[derive(Default)]
struct Noeuds {
    blocs: Vec<Vec<Noeud>>,
    longueur: usize,
}

impl Noeuds {
    fn pousser(&mut self, n: Noeud) {
        if self.blocs.last().is_none_or(|b| b.len() == BLOC_NOEUDS) {
            self.blocs.push(Vec::with_capacity(BLOC_NOEUDS));
        }
        if let Some(bloc) = self.blocs.last_mut() {
            bloc.push(n);
            self.longueur += 1;
        }
    }

    fn lire(&self, i: u32) -> Option<&Noeud> {
        let i = i as usize;
        self.blocs.get(i / BLOC_NOEUDS)?.get(i % BLOC_NOEUDS)
    }

    fn modifier(&mut self, i: u32) -> Option<&mut Noeud> {
        let i = i as usize;
        self.blocs.get_mut(i / BLOC_NOEUDS)?.get_mut(i % BLOC_NOEUDS)
    }
}

#[derive(Default)]
pub(crate) struct Noms {
    blocs: Vec<Vec<u8>>,
}

impl Noms {
    /// Range un nom (tronqué à 65 535 octets) ; rend sa position et sa longueur.
    pub(crate) fn ranger(&mut self, nom: &str) -> (u32, u16) {
        let mut fin = nom.len().min(usize::from(u16::MAX));
        while !nom.is_char_boundary(fin) {
            fin -= 1;
        }
        let nom = &nom[..fin];
        (self.ajouter(nom), nom.len() as u16)
    }

    fn ajouter(&mut self, nom: &str) -> u32 {
        if self.blocs.last().is_none_or(|b| b.len() + nom.len() > BLOC_NOMS) {
            self.blocs.push(Vec::with_capacity(BLOC_NOMS));
        }
        let bloc = self.blocs.len() - 1;
        let debut = self.blocs[bloc].len();
        self.blocs[bloc].extend_from_slice(nom.as_bytes());
        ((bloc as u32) << BITS_NOMS) | debut as u32
    }

    fn lire(&self, position: u32, longueur: u16) -> &str {
        let bloc = (position >> BITS_NOMS) as usize;
        let debut = (position as usize) & (BLOC_NOMS - 1);
        self.blocs
            .get(bloc)
            .and_then(|b| b.get(debut..debut + longueur as usize))
            .and_then(|o| std::str::from_utf8(o).ok())
            .unwrap_or("")
    }
}

/// L'arbre d'un volume ou d'un dossier. Le nœud 0 est la racine.
pub struct Arbre {
    noeuds: Noeuds,
    noms: Noms,
    /// Chemin de la racine (« C:\ »).
    pub racine: PathBuf,
    pub fichiers: u64,
    pub dossiers: u64,
    pub illisibles: u64,
    pub liens: u64,
    pub en_ligne: u64,
    /// Faux si le parcours a été annulé : l'arbre partiel reste consultable.
    pub complet: bool,
    pub duree_ms: u64,
    /// Vrai si l'arbre vient de la MFT (scan rapide, spec 006).
    pub rapide: bool,
    /// Enregistrements de la MFT ignorés parce qu'invalides (scan rapide).
    pub rejetes: u64,
}

impl Arbre {
    pub fn len(&self) -> usize {
        self.noeuds.longueur
    }

    pub fn is_empty(&self) -> bool {
        self.noeuds.longueur == 0
    }

    pub fn noeud(&self, i: u32) -> Option<&Noeud> {
        self.noeuds.lire(i)
    }

    pub fn taille(&self) -> u64 {
        self.noeud(0).map_or(0, |n| n.taille)
    }

    /// Nom affiché : celui du fichier ou du dossier, la racine telle quelle (« C:\ »).
    pub fn nom(&self, i: u32) -> String {
        match self.noeud(i) {
            Some(n) if n.parent != AUCUN => self.noms.lire(n.nom, n.nom_long).to_string(),
            Some(_) => self.racine.display().to_string(),
            None => String::new(),
        }
    }

    /// Nom brut d'un nœud, sans copie (vide pour la racine) : pour classer tout l'arbre vite.
    pub fn nom_brut(&self, i: u32) -> &str {
        match self.noeud(i) {
            Some(n) if n.parent != AUCUN => self.noms.lire(n.nom, n.nom_long),
            _ => "",
        }
    }

    /// Chemin complet, reconstruit en remontant les parents.
    pub fn chemin(&self, i: u32) -> PathBuf {
        let mut morceaux = Vec::new();
        let mut courant = i;
        while let Some(n) = self.noeud(courant) {
            if n.parent == AUCUN {
                break;
            }
            morceaux.push(self.noms.lire(n.nom, n.nom_long));
            courant = n.parent;
        }
        let mut chemin = self.racine.clone();
        for m in morceaux.iter().rev() {
            chemin.push(m);
        }
        chemin
    }

    /// Ancêtres de la racine jusqu'au nœud compris.
    pub fn ancetres(&self, i: u32) -> Vec<u32> {
        let mut liste = vec![i];
        let mut courant = i;
        while let Some(n) = self.noeud(courant) {
            if n.parent == AUCUN {
                break;
            }
            liste.push(n.parent);
            courant = n.parent;
        }
        liste.reverse();
        liste
    }

    pub fn enfants(&self, i: u32) -> std::ops::Range<u32> {
        match self.noeud(i) {
            Some(n) => n.premier..n.premier + n.nombre,
            None => 0..0,
        }
    }

    /// Enfants du plus gros au plus petit.
    pub fn enfants_tries(&self, i: u32) -> Vec<u32> {
        let mut liste: Vec<u32> = self.enfants(i).collect();
        liste.sort_by_key(|&e| std::cmp::Reverse(self.noeud(e).map_or(0, |n| n.taille)));
        liste
    }

    /// Le nœud d'un chemin sous la racine (noms comparés sans tenir compte de la casse).
    pub fn trouver(&self, chemin: &Path) -> Option<u32> {
        let relatif = chemin.strip_prefix(&self.racine).ok()?;
        let mut courant = 0u32;
        for morceau in relatif.components() {
            let nom = morceau.as_os_str().to_string_lossy().to_lowercase();
            courant = self.enfants(courant).find(|&e| self.nom(e).to_lowercase() == nom)?;
        }
        Some(courant)
    }
}

/// Avancement partagé avec l'interface, et demande d'annulation.
#[derive(Default)]
pub struct Progression {
    pub fichiers: AtomicU64,
    pub taille: AtomicU64,
    pub dossiers: AtomicU64,
    /// Scan rapide : octets de la MFT lus, sur combien.
    pub lus: AtomicU64,
    pub a_lire: AtomicU64,
    en_cours: Mutex<String>,
    arreter: AtomicBool,
}

/// Ce que l'interface affiche pendant le parcours.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Avancee {
    pub fichiers: u64,
    pub taille: u64,
    pub dossiers: u64,
    pub en_cours: String,
    /// Scan rapide : part de la MFT lue (`lus` sur `a_lire`) ; zéro pour le parcours standard.
    pub lus: u64,
    pub a_lire: u64,
}

impl Progression {
    pub fn annuler(&self) {
        self.arreter.store(true, Ordering::SeqCst);
    }

    pub fn annule(&self) -> bool {
        self.arreter.load(Ordering::Relaxed)
    }

    pub fn instantane(&self) -> Avancee {
        Avancee {
            fichiers: self.fichiers.load(Ordering::Relaxed),
            taille: self.taille.load(Ordering::Relaxed),
            dossiers: self.dossiers.load(Ordering::Relaxed),
            en_cours: verrou(&self.en_cours).clone(),
            lus: self.lus.load(Ordering::Relaxed),
            a_lire: self.a_lire.load(Ordering::Relaxed),
        }
    }

    pub(crate) fn decrire(&self, texte: &str) {
        if let Ok(mut en_cours) = self.en_cours.try_lock() {
            texte.clone_into(&mut en_cours);
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ErreurDisque {
    #[error("{0}")]
    Refuse(String),
    #[error("{0} : {1}")]
    Illisible(String, std::io::Error),
}

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// « c: », « C:\ » → « C:\ », si c'est un disque fixe local en NTFS ou ReFS, et pas un lecteur `subst`.
/// Les lecteurs virtuels (Google Drive), réseau ou amovibles sont refusés.
pub fn verifier_volume(texte: &str) -> Result<String, ErreurDisque> {
    let t = texte.trim().trim_end_matches(['\\', '/']);
    let mut lettres = t.chars();
    let (Some(l), Some(':'), None) = (lettres.next(), lettres.next(), lettres.next()) else {
        return Err(ErreurDisque::Refuse(format!("« {texte} » n’est pas un volume (exemple : C:)")));
    };
    if !l.is_ascii_alphabetic() {
        return Err(ErreurDisque::Refuse(format!("« {texte} » n’est pas un volume (exemple : C:)")));
    }
    let racine = format!("{}:\\", l.to_ascii_uppercase());
    if win::lecteur_subst(&racine) {
        return Err(ErreurDisque::Refuse(format!("{racine} est un dossier présenté comme un disque (subst)")));
    }
    win::volume_local_avec_corbeille(&racine).map_err(ErreurDisque::Refuse)?;
    Ok(racine)
}

/// Vrai si le volume (« C:\ ») est en NTFS : le scan rapide (spec 006) n'est possible que là.
pub fn est_ntfs(racine: &str) -> bool {
    win::systeme_ntfs(racine)
}

/// Les volumes qu'on peut parcourir sur ce PC (« C:\ », « D:\ »…).
pub fn volumes() -> Vec<String> {
    ('A'..='Z').filter_map(|l| verifier_volume(&format!("{l}:")).ok()).collect()
}

/// Parcourt un volume entier («  C: »), après [`verifier_volume`].
pub fn parcourir_volume(volume: &str, progression: &Progression) -> Result<Arbre, ErreurDisque> {
    let racine = verifier_volume(volume)?;
    parcourir(Path::new(&racine), progression)
}

/// Comme [`parcourir_volume`], sans jamais lire les dossiers `exclus` (réglages, spec 007).
pub fn parcourir_volume_sans(
    volume: &str,
    progression: &Progression,
    exclus: &[PathBuf],
) -> Result<Arbre, ErreurDisque> {
    let racine = verifier_volume(volume)?;
    parcourir_sans(Path::new(&racine), progression, exclus)
}

struct Partage<'a> {
    arbre: Mutex<(Noeuds, Noms)>,
    /// Identifiants des fichiers déjà comptés, en 64 parts pour que les fils ne s'attendent pas.
    vus: Vec<Mutex<HashSet<u64>>>,
    progression: &'a Progression,
    illisibles: AtomicU64,
    liens: AtomicU64,
    en_ligne: AtomicU64,
    exclus: &'a [PathBuf],
}

impl Partage<'_> {
    /// Vrai la première fois qu'un fichier (lien physique compris) est vu.
    fn premiere_fois(&self, id: &[u8; 16]) -> bool {
        let mut bas = [0u8; 8];
        let mut haut = [0u8; 8];
        bas.copy_from_slice(&id[..8]);
        haut.copy_from_slice(&id[8..]);
        let cle = u64::from_le_bytes(bas) ^ u64::from_le_bytes(haut).rotate_left(29);
        verrou(&self.vus[(cle % 64) as usize]).insert(cle)
    }

    fn marquer(&self, i: u32, drapeau: u8) {
        if let Some(n) = verrou(&self.arbre).0.modifier(i) {
            n.drapeaux |= drapeau;
        }
    }
}

/// Parcourt un dossier (ou la racine d'un volume) et construit son arbre. Annulable par
/// [`Progression::annuler`] : l'arbre rendu est alors partiel (`complet` faux).
pub fn parcourir(racine: &Path, progression: &Progression) -> Result<Arbre, ErreurDisque> {
    parcourir_sans(racine, progression, &[])
}

/// Comme [`parcourir`], sans jamais lire les dossiers `exclus` : ils sont montrés, marqués
/// [`EXCLU`], vides.
pub fn parcourir_sans(racine: &Path, progression: &Progression, exclus: &[PathBuf]) -> Result<Arbre, ErreurDisque> {
    let debut = Instant::now();
    let meta =
        std::fs::symlink_metadata(racine).map_err(|e| ErreurDisque::Illisible(racine.display().to_string(), e))?;
    if !meta.is_dir() || std::os::windows::fs::MetadataExt::file_attributes(&meta) & win::ATTR_REPARSE != 0 {
        return Err(ErreurDisque::Refuse(format!("{} n’est pas un dossier", racine.display())));
    }
    let mut noeuds = Noeuds::default();
    noeuds.pousser(Noeud {
        taille: 0,
        parent: AUCUN,
        premier: 0,
        nombre: 0,
        nom: 0,
        modifie: 0,
        nom_long: 0,
        genre: Genre::Dossier,
        drapeaux: 0,
    });
    let partage = Partage {
        arbre: Mutex::new((noeuds, Noms::default())),
        vus: (0..64).map(|_| Mutex::new(HashSet::new())).collect(),
        progression,
        illisibles: AtomicU64::new(0),
        liens: AtomicU64::new(0),
        en_ligne: AtomicU64::new(0),
        exclus,
    };
    let depart = racine.to_path_buf();
    rayon::scope(|portee| explorer(0, depart, &partage, portee));

    let (mut noeuds, noms) = partage.arbre.into_inner().unwrap_or_else(|e| e.into_inner());
    // Agrégation à rebours : chaque enfant est rangé après son parent.
    for i in (1..noeuds.longueur as u32).rev() {
        let Some(&n) = noeuds.lire(i) else { continue };
        if let Some(p) = noeuds.modifier(n.parent) {
            p.taille += n.taille;
            p.modifie = p.modifie.max(n.modifie);
        }
    }
    let fichiers = progression.fichiers.load(Ordering::Relaxed);
    let dossiers = progression.dossiers.load(Ordering::Relaxed);
    Ok(Arbre {
        noeuds,
        noms,
        racine: racine.to_path_buf(),
        fichiers,
        dossiers,
        illisibles: partage.illisibles.load(Ordering::Relaxed),
        liens: partage.liens.load(Ordering::Relaxed),
        en_ligne: partage.en_ligne.load(Ordering::Relaxed),
        complet: !progression.annule(),
        duree_ms: debut.elapsed().as_millis() as u64,
        rapide: false,
        rejetes: 0,
    })
}

fn explorer<'a>(index: u32, chemin: PathBuf, p: &'a Partage<'a>, portee: &rayon::Scope<'a>) {
    if p.progression.annule() {
        p.marquer(index, INACHEVE);
        return;
    }
    let mut entrees: Vec<EntreeDossier> = Vec::new();
    if win::lire_dossier(&chemin, &mut |e| entrees.push(e)).is_err() {
        p.marquer(index, ILLISIBLE);
        p.illisibles.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let mut enfants: Vec<(Noeud, String)> = Vec::with_capacity(entrees.len());
    let mut sous_dossiers: Vec<(usize, std::ffi::OsString)> = Vec::new();
    let (mut fichiers, mut taille) = (0u64, 0u64);
    for e in entrees {
        let nom = e.nom.to_string_lossy().into_owned();
        let mut n = Noeud {
            taille: 0,
            parent: index,
            premier: 0,
            nombre: 0,
            nom: 0,
            modifie: e.modifie.map_or(0, |m| m.min(u64::from(u32::MAX)) as u32),
            nom_long: 0,
            genre: Genre::Fichier,
            drapeaux: 0,
        };
        let dossier = e.attributs & DOSSIER != 0;
        if dossier && e.attributs & win::ATTR_REPARSE != 0 {
            n.genre = Genre::Lien;
            p.liens.fetch_add(1, Ordering::Relaxed);
        } else if dossier && !p.exclus.is_empty() && crate::reglages::est_exclu(&chemin.join(&e.nom), p.exclus) {
            n.genre = Genre::Dossier;
            n.drapeaux |= EXCLU;
        } else if dossier {
            n.genre = Genre::Dossier;
            sous_dossiers.push((enfants.len(), e.nom));
        } else if e.reparse == TAG_LIEN_SYMBOLIQUE || e.reparse == TAG_JONCTION {
            n.genre = Genre::Lien;
            p.liens.fetch_add(1, Ordering::Relaxed);
        } else {
            fichiers += 1;
            if e.attributs & ATTR_EN_LIGNE != 0 {
                n.drapeaux |= EN_LIGNE;
                p.en_ligne.fetch_add(1, Ordering::Relaxed);
            } else {
                let occupe = if e.attributs & (win::ATTR_COMPRESSE | win::ATTR_CREUX) != 0 {
                    // Rares : la liste du dossier ne dit pas ce qu'ils occupent vraiment.
                    win::taille_occupee(&chemin.join(&e.nom)).unwrap_or(e.taille_disque)
                } else {
                    e.taille_disque
                };
                if occupe > 0 && !p.premiere_fois(&e.id) {
                    n.drapeaux |= LIEN_PHYSIQUE;
                } else {
                    n.taille = occupe;
                    taille += occupe;
                }
            }
        }
        enfants.push((n, nom));
    }
    let premier = {
        let mut arbre = verrou(&p.arbre);
        let (noeuds, noms) = &mut *arbre;
        let premier = noeuds.longueur as u32;
        let nombre = enfants.len() as u32;
        for (mut n, nom) in enfants {
            let nom = if nom.len() > usize::from(u16::MAX) { &nom[..0] } else { nom.as_str() };
            n.nom = noms.ajouter(nom);
            n.nom_long = nom.len() as u16;
            noeuds.pousser(n);
        }
        if let Some(d) = noeuds.modifier(index) {
            d.premier = premier;
            d.nombre = nombre;
        }
        premier
    };
    let pr = p.progression;
    pr.fichiers.fetch_add(fichiers, Ordering::Relaxed);
    pr.taille.fetch_add(taille, Ordering::Relaxed);
    pr.dossiers.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut en_cours) = pr.en_cours.try_lock() {
        *en_cours = chemin.display().to_string();
    }
    for (position, nom) in sous_dossiers {
        let i = premier + position as u32;
        let suite = chemin.join(nom);
        portee.spawn(move |portee| explorer(i, suite, p, portee));
    }
}

/// Plus grande mémoire occupée par ce processus (pour les bancs).
pub fn memoire_crete() -> Option<u64> {
    win::memoire_crete()
}

/// Construit un arbre nœud par nœud, dans l'ordre où les enfants d'un dossier sont contigus et
/// rangés après lui (scan rapide, lecture d'un arbre reçu de l'aide élevée).
pub(crate) struct Batisseur {
    noeuds: Noeuds,
    pub(crate) noms: Noms,
}

impl Batisseur {
    /// Commence par la racine (nœud 0), avec des noms déjà rangés.
    pub(crate) fn nouveau(noms: Noms, modifie: u32) -> Self {
        let mut noeuds = Noeuds::default();
        noeuds.pousser(Noeud {
            taille: 0,
            parent: AUCUN,
            premier: 0,
            nombre: 0,
            nom: 0,
            modifie,
            nom_long: 0,
            genre: Genre::Dossier,
            drapeaux: 0,
        });
        Batisseur { noeuds, noms }
    }

    pub(crate) fn len(&self) -> u32 {
        self.noeuds.longueur as u32
    }

    pub(crate) fn genre(&self, i: u32) -> Option<Genre> {
        self.noeuds.lire(i).map(|n| n.genre)
    }

    /// Ajoute un nœud dont le nom est déjà rangé ; rend son numéro.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn pousser(
        &mut self,
        parent: u32,
        nom: (u32, u16),
        genre: Genre,
        taille: u64,
        modifie: u32,
        drapeaux: u8,
    ) -> u32 {
        let i = self.len();
        self.noeuds.pousser(Noeud {
            taille,
            parent,
            premier: 0,
            nombre: 0,
            nom: nom.0,
            modifie,
            nom_long: nom.1,
            genre,
            drapeaux,
        });
        i
    }

    pub(crate) fn fixer_enfants(&mut self, parent: u32, premier: u32, nombre: u32) {
        if let Some(n) = self.noeuds.modifier(parent) {
            n.premier = premier;
            n.nombre = nombre;
        }
    }

    /// Agrège les tailles et les dates à rebours, et rend l'arbre.
    pub(crate) fn finir(mut self, racine: PathBuf, compteurs: Compteurs) -> Arbre {
        agreger(&mut self.noeuds);
        Arbre {
            noeuds: self.noeuds,
            noms: self.noms,
            racine,
            fichiers: compteurs.fichiers,
            dossiers: compteurs.dossiers,
            illisibles: compteurs.illisibles,
            liens: compteurs.liens,
            en_ligne: compteurs.en_ligne,
            complet: compteurs.complet,
            duree_ms: compteurs.duree_ms,
            rapide: compteurs.rapide,
            rejetes: compteurs.rejetes,
        }
    }
}

/// Les totaux d'un arbre, à part des nœuds.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Compteurs {
    pub fichiers: u64,
    pub dossiers: u64,
    pub illisibles: u64,
    pub liens: u64,
    pub en_ligne: u64,
    pub complet: bool,
    pub duree_ms: u64,
    pub rapide: bool,
    pub rejetes: u64,
}

fn agreger(noeuds: &mut Noeuds) {
    for i in (1..noeuds.longueur as u32).rev() {
        let Some(&n) = noeuds.lire(i) else { continue };
        if let Some(p) = noeuds.modifier(n.parent) {
            p.taille = p.taille.saturating_add(n.taille);
            p.modifie = p.modifie.max(n.modifie);
        }
    }
}

const MAGIQUE: &[u8; 8] = b"CLNARB01";
/// Au-delà, un arbre reçu est refusé (aucun volume réel n'en approche).
const NOEUDS_MAX: u64 = 500_000_000;

fn ecrire_u64(w: &mut impl Write, v: u64) -> io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

fn lire_octets<const N: usize>(r: &mut impl Read) -> io::Result<[u8; N]> {
    let mut b = [0u8; N];
    r.read_exact(&mut b)?;
    Ok(b)
}

fn lire_u64(r: &mut impl Read) -> io::Result<u64> {
    Ok(u64::from_le_bytes(lire_octets::<8>(r)?))
}

fn invalide(raison: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("arbre reçu invalide : {raison}"))
}

impl Arbre {
    /// Retire de l'arbre les dossiers `exclus` (scan rapide : la MFT est lue d'un bloc) : ils
    /// restent montrés, marqués [`EXCLU`], sans enfants, et toutes les tailles et tous les
    /// comptes sont refaits sans eux.
    pub fn exclure(&mut self, exclus: &[PathBuf]) {
        let mut touche = false;
        for e in exclus {
            if let Some(i) = self.trouver(e).filter(|&i| i != 0)
                && let Some(n) = self.noeuds.modifier(i)
                && n.genre == Genre::Dossier
            {
                n.drapeaux |= EXCLU;
                n.nombre = 0;
                touche = true;
            }
        }
        if !touche {
            return;
        }
        // Un nœud est retiré si son parent l'est ou ne le compte plus parmi ses enfants.
        let longueur = self.len() as u32;
        let mut retire = vec![false; longueur as usize];
        let (mut fichiers, mut dossiers, mut liens, mut en_ligne) = (0u64, 1u64, 0u64, 0u64);
        for i in 1..longueur {
            let Some(&n) = self.noeuds.lire(i) else { continue };
            let Some(&p) = self.noeuds.lire(n.parent) else { continue };
            let r = retire[n.parent as usize] || i < p.premier || i >= p.premier + p.nombre;
            retire[i as usize] = r;
            if !r {
                match n.genre {
                    Genre::Fichier => fichiers += 1,
                    Genre::Dossier => dossiers += 1,
                    Genre::Lien => liens += 1,
                }
                if n.drapeaux & EN_LIGNE != 0 {
                    en_ligne += 1;
                }
            }
        }
        // Les retirés ne comptent plus rien ; les dossiers sont refaits à partir des fichiers.
        for i in 0..longueur {
            if let Some(n) = self.noeuds.modifier(i)
                && (n.genre == Genre::Dossier || retire[i as usize])
            {
                n.taille = 0;
            }
        }
        for i in (1..longueur).rev() {
            if retire[i as usize] {
                continue;
            }
            let Some(&n) = self.noeuds.lire(i) else { continue };
            if let Some(p) = self.noeuds.modifier(n.parent) {
                p.taille = p.taille.saturating_add(n.taille);
            }
        }
        self.fichiers = fichiers;
        self.dossiers = dossiers;
        self.liens = liens;
        self.en_ligne = en_ligne;
    }

    /// Écrit l'arbre en binaire (aide élevée vers processus principal) : les tailles déjà
    /// agrégées, nœud par nœud dans l'ordre.
    pub fn ecrire(&self, w: &mut impl Write) -> io::Result<()> {
        w.write_all(MAGIQUE)?;
        ecrire_u64(w, self.len() as u64)?;
        let racine = self.racine.to_string_lossy();
        ecrire_u64(w, racine.len() as u64)?;
        w.write_all(racine.as_bytes())?;
        for v in [self.fichiers, self.dossiers, self.illisibles, self.liens, self.en_ligne, self.duree_ms, self.rejetes]
        {
            ecrire_u64(w, v)?;
        }
        w.write_all(&[u8::from(self.complet), u8::from(self.rapide)])?;
        for i in 0..self.len() as u32 {
            let Some(n) = self.noeud(i) else { break };
            let nom = self.noms.lire(n.nom, n.nom_long).as_bytes();
            let mut tete = [0u8; 28];
            tete[0..8].copy_from_slice(&n.taille.to_le_bytes());
            tete[8..12].copy_from_slice(&n.parent.to_le_bytes());
            tete[12..16].copy_from_slice(&n.premier.to_le_bytes());
            tete[16..20].copy_from_slice(&n.nombre.to_le_bytes());
            tete[20..24].copy_from_slice(&n.modifie.to_le_bytes());
            tete[24] = n.genre as u8;
            tete[25] = n.drapeaux;
            tete[26..28].copy_from_slice(&(nom.len() as u16).to_le_bytes());
            w.write_all(&tete)?;
            w.write_all(nom)?;
        }
        w.flush()
    }

    /// Relit un arbre écrit par [`Arbre::ecrire`], en vérifiant tout : un arbre incohérent est
    /// refusé, jamais de panique ni d'indice hors bornes.
    pub fn lire(r: &mut impl Read) -> io::Result<Arbre> {
        if &lire_octets::<8>(r)? != MAGIQUE {
            return Err(invalide("en-tête"));
        }
        let longueur = lire_u64(r)?;
        if longueur == 0 || longueur > NOEUDS_MAX {
            return Err(invalide("nombre de nœuds"));
        }
        let long_racine = lire_u64(r)?;
        if long_racine > 4096 {
            return Err(invalide("racine"));
        }
        let mut racine = vec![0u8; long_racine as usize];
        r.read_exact(&mut racine)?;
        let racine = String::from_utf8(racine).map_err(|_| invalide("racine"))?;
        let mut c = Compteurs {
            fichiers: lire_u64(r)?,
            dossiers: lire_u64(r)?,
            illisibles: lire_u64(r)?,
            liens: lire_u64(r)?,
            en_ligne: lire_u64(r)?,
            duree_ms: lire_u64(r)?,
            rejetes: lire_u64(r)?,
            ..Compteurs::default()
        };
        let [complet, rapide] = lire_octets::<2>(r)?;
        c.complet = complet == 1;
        c.rapide = rapide == 1;
        let mut noeuds = Noeuds::default();
        let mut noms = Noms::default();
        let mut nom = Vec::new();
        for i in 0..longueur as u32 {
            let tete = lire_octets::<28>(r)?;
            let u32_a = |o: usize| u32::from_le_bytes([tete[o], tete[o + 1], tete[o + 2], tete[o + 3]]);
            let mut taille = [0u8; 8];
            taille.copy_from_slice(&tete[0..8]);
            let parent = u32_a(8);
            let genre = match tete[24] {
                0 => Genre::Dossier,
                1 => Genre::Fichier,
                2 => Genre::Lien,
                _ => return Err(invalide("genre")),
            };
            if (i == 0) != (parent == AUCUN) || (i > 0 && parent >= i) {
                return Err(invalide("parent"));
            }
            nom.resize(usize::from(u16::from_le_bytes([tete[26], tete[27]])), 0);
            r.read_exact(&mut nom)?;
            let texte = std::str::from_utf8(&nom).map_err(|_| invalide("nom"))?;
            let (position, long) = noms.ranger(texte);
            noeuds.pousser(Noeud {
                taille: u64::from_le_bytes(taille),
                parent,
                premier: u32_a(12),
                nombre: u32_a(16),
                nom: position,
                modifie: u32_a(20),
                nom_long: long,
                genre,
                drapeaux: tete[25],
            });
        }
        // Chaque nœud est dans la plage d'enfants de son parent, et chaque plage reste dans l'arbre.
        for i in 0..longueur as u32 {
            let Some(&n) = noeuds.lire(i) else { return Err(invalide("nœud")) };
            if n.nombre > 0 && (n.premier <= i || u64::from(n.premier) + u64::from(n.nombre) > longueur) {
                return Err(invalide("enfants"));
            }
            if i > 0 {
                let p = noeuds.lire(n.parent).ok_or_else(|| invalide("parent"))?;
                if i < p.premier || i >= p.premier + p.nombre {
                    return Err(invalide("enfants"));
                }
            }
        }
        Ok(Arbre {
            noeuds,
            noms,
            racine: PathBuf::from(racine),
            fichiers: c.fichiers,
            dossiers: c.dossiers,
            illisibles: c.illisibles,
            liens: c.liens,
            en_ligne: c.en_ligne,
            complet: c.complet,
            duree_ms: c.duree_ms,
            rapide: c.rapide,
            rejetes: c.rejetes,
        })
    }
}
