//! Doublons et plus gros fichiers (spec 009). **Lecture seule** : rien n'est déplacé ici ; le retrait
//! passe par l'aperçu et la corbeille habituels.
//!
//! Méthode : fichiers de plus de 100 Mo pris dans l'arbre du disque, regroupés par longueur, puis
//! empreinte du premier et du dernier Mo, puis SHA-256 complet (calculé par Windows). Un blob déjà
//! nommé par son empreinte (Hugging Face, Ollama) n'est pas relu : son nom fait foi.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Instant, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::disque::{Arbre, EN_LIGNE, EXCLU, Genre, Progression, SYSTEME};
use crate::win;

/// Taille minimale d'un fichier examiné : 100 Mo.
pub const SEUIL: u64 = 100 << 20;

const FORMAT: u32 = 1;

/// Un fichier à examiner.
#[derive(Debug, Clone)]
pub struct Candidat {
    pub chemin: PathBuf,
    /// Taille sur le disque (ce que le retrait libère).
    pub taille: u64,
    /// Nœud de l'arbre, pour l'Explorateur et les règles du catalogue.
    pub noeud: Option<u32>,
}

/// Une copie d'un groupe.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Copie {
    pub chemin: PathBuf,
    pub taille: u64,
    pub noeud: Option<u32>,
    /// Dernière écriture au moment de l'empreinte (nanosecondes depuis 1970) : une copie modifiée
    /// depuis n'est plus retirée.
    pub modifie_ns: u64,
}

/// Des fichiers au contenu identique (même SHA-256 complet).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Groupe {
    /// SHA-256 en hexadécimal.
    pub empreinte: String,
    /// Longueur d'une copie, en octets.
    pub longueur: u64,
    pub copies: Vec<Copie>,
}

impl Groupe {
    /// Place rendue en gardant une seule copie (la plus grosse sur le disque, par prudence).
    pub fn recuperable(&self) -> u64 {
        let total: u64 = self.copies.iter().map(|c| c.taille).sum();
        total - self.copies.iter().map(|c| c.taille).max().unwrap_or(0)
    }
}

/// Résultat d'une recherche.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Resultat {
    /// Triés par place récupérable, la plus grande d'abord.
    pub groupes: Vec<Groupe>,
    /// Fichiers de plus de 100 Mo examinés.
    pub candidats: u64,
    /// Octets lus pour les empreintes (hors cache et blobs nommés).
    pub lus: u64,
    /// Fichiers illisibles (en cours d'utilisation, droits) : laissés de côté.
    pub ignores: u64,
    pub duree_ms: u64,
    /// Faux si la recherche a été arrêtée : les groupes trouvés jusque-là restent justes.
    pub complet: bool,
}

/// Les fichiers d'au moins `seuil` octets sur le disque, hors fichiers « en ligne seulement ».
/// Un second lien physique a une taille nulle dans l'arbre : il n'est jamais candidat.
pub fn candidats(arbre: &Arbre, seuil: u64) -> Vec<Candidat> {
    (0..arbre.len() as u32)
        .filter(|&i| {
            arbre.noeud(i).is_some_and(|n| {
                n.genre == Genre::Fichier && n.taille >= seuil.max(1) && n.drapeaux & (EN_LIGNE | EXCLU | SYSTEME) == 0
            })
        })
        .map(|i| Candidat { chemin: arbre.chemin(i), taille: arbre.noeud(i).map_or(0, |n| n.taille), noeud: Some(i) })
        .collect()
}

/// Les `n` plus gros fichiers de l'arbre, du plus gros au plus petit.
pub fn plus_gros(arbre: &Arbre, n: usize) -> Vec<u32> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let mut tas: BinaryHeap<Reverse<(u64, u32)>> = BinaryHeap::with_capacity(n + 1);
    for i in 0..arbre.len() as u32 {
        let Some(noeud) = arbre.noeud(i) else { continue };
        if noeud.genre != Genre::Fichier || noeud.taille == 0 || noeud.drapeaux & SYSTEME != 0 {
            continue;
        }
        if tas.len() < n {
            tas.push(Reverse((noeud.taille, i)));
        } else if tas.peek().is_some_and(|Reverse((t, _))| noeud.taille > *t) {
            tas.pop();
            tas.push(Reverse((noeud.taille, i)));
        }
    }
    let mut liste: Vec<(u64, u32)> = tas.into_iter().map(|Reverse(x)| x).collect();
    liste.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    liste.into_iter().map(|(_, i)| i).collect()
}

