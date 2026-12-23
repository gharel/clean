//! Aperçu : la liste exacte de ce qui partirait, avant toute action.

use std::collections::HashMap;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;

use serde::Serialize;

use crate::catalogue::{Emplacement, Methode};
use crate::chemins::{self, Interdits, Refus};
use crate::mesure::{Mesure, mesurer_compte};
use crate::win::{self, IdFichier};

/// Un élément qui partirait à la corbeille.
#[derive(Debug, Clone, Serialize)]
pub struct Element {
    pub chemin: PathBuf,
    pub dossier: bool,
    pub mesure: Mesure,
    /// Identité relevée à l'aperçu : l'élément est refusé s'il a été remplacé depuis.
    #[serde(skip)]
    pub(crate) id: IdFichier,
}

/// Ce qui reste en place, avec la raison.
#[derive(Debug, Clone, Serialize)]
pub struct Laisse {
    pub chemin: PathBuf,
    pub raison: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Apercu {
    pub emplacement: PathBuf,
    pub methode: Methode,
    pub elements: Vec<Element>,
    pub laisses: Vec<Laisse>,
    /// Taille sur le disque de ce qui partirait.
    pub taille: u64,
    /// La place qu'il faut dans la corbeille : la plus grande de la taille sur le disque et de la
    /// taille logique de chaque élément (fichiers compressés ou creux, spec 042).
    pub place: u64,
    /// Ce que le vidage de la corbeille libérerait ensuite.
    pub liberable: u64,
    pub fichiers: u64,
}

/// Prépare l'aperçu d'un emplacement. Ne modifie rien sur le disque.
pub fn preparer(emplacement: &Emplacement, exclure: &[String], interdits: &Interdits) -> Result<Apercu, Refus> {
    preparer_compte(emplacement, exclure, interdits, None)
}

/// Comme [`preparer`], en ajoutant à `compteur` les fichiers mesurés au fil de l'eau
/// (progression, spec 023).
pub fn preparer_compte(
    emplacement: &Emplacement,
    exclure: &[String],
    interdits: &Interdits,
    compteur: Option<&AtomicU64>,
) -> Result<Apercu, Refus> {
    let mut elements = Vec::new();
    let mut laisses = Vec::new();
    let racine = match emplacement.methode {
        Methode::Contenu => {
            let racine = verifier_dossier(&emplacement.chemin, interdits, false)?;
            let entrees = fs::read_dir(&racine).map_err(|e| Refus::Illisible(e.to_string()))?;
            for entree in entrees {
                let Ok(entree) = entree else { continue };
                let nom = entree.file_name().to_string_lossy().into_owned();
                if exclure.iter().any(|e| e.eq_ignore_ascii_case(&nom)) {
                    continue;
                }
                let chemin = entree.path();
                match verifier_element(&chemin, &racine, Methode::Contenu, interdits, compteur) {
                    Ok(element) => elements.push(element),
                    Err(refus) => laisses.push(Laisse { chemin, raison: refus.to_string() }),
                }
            }
            racine
        }
        Methode::Fichiers => {
            // Des fichiers précis (un modèle d'Ollama) : chacun doit être dans le dossier de
            // l'emplacement, et passe les mêmes garde-fous qu'un élément de contenu.
            let racine = verifier_dossier(&emplacement.chemin, interdits, true)?;
            for chemin in &emplacement.fichiers {
                match verifier_element(chemin, &racine, Methode::Contenu, interdits, compteur) {
                    Ok(element) if !element.dossier => elements.push(element),
                    Ok(element) => laisses.push(Laisse { chemin: element.chemin, raison: "est un dossier".into() }),
                    Err(refus) => laisses.push(Laisse { chemin: chemin.clone(), raison: refus.to_string() }),
                }
            }
            racine
        }
        // Un disque virtuel se compacte : il ne part jamais à la corbeille.
        Methode::Compacter => return Err(Refus::Compacter),
        Methode::Dossier => {
            let element =
                verifier_element(&emplacement.chemin, &emplacement.chemin, Methode::Dossier, interdits, compteur)?;
            let racine = element.chemin.clone();
            elements.push(element);
            racine
        }
    };
    elements.sort_by_key(|e| std::cmp::Reverse(e.mesure.taille));
    let mut apercu = Apercu {
        emplacement: racine,
        methode: emplacement.methode,
        elements,
        laisses,
        taille: 0,
        place: 0,
        liberable: 0,
        fichiers: 0,
    };
    apercu.totaliser();
    Ok(apercu)
}

impl Apercu {
    /// Recalcule les totaux après avoir retiré des éléments (laisser de côté, spec 031).
    pub fn totaliser(&mut self) {
        self.taille = self.elements.iter().map(|e| e.mesure.taille).sum();
        self.place = self.elements.iter().map(|e| e.mesure.taille.max(e.mesure.logique)).sum();
        self.liberable = self.elements.iter().map(|e| e.mesure.liberable.unwrap_or(0)).sum();
        self.fichiers = self.elements.iter().map(|e| e.mesure.fichiers).sum();
    }
}

/// Un emplacement « contenu » : un vrai dossier (pas un lien), sur un disque fixe, qui ne
/// contient rien de protégé. Il n'est jamais déplacé lui-même.
fn verifier_dossier(chemin: &Path, interdits: &Interdits, fichiers_seuls: bool) -> Result<PathBuf, Refus> {
    if !chemin.is_absolute() {
        return Err(Refus::Relatif);
    }
    let meta = fs::symlink_metadata(chemin).map_err(|_| Refus::Absent)?;
    if meta.file_attributes() & win::ATTR_REPARSE != 0 {
        return Err(Refus::Lien);
    }
    if !meta.is_dir() {
        return Err(Refus::Illisible("n’est pas un dossier".into()));
    }
    let canonique = fs::canonicalize(chemin).map_err(|e| Refus::Illisible(e.to_string()))?;
    if fichiers_seuls {
        interdits.verifier_hors_arbres(&canonique)?;
    } else {
        interdits.verifier_emplacement(&canonique)?;
    }
    let racine = win::racine_volume(&canonique).map_err(|e| Refus::Volume(e.to_string()))?;
    win::volume_local_avec_corbeille(&racine).map_err(Refus::Volume)?;
    Ok(canonique)
}

/// Vérifie qu'un chemin peut partir pour cet emplacement et rend sa forme canonique :
/// garde-fous de [`chemins::verifier_cible`], plus l'appartenance à l'emplacement.
pub fn autoriser(chemin: &Path, emplacement: &Path, methode: Methode, interdits: &Interdits) -> Result<PathBuf, Refus> {
    let canonique = chemins::verifier_cible(chemin, interdits)?;
    let dedans = match methode {
        Methode::Contenu | Methode::Fichiers => chemins::est_strictement_dans(&canonique, emplacement),
        Methode::Dossier => chemins::est_dans(&canonique, emplacement),
        Methode::Compacter => false,
    };
    if dedans { Ok(canonique) } else { Err(Refus::HorsEmplacement) }
}

fn verifier_element(
    chemin: &Path,
    emplacement: &Path,
    methode: Methode,
    interdits: &Interdits,
    compteur: Option<&AtomicU64>,
) -> Result<Element, Refus> {
    let canonique = autoriser(chemin, emplacement, methode, interdits)?;
    let id = win::id_fichier(&canonique).map_err(|e| Refus::Illisible(e.to_string()))?;
    let dossier = fs::symlink_metadata(&canonique).map(|m| m.is_dir()).unwrap_or(false);
    let mesure = mesurer_compte(&canonique, compteur);
    Ok(Element { chemin: canonique, dossier, mesure, id })
}

/// Vrai si `texte` (chemin d'exécutable ou ligne de commande, en minuscules) désigne `chemin`
/// ou quelque chose dedans. `chemin` : en minuscules, sans préfixe `\\?\` ni barre finale.
fn designe(texte: &str, chemin: &str) -> bool {
    let obliques = chemin.replace('\\', "/");
    [chemin, obliques.as_str()].iter().any(|c| {
        texte.match_indices(c).any(|(i, _)| {
            matches!(texte[i + c.len()..].chars().next(), None | Some('\\' | '/' | '"' | '\'' | ' ' | ';'))
        })
    })
}

/// Les programmes en cours lancés depuis ce qui partirait : leur exécutable, ou un chemin de
/// leur ligne de commande (un script lancé par `node`, `python`…), est dans un élément de l'aperçu.
/// Rend chaque nom une fois, avec le nombre d'exemplaires.
pub fn programmes_dans(apercus: &[Apercu]) -> Vec<String> {
    let chemins: Vec<String> = apercus
        .iter()
        .flat_map(|a| &a.elements)
        .map(|e| {
            let texte = e.chemin.display().to_string();
            texte.strip_prefix(r"\\?\").unwrap_or(&texte).trim_end_matches('\\').to_lowercase()
        })
        .collect();
    if chemins.is_empty() {
        return Vec::new();
    }
    let mut trouves: Vec<(String, usize)> = Vec::new();
    for p in win::processus_detailles().unwrap_or_default() {
        let textes = [p.image.as_deref(), p.ligne.as_deref()].into_iter().flatten().map(str::to_lowercase);
        let concerne = textes.into_iter().any(|t| chemins.iter().any(|c| designe(&t, c)));
        if concerne {
            match trouves.iter_mut().find(|(nom, _)| nom.eq_ignore_ascii_case(&p.nom)) {
                Some((_, n)) => *n += 1,
                None => trouves.push((p.nom, 1)),
            }
        }
    }
    trouves.into_iter().map(|(nom, n)| if n > 1 { format!("{nom} ({n} fois)") } else { nom }).collect()
}

/// Un programme en cours, vu par l'aperçu.
#[derive(Debug, Clone, Default)]
pub struct EnCours {
    pub pid: u32,
    pub nom: String,
    /// Exécutable et ligne de commande, en minuscules ; absents pour un programme d'un autre
    /// utilisateur ou du système.
    pub image: Option<String>,
    pub ligne: Option<String>,
}

/// Les programmes en cours, avec ce que Windows en dit sans droits.
pub fn en_cours() -> Vec<EnCours> {
    win::processus_detailles()
        .unwrap_or_default()
        .into_iter()
        .map(|p| EnCours {
            pid: p.pid,
            nom: p.nom,
            image: p.image.map(|s| s.to_lowercase()),
            ligne: p.ligne.map(|s| s.to_lowercase()),
        })
        .collect()
}

/// Ce qui bloque un aperçu : un programme (tous ses exemplaires) et ce qu'il retient.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bloquant {
    pub nom: String,
    pub pids: Vec<u32>,
    /// Aperçus retenus en entier : le programme est l'un de ceux de leur règle.
    pub apercus: Vec<usize>,
    /// Éléments (aperçu, élément) qu'un exemplaire utilise : son exécutable ou sa ligne de
    /// commande les désigne.
    pub elements: Vec<(usize, usize)>,
}

fn chemin_compare(e: &Element) -> String {
    let texte = e.chemin.display().to_string();
    texte.strip_prefix(r"\\?\").unwrap_or(&texte).trim_end_matches('\\').to_lowercase()
}

/// Les programmes qui bloquent ces aperçus. `programmes[i]` : les programmes à fermer de la règle
/// de l'aperçu `i` (spec 002). Ne lit rien : `processus` vient de [`en_cours`].
pub fn bloquants(apercus: &[Apercu], programmes: &[Vec<String>], processus: &[EnCours]) -> Vec<Bloquant> {
    let chemins: Vec<Vec<String>> = apercus.iter().map(|a| a.elements.iter().map(chemin_compare).collect()).collect();
    let mut liste: Vec<Bloquant> = Vec::new();
    for p in processus {
        let regles: Vec<usize> = programmes
            .iter()
            .enumerate()
            .filter(|(_, noms)| noms.iter().any(|n| n.eq_ignore_ascii_case(&p.nom)))
            .map(|(i, _)| i)
            .collect();
        let textes: Vec<&str> = [p.image.as_deref(), p.ligne.as_deref()].into_iter().flatten().collect();
        let mut elements = Vec::new();
        if !textes.is_empty() {
            for (i, cs) in chemins.iter().enumerate() {
                for (j, c) in cs.iter().enumerate() {
                    if textes.iter().any(|t| designe(t, c)) {
                        elements.push((i, j));
                    }
                }
            }
        }
        if regles.is_empty() && elements.is_empty() {
            continue;
        }
        let k = match liste.iter().position(|b| b.nom.eq_ignore_ascii_case(&p.nom)) {
            Some(k) => k,
            None => {
                liste.push(Bloquant { nom: p.nom.clone(), ..Bloquant::default() });
                liste.len() - 1
            }
        };
        let b = &mut liste[k];
        if !b.pids.contains(&p.pid) {
            b.pids.push(p.pid);
        }
        for i in regles {
            if !b.apercus.contains(&i) {
                b.apercus.push(i);
            }
        }
        for e in elements {
            if !b.elements.contains(&e) {
                b.elements.push(e);
            }
        }
    }
    liste
}

/// Laisse de côté ce que retiennent les programmes (spec 023) : rend les aperçus à sauter en
/// entier (indice, programme de la règle), et fait passer chaque élément utilisé dans `laisses`,
/// avec la raison « utilisé par … ». Les totaux sont recalculés. Ne lit rien.
pub fn laisser_de_cote(apercus: &mut [Apercu], bloquants: &[Bloquant]) -> Vec<(usize, String)> {
    let mut sautes: Vec<(usize, String)> = Vec::new();
    for b in bloquants {
        for &i in &b.apercus {
            if !sautes.iter().any(|(k, _)| *k == i) {
                sautes.push((i, b.nom.clone()));
            }
        }
    }
    let mut utilises: HashMap<(usize, usize), Vec<&str>> = HashMap::new();
    for b in bloquants {
        for &(i, j) in &b.elements {
            if !sautes.iter().any(|(k, _)| *k == i) {
                let noms = utilises.entry((i, j)).or_default();
                if !noms.contains(&b.nom.as_str()) {
                    noms.push(&b.nom);
                }
            }
        }
    }
    for (i, a) in apercus.iter_mut().enumerate() {
        if !utilises.keys().any(|(k, _)| *k == i) {
            continue;
        }
        for (j, e) in std::mem::take(&mut a.elements).into_iter().enumerate() {
            match utilises.get(&(i, j)) {
                Some(noms) => {
                    a.laisses.push(Laisse { chemin: e.chemin, raison: format!("utilisé par {}", noms.join(", ")) })
                }
                None => a.elements.push(e),
            }
        }
        a.totaliser();
    }
    sautes
}

/// Les programmes de la règle qui tournent en ce moment (à fermer avant de vider).
pub fn programmes_ouverts(programmes: &[String]) -> Vec<String> {
    if programmes.is_empty() {
        return Vec::new();
    }
    let en_cours = win::processus().unwrap_or_default();
    programmes.iter().filter(|p| en_cours.iter().any(|e| e.eq_ignore_ascii_case(p))).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(chemin: &str, taille: u64, n: u8) -> Element {
        Element {
            chemin: PathBuf::from(chemin),
            dossier: true,
            mesure: Mesure { taille, fichiers: 10, liberable: Some(taille), ..Mesure::default() },
            id: win::IdFichier::essai(n),
        }
    }

    fn apercu(racine: &str, elements: Vec<Element>) -> Apercu {
        let mut a = Apercu {
            emplacement: PathBuf::from(racine),
            methode: Methode::Contenu,
            elements,
            laisses: Vec::new(),
            taille: 0,
            place: 0,
            liberable: 0,
            fichiers: 0,
        };
        a.totaliser();
        a
    }

    fn processus(pid: u32, nom: &str, ligne: &str) -> EnCours {
        EnCours { pid, nom: nom.into(), image: None, ligne: Some(ligne.to_lowercase()) }
    }

    fn exemple() -> Vec<Apercu> {
        vec![
            apercu(
                r"\\?\C:\U\npm-cache",
                vec![element(r"\\?\C:\U\npm-cache\_npx", 500, 1), element(r"\\?\C:\U\npm-cache\_cacache", 300, 2)],
            ),
            apercu(r"\\?\C:\U\Navigateur\Cache", vec![element(r"\\?\C:\U\Navigateur\Cache\Data", 200, 3)]),
        ]
    }

    #[test]
    fn bloquants_par_regle_et_par_element() {
        let apercus = exemple();
        let programmes = vec![Vec::new(), vec!["navigateur.exe".to_string()]];
        let en_cours = vec![
            processus(10, "node.exe", r#"node "C:\U\npm-cache\_npx\abc\x.js""#),
            processus(11, "node.exe", r"node C:\U\npm-cache\_npx\def\y.js"),
            processus(12, "Navigateur.exe", r"C:\Program Files\Navigateur\navigateur.exe"),
            processus(13, "autre.exe", r"C:\ailleurs\autre.exe"),
        ];
        let b = bloquants(&apercus, &programmes, &en_cours);
        assert_eq!(b.len(), 2);
        assert_eq!(
            (b[0].nom.as_str(), b[0].pids.clone(), b[0].elements.clone()),
            ("node.exe", vec![10, 11], vec![(0, 0)])
        );
        assert!(b[0].apercus.is_empty());
        assert_eq!((b[1].nom.as_str(), b[1].apercus.clone()), ("Navigateur.exe", vec![1]));
        assert!(bloquants(&apercus, &programmes, &[processus(13, "autre.exe", "autre")]).is_empty());
    }

    #[test]
    fn laisser_de_cote_saute_les_regles_et_garde_les_elements_utilises() {
        let mut apercus = exemple();
        let programmes = vec![Vec::new(), vec!["navigateur.exe".to_string()]];
        let en_cours = vec![
            processus(10, "node.exe", r"node C:\U\npm-cache\_npx\abc\x.js"),
            processus(12, "navigateur.exe", "navigateur"),
        ];
        let b = bloquants(&apercus, &programmes, &en_cours);
        let sautes = laisser_de_cote(&mut apercus, &b);
        assert_eq!(sautes, vec![(1, "navigateur.exe".to_string())]);
        assert_eq!(apercus[0].elements.len(), 1, "_cacache reste proposé");
        assert_eq!(apercus[0].taille, 300);
        assert_eq!(apercus[0].fichiers, 10);
        assert_eq!(apercus[0].laisses.len(), 1);
        assert_eq!(apercus[0].laisses[0].raison, "utilisé par node.exe");
        assert!(apercus[0].laisses[0].chemin.ends_with("_npx"));
        // Après coup, plus rien ne bloque ce qui reste proposé (hors aperçu sauté).
        let restants = bloquants(&apercus[..1], &programmes[..1], &en_cours);
        assert!(restants.is_empty(), "{restants:?}");
    }

    #[test]
    fn designe_un_chemin_et_ce_qu_il_contient_seulement() {
        let c = r"c:\u\npm-cache\_npx";
        assert!(designe(r"c:\u\npm-cache\_npx\abc\node_modules\x\index.js", c));
        assert!(designe(r#"node "c:\u\npm-cache\_npx\abc\x.js" --stdio"#, c));
        assert!(designe("node c:/u/npm-cache/_npx/abc/x.js", c));
        assert!(designe(r"cd c:\u\npm-cache\_npx", c));
        assert!(!designe(r"c:\u\npm-cache\_npx-autre\x.js", c), "un voisin au nom qui commence pareil");
        assert!(!designe(r"c:\u\npm-cache\_cacache\x", c));
    }
}