/// L'empreinte qu'un nom donne déjà : `…\blobs\<64 hex>` (Hugging Face) ou `…\blobs\sha256-<64 hex>`
/// (Ollama). Rend l'hexadécimal en minuscules.
pub fn empreinte_nommee(chemin: &Path) -> Option<String> {
    let parent = chemin.parent()?.file_name()?.to_str()?;
    if !parent.eq_ignore_ascii_case("blobs") {
        return None;
    }
    let nom = chemin.file_name()?.to_str()?;
    let hex = nom.strip_prefix("sha256-").unwrap_or(nom);
    (hex.len() == 64 && hex.bytes().all(|o| o.is_ascii_hexdigit())).then(|| hex.to_ascii_lowercase())
}

/// Raison affichée pour une copie dans un dossier synchronisé.
pub const RAISON_SYNC: &str = "Dossier synchronisé : Clean n’y touche jamais.";
/// Raison affichée pour une copie dans un dossier de jeu.
pub const RAISON_JEU: &str = "Fichier d’un jeu : passez par son lanceur.";

/// Une copie dans Drive, OneDrive, Dropbox, iCloud ou un dossier de jeu n'est jamais proposée :
/// la raison, d'après les noms de dossiers du chemin.
pub fn protection_par_chemin(chemin: &Path) -> Option<&'static str> {
    const SYNC: [&str; 7] =
        ["dropbox", "google drive", "drivefs", "my drive", "mon drive", "icloud drive", "iclouddrive"];
    const JEUX: [&str; 9] = [
        "steamapps",
        "steamlibrary",
        "epic games",
        "gog games",
        "gog galaxy",
        "ea games",
        "ubisoft game launcher",
        "xboxgames",
        "riot games",
    ];
    let dossiers = chemin.parent()?;
    for morceau in dossiers.components() {
        let nom = morceau.as_os_str().to_string_lossy().to_lowercase();
        if nom.starts_with("onedrive") || SYNC.contains(&nom.as_str()) {
            return Some(RAISON_SYNC);
        }
        if JEUX.contains(&nom.as_str()) {
            return Some(RAISON_JEU);
        }
    }
    None
}

/// Longueur et date d'un fichier, telles que Windows les donne maintenant.
pub fn etat_fichier(chemin: &Path) -> io::Result<(u64, u64)> {
    let m = fs::symlink_metadata(chemin)?;
    if !m.is_file() {
        return Err(io::Error::other("ce n'est plus un fichier"));
    }
    let modifie = m.modified()?.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    Ok((m.len(), modifie))
}

/// Vrai si la copie n'a pas changé depuis son empreinte (même longueur, même date).
pub fn inchangee(copie: &Copie, longueur: u64) -> bool {
    etat_fichier(&copie.chemin).is_ok_and(|e| e == (longueur, copie.modifie_ns))
}

// ---------- Cache des empreintes ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct Entree {
    longueur: u64,
    modifie_ns: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bords: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    complete: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Fichier {
    format: u32,
    fichiers: BTreeMap<String, Entree>,
}

/// Empreintes déjà calculées, gardées entre deux recherches (`%LOCALAPPDATA%\Clean\empreintes.json`).
/// Une entrée ne sert que si la longueur et la date du fichier n'ont pas changé.
#[derive(Debug, Default)]
pub struct Empreintes {
    chemin: Option<PathBuf>,
    fichiers: BTreeMap<String, Entree>,
}

impl Empreintes {
    pub fn par_defaut() -> Empreintes {
        let chemin = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Clean").join("empreintes.json"));
        match chemin {
            Some(c) => Empreintes::lire(&c),
            None => Empreintes::default(),
        }
    }

    /// Lit le cache ; absent, illisible ou d'un autre format : cache vide.
    pub fn lire(chemin: &Path) -> Empreintes {
        let fichiers = fs::read(chemin)
            .ok()
            .and_then(|o| serde_json::from_slice::<Fichier>(&o).ok())
            .filter(|f| f.format == FORMAT)
            .map(|f| f.fichiers)
            .unwrap_or_default();
        Empreintes { chemin: Some(chemin.to_path_buf()), fichiers }
    }

    pub fn ecrire(&self) -> io::Result<()> {
        let Some(chemin) = &self.chemin else { return Ok(()) };
        if let Some(dossier) = chemin.parent() {
            fs::create_dir_all(dossier)?;
        }
        let texte = serde_json::to_vec(&Fichier { format: FORMAT, fichiers: self.fichiers.clone() })
            .map_err(io::Error::other)?;
        let provisoire = chemin.with_extension("json.nouveau");
        fs::write(&provisoire, texte)?;
        fs::rename(&provisoire, chemin)
    }

    pub fn len(&self) -> usize {
        self.fichiers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fichiers.is_empty()
    }

    fn entree(&mut self, chemin: &Path, longueur: u64, modifie_ns: u64) -> &mut Entree {
        let cle = chemin.to_string_lossy().into_owned();
        let e = self.fichiers.entry(cle).or_insert(Entree { longueur, modifie_ns, bords: None, complete: None });
        if e.longueur != longueur || e.modifie_ns != modifie_ns {
            *e = Entree { longueur, modifie_ns, bords: None, complete: None };
        }
        e
    }

    /// Oublie les fichiers sous `racine` qui n'ont pas été vus par cette recherche.
    fn garder(&mut self, racine: &Path, vus: &HashSet<String>) {
        let racine = racine.to_string_lossy().to_lowercase();
        self.fichiers.retain(|cle, _| vus.contains(cle) || !cle.to_lowercase().starts_with(&racine));
    }
}

// ---------- Recherche ----------

fn hex(octets: &[u8; 32]) -> String {
    use std::fmt::Write;
    octets.iter().fold(String::with_capacity(64), |mut s, o| {
        let _ = write!(s, "{o:02x}");
        s
    })
}

struct Fiche {
    chemin: PathBuf,
    taille: u64,
    noeud: Option<u32>,
    modifie_ns: u64,
    nommee: Option<String>,
}

/// Cherche les doublons parmi `candidats`. `racine` borne le ménage du cache (les fichiers d'autres
/// volumes y restent). La lecture se fait à faible priorité ; `progression` donne l'avancement
/// (`lus` sur `a_lire`, en octets) et permet d'arrêter.
pub fn chercher(
    racine: &Path,
    candidats: Vec<Candidat>,
    cache: &mut Empreintes,
    progression: &Progression,
) -> Resultat {
    let debut = Instant::now();
    let _priorite = win::empreinte::ArrierePlan::commencer();
    let mut resultat = Resultat { candidats: candidats.len() as u64, complet: true, ..Resultat::default() };
    let mut vus = HashSet::new();

    // Longueur réelle et date de chaque candidat, puis regroupement par longueur.
    let mut par_longueur: BTreeMap<u64, Vec<Fiche>> = BTreeMap::new();
    for c in candidats {
        if progression.annule() {
            resultat.complet = false;
            break;
        }
        match etat_fichier(&c.chemin) {
            Ok((longueur, modifie_ns)) => {
                vus.insert(c.chemin.to_string_lossy().into_owned());
                let nommee = empreinte_nommee(&c.chemin);
                par_longueur.entry(longueur).or_default().push(Fiche {
                    chemin: c.chemin,
                    taille: c.taille,
                    noeud: c.noeud,
                    modifie_ns,
                    nommee,
                });
            }
            Err(_) => resultat.ignores += 1,
        }
    }
    par_longueur.retain(|_, fiches| fiches.len() > 1);
    progression.a_lire.store(0, Ordering::Relaxed);
    progression.lus.store(0, Ordering::Relaxed);
    progression.fichiers.store(0, Ordering::Relaxed);
    let annule = || progression.annule();

    // Les plus longs d'abord : un arrêt garde les groupes qui rendent le plus de place.
    for (&longueur, fiches) in par_longueur.iter().rev() {
        if !resultat.complet || progression.annule() {
            resultat.complet = false;
            break;
        }
        let mut completes: Vec<Option<String>> = fiches.iter().map(|f| f.nommee.clone()).collect();
        for (i, f) in fiches.iter().enumerate() {
            if completes[i].is_none() {
                completes[i] = cache.entree(&f.chemin, longueur, f.modifie_ns).complete.clone();
            }
        }
        let connues = completes.iter().filter(|c| c.is_some()).count();
        let inconnues: Vec<usize> = (0..fiches.len()).filter(|&i| completes[i].is_none()).collect();

        // Sans empreinte connue, le premier et le dernier Mo départagent d'abord.
        let a_lire_en_entier: Vec<usize> = if connues == 0 && longueur > 2 << 20 {
            let mut bords: HashMap<String, Vec<usize>> = HashMap::new();
            for &i in &inconnues {
                let f = &fiches[i];
                let deja = cache.entree(&f.chemin, longueur, f.modifie_ns).bords.clone();
                let empreinte = match deja {
                    Some(e) => e,
                    None => {
                        progression.a_lire.fetch_add(2 << 20, Ordering::Relaxed);
                        progression.decrire(&f.chemin.to_string_lossy());
                        match win::empreinte::sha256_fichier(&f.chemin, true, &progression.lus, &annule) {
                            Ok(e) => {
                                let e = hex(&e);
                                cache.entree(&f.chemin, longueur, f.modifie_ns).bords = Some(e.clone());
                                e
                            }
                            Err(err) if err.kind() == io::ErrorKind::Interrupted => {
                                resultat.complet = false;
                                break;
                            }
                            Err(_) => {
                                resultat.ignores += 1;
                                continue;
                            }
                        }
                    }
                };
                progression.fichiers.fetch_add(1, Ordering::Relaxed);
                bords.entry(empreinte).or_default().push(i);
            }
            bords.into_values().filter(|v| v.len() > 1).flatten().collect()
        } else if connues + inconnues.len() > 1 {
            inconnues
        } else {
            Vec::new()
        };
        if !resultat.complet {
            break;
        }

        // SHA-256 complet : seul il décide qu'il s'agit du même contenu.
        for i in a_lire_en_entier {
            let f = &fiches[i];
            progression.a_lire.fetch_add(longueur, Ordering::Relaxed);
            progression.decrire(&f.chemin.to_string_lossy());
            match win::empreinte::sha256_fichier(&f.chemin, false, &progression.lus, &annule) {
                Ok(e) => {
                    let e = hex(&e);
                    cache.entree(&f.chemin, longueur, f.modifie_ns).complete = Some(e.clone());
                    completes[i] = Some(e);
                }
                Err(err) if err.kind() == io::ErrorKind::Interrupted => {
                    resultat.complet = false;
                    break;
                }
                Err(_) => resultat.ignores += 1,
            }
            progression.fichiers.fetch_add(1, Ordering::Relaxed);
        }
        if !resultat.complet {
            break;
        }

        // Groupes par empreinte complète ; deux liens physiques d'un même fichier ne font qu'une copie.
        let mut groupes: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, e) in completes.iter().enumerate() {
            if let Some(e) = e {
                groupes.entry(e.clone()).or_default().push(i);
            }
        }
        for (empreinte, indices) in groupes {
            let mut ids = HashSet::new();
            let copies: Vec<Copie> = indices
                .into_iter()
                .filter(|&i| win::id_fichier(&fiches[i].chemin).map_or(true, |id| ids.insert(id)))
                .map(|i| {
                    let f = &fiches[i];
                    Copie { chemin: f.chemin.clone(), taille: f.taille, noeud: f.noeud, modifie_ns: f.modifie_ns }
                })
                .collect();
            if copies.len() > 1 {
                resultat.groupes.push(Groupe { empreinte, longueur, copies });
            }
        }
    }

    resultat.lus = progression.lus.load(Ordering::Relaxed);
    resultat.groupes.sort_by(|a, b| b.recuperable().cmp(&a.recuperable()).then(a.empreinte.cmp(&b.empreinte)));
    if resultat.complet {
        cache.garder(racine, &vus);
    }
    resultat.duree_ms = debut.elapsed().as_millis() as u64;
    resultat
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disque;

    fn bac(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join("clean-essai").join(format!("doublons-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn ecrire(chemin: &Path, octets: &[u8]) {
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(chemin, octets).unwrap();
    }

    /// Contenu pseudo-aléatoire de `mo` Mo, différent selon `graine`.
    fn contenu(mo: usize, graine: u64) -> Vec<u8> {
        let mut x = graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        (0..mo << 20)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x as u8
            })
            .collect()
    }

    fn chercher_dans(racine: &Path, seuil: u64, cache: &mut Empreintes) -> (Resultat, u64) {
        let p = Progression::default();
        let arbre = disque::parcourir(racine, &p).unwrap();
        let p = Progression::default();
        let r = chercher(racine, candidats(&arbre, seuil), cache, &p);
        let lus = p.lus.load(Ordering::Relaxed);
        (r, lus)
    }

    fn noms(g: &Groupe) -> Vec<String> {
        let mut v: Vec<String> =
            g.copies.iter().map(|c| c.chemin.file_name().unwrap().to_string_lossy().into()).collect();
        v.sort();
        v
    }

    #[test]
    fn sha256_de_windows() {
        assert_eq!(
            hex(&win::empreinte::sha256(b"abc").unwrap()),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&win::empreinte::sha256(b"").unwrap()),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn copies_protegees_par_le_chemin() {
        for (chemin, raison) in [
            (r"C:\Users\Utilisateur\OneDrive - Travail\modele.gguf", Some(RAISON_SYNC)),
            (r"C:\Users\Utilisateur\OneDrive\a.bin", Some(RAISON_SYNC)),
            (r"D:\Dropbox\a.bin", Some(RAISON_SYNC)),
            (r"C:\Users\Utilisateur\AppData\Local\Google\DriveFS\123\content_cache\a", Some(RAISON_SYNC)),
            (r"C:\Program Files (x86)\Steam\steamapps\common\Jeu\a.pak", Some(RAISON_JEU)),
            (r"D:\SteamLibrary\steamapps\common\Jeu\a.pak", Some(RAISON_JEU)),
            (r"C:\Program Files\Epic Games\Jeu\a.pak", Some(RAISON_JEU)),
            (r"C:\XboxGames\Jeu\a.pak", Some(RAISON_JEU)),
            (r"C:\Users\Utilisateur\.cache\huggingface\hub\a.bin", None),
            (r"C:\Users\Utilisateur\Documents\Dropboxer\a.bin", None),
            (r"C:\Users\Utilisateur\Dropbox.bin", None),
        ] {
            assert_eq!(protection_par_chemin(Path::new(chemin)), raison, "{chemin}");
        }
    }

    #[test]
    fn empreinte_du_nom() {
        let h = "a".repeat(64);
        assert_eq!(empreinte_nommee(&PathBuf::from(format!(r"C:\hf\models--o--m\blobs\{h}"))), Some(h.clone()));
        assert_eq!(
            empreinte_nommee(&PathBuf::from(format!(r"C:\o\models\blobs\sha256-{}", h.to_uppercase()))),
            Some(h.clone())
        );
        assert_eq!(empreinte_nommee(&PathBuf::from(format!(r"C:\o\models\autre\sha256-{h}"))), None);
        assert_eq!(empreinte_nommee(&PathBuf::from(format!(r"C:\o\blobs\sha256-{h}-partial"))), None);
        assert_eq!(empreinte_nommee(&PathBuf::from(r"C:\o\blobs\0123456789abcdef0123456789abcdef01234567")), None);
    }

    #[test]
    fn groupes_par_contenu_et_tri_par_place() {
        let d = bac("groupes");
        let a = contenu(3, 1);
        let b = contenu(4, 2);
        ecrire(&d.join("x").join("a1.bin"), &a);
        ecrire(&d.join("y").join("a2.bin"), &a);
        ecrire(&d.join("z").join("a3.bin"), &a);
        ecrire(&d.join("x").join("b1.bin"), &b);
        ecrire(&d.join("y").join("b2.bin"), &b);
        ecrire(&d.join("seul.bin"), &contenu(3, 9));
        ecrire(&d.join("petit.bin"), &contenu(1, 1));
        let (r, _) = chercher_dans(&d, 2 << 20, &mut Empreintes::default());
        assert!(r.complet);
        assert_eq!(r.candidats, 6);
        assert_eq!(r.groupes.len(), 2, "{r:?}");
        // a : 3 copies de 3 Mo → 6 Mo récupérables ; b : 2 copies de 4 Mo → 4 Mo.
        assert_eq!(noms(&r.groupes[0]), ["a1.bin", "a2.bin", "a3.bin"]);
        assert_eq!(noms(&r.groupes[1]), ["b1.bin", "b2.bin"]);
        assert_eq!(r.groupes[0].empreinte, hex(&win::empreinte::sha256(&a).unwrap()));
        assert!(r.groupes[0].recuperable() >= 6 << 20);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn un_octet_different_au_milieu_n_est_pas_un_doublon() {
        let d = bac("milieu");
        let a = contenu(5, 3);
        let mut b = a.clone();
        b[(5 << 20) / 2] ^= 1;
        ecrire(&d.join("a.bin"), &a);
        ecrire(&d.join("b.bin"), &b);
        let mut cache = Empreintes::default();
        let (r, lus) = chercher_dans(&d, 1 << 20, &mut cache);
        assert!(r.groupes.is_empty(), "{r:?}");
        // Mêmes bords : les deux fichiers ont été lus en entier, et leurs empreintes diffèrent.
        assert_eq!(lus, 2 * (2 << 20) + 2 * (5 << 20));
        let completes: HashSet<_> = cache.fichiers.values().filter_map(|e| e.complete.clone()).collect();
        assert_eq!(completes.len(), 2);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn bords_differents_ne_lisent_pas_le_reste() {
        let d = bac("bords");
        ecrire(&d.join("a.bin"), &contenu(5, 4));
        ecrire(&d.join("b.bin"), &contenu(5, 5));
        let (r, lus) = chercher_dans(&d, 1 << 20, &mut Empreintes::default());
        assert!(r.groupes.is_empty());
        assert_eq!(lus, 2 * (2 << 20));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn blobs_nommes_jamais_relus() {
        let d = bac("blobs");
        let modele = contenu(3, 6);
        let h = hex(&win::empreinte::sha256(&modele).unwrap());
        // Même nom, même longueur : le nom fait foi, même si le contenu (factice ici) diffère.
        ecrire(&d.join("hf").join("models--o--m").join("blobs").join(&h), &modele);
        ecrire(&d.join("ollama").join("models").join("blobs").join(format!("sha256-{h}")), &contenu(3, 7));
        let (r, lus) = chercher_dans(&d, 1 << 20, &mut Empreintes::default());
        assert_eq!(lus, 0, "aucun blob nommé ne doit être lu");
        assert_eq!(r.groupes.len(), 1);
        assert_eq!(r.groupes[0].empreinte, h);

        // Une copie sans nom (LM Studio) est lue en entier et comparée au nom des blobs.
        ecrire(&d.join("lmstudio").join("modele.gguf"), &modele);
        let (r, lus) = chercher_dans(&d, 1 << 20, &mut Empreintes::default());
        assert_eq!(lus, 3 << 20);
        assert_eq!(r.groupes.len(), 1);
        assert_eq!(r.groupes[0].copies.len(), 3);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn cache_reutilise_puis_invalide() {
        let d = bac("cache");
        let a = contenu(3, 8);
        ecrire(&d.join("a1.bin"), &a);
        ecrire(&d.join("a2.bin"), &a);
        let f = d.join("cache").join("empreintes.json");
        let mut cache = Empreintes::lire(&f);
        let (r, lus) = chercher_dans(&d, 1 << 20, &mut cache);
        assert_eq!(r.groupes.len(), 1);
        assert!(lus > 0);
        cache.ecrire().unwrap();

        // Rien n'a changé : aucune lecture.
        let mut cache = Empreintes::lire(&f);
        assert_eq!(cache.len(), 2);
        let (r, lus) = chercher_dans(&d, 1 << 20, &mut cache);
        assert_eq!((r.groupes.len(), lus), (1, 0));

        // Une copie modifiée (même longueur, date changée) est relue, et n'est plus un doublon.
        let mut b = a.clone();
        b[1 << 20] ^= 0xff;
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(d.join("a2.bin"), &b).unwrap();
        let (r, lus) = chercher_dans(&d, 1 << 20, &mut cache);
        assert!(r.groupes.is_empty());
        assert!(lus >= 3 << 20, "{lus}");

        // Cache illisible ou d'un autre format : vide.
        fs::write(&f, "{\"format\": 99, \"fichiers\": {}}").unwrap();
        assert!(Empreintes::lire(&f).is_empty());
        fs::write(&f, "{").unwrap();
        assert!(Empreintes::lire(&f).is_empty());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn liens_physiques_et_fichiers_modifies() {
        let d = bac("liens");
        let a = contenu(3, 10);
        ecrire(&d.join("a.bin"), &a);
        fs::hard_link(d.join("a.bin"), d.join("a-lien.bin")).unwrap();
        let (r, _) = chercher_dans(&d, 1 << 20, &mut Empreintes::default());
        assert!(r.groupes.is_empty(), "un même fichier par deux liens n'est pas un doublon : {r:?}");

        ecrire(&d.join("b.bin"), &a);
        let (r, _) = chercher_dans(&d, 1 << 20, &mut Empreintes::default());
        assert_eq!(r.groupes.len(), 1);
        let g = &r.groupes[0];
        assert!(g.copies.iter().all(|c| inchangee(c, g.longueur)));
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(d.join("b.bin"), &a).unwrap();
        let b = g.copies.iter().find(|c| c.chemin.ends_with("b.bin")).unwrap();
        assert!(!inchangee(b, g.longueur), "réécrit depuis l'empreinte");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn arret_demande() {
        let d = bac("arret");
        let a = contenu(3, 11);
        ecrire(&d.join("a1.bin"), &a);
        ecrire(&d.join("a2.bin"), &a);
        let p = Progression::default();
        let arbre = disque::parcourir(&d, &p).unwrap();
        p.annuler();
        let r = chercher(&d, candidats(&arbre, 1 << 20), &mut Empreintes::default(), &p);
        assert!(!r.complet);
        assert!(r.groupes.is_empty());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn plus_gros_fichiers() {
        let d = bac("gros");
        for (i, mo) in [1usize, 3, 2].iter().enumerate() {
            ecrire(&d.join(format!("f{i}.bin")), &vec![7u8; mo << 20]);
        }
        let arbre = disque::parcourir(&d, &Progression::default()).unwrap();
        let liste = plus_gros(&arbre, 2);
        let noms: Vec<String> = liste.iter().map(|&i| arbre.nom(i)).collect();
        assert_eq!(noms, ["f1.bin", "f2.bin"]);
        assert_eq!(plus_gros(&arbre, 10).len(), 3);
        assert!(plus_gros(&arbre, 0).is_empty());
        let _ = fs::remove_dir_all(&d);
    }
}
