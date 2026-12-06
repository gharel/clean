//! Doublons et plus gros fichiers (spec 009) côté application. La recherche part de l'arbre de
//! « Espace disque » ; la fenêtre ne reçoit que des clés opaques, et ne peut faire retirer que des
//! copies d'un groupe trouvé par la dernière recherche, jamais toutes, jamais une copie protégée.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use clean_core::catalogue::{Emplacement, Famille, Methode, Niveau};
use clean_core::chemins;
use clean_core::disque::{Avancee, Genre, Progression};
use clean_core::doublons::{self, Copie, Empreintes, Groupe};

use crate::service::{ApercuVue, Choix, Service};
use crate::vue_disque::sans_prefixe;

/// Identifiant des retraits de doublons dans le journal.
pub const REGLE: &str = "doublons";
pub const NOM: &str = "Doublons";
/// Au plus tant de fichiers dans la liste des plus gros.
pub const GROS_MAX: u32 = 1000;

#[derive(Default)]
pub struct EtatDoublons {
    derniere: Mutex<Option<Recherche>>,
    en_cours: Mutex<Option<Arc<Progression>>>,
}

struct Recherche {
    id: u64,
    groupes: Vec<(Groupe, Vec<Option<String>>)>,
}

/// Une copie telle que la fenêtre la montre.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CopieVue {
    /// Clé opaque, valable pour cette recherche seulement.
    pub cle: String,
    pub nom: String,
    pub dossier: String,
    pub taille: u64,
    /// Nœud de l'arbre, pour « Ouvrir dans l'Explorateur ».
    pub noeud: Option<u32>,
    pub regle: Option<String>,
    pub famille: Option<Famille>,
    /// La copie d'un cache du catalogue : elle se retélécharge seule si on en a besoin.
    pub se_retelecharge: bool,
    /// Pourquoi cette copie n'est jamais proposée (synchronisation, jeu, dossier protégé).
    pub protegee: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GroupeVue {
    /// Longueur d'une copie.
    pub longueur: u64,
    pub recuperable: u64,
    pub copies: Vec<CopieVue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DoublonsVue {
    pub generation: u32,
    pub groupes: Vec<GroupeVue>,
    pub recuperable: u64,
    pub candidats: u64,
    pub lus: u64,
    pub ignores: u64,
    pub duree_ms: u64,
    pub complet: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GrosFichier {
    pub noeud: u32,
    pub nom: String,
    pub dossier: String,
    pub taille: u64,
    pub modifie: u32,
    pub regle: Option<String>,
    pub famille: Option<Famille>,
}

/// Ce qui est revérifié juste avant de déplacer : les copies qui partent n'ont pas changé, et au
/// moins une copie qui reste est toujours là, inchangée.
#[derive(Debug, Clone)]
pub struct Controle {
    nom: String,
    longueur: u64,
    partent: Vec<Copie>,
    restent: Vec<Copie>,
}

impl Controle {
    /// Le nom du fichier en double, pour dire quel groupe est écarté (spec 031).
    pub fn nom(&self) -> &str {
        &self.nom
    }

    /// Les copies qui partent : seules elles sont écartées si le groupe a changé (spec 031).
    pub fn chemins_partants(&self) -> Vec<&Path> {
        self.partent.iter().map(|c| c.chemin.as_path()).collect()
    }

    pub fn verifier(&self) -> Result<(), String> {
        if let Some(c) = self.partent.iter().find(|c| !doublons::inchangee(c, self.longueur)) {
            return Err(format!(
                "{} a changé depuis la recherche. Relancez-la.",
                c.chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            ));
        }
        if !self.restent.iter().any(|c| doublons::inchangee(c, self.longueur)) {
            return Err(format!(
                "La copie gardée de {} a changé ou disparu. Relancez la recherche : la dernière copie ne part jamais.",
                self.nom
            ));
        }
        Ok(())
    }
}

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn nom_de(chemin: &Path) -> String {
    chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn dossier_de(chemin: &Path) -> String {
    chemin.parent().map(sans_prefixe).unwrap_or_default()
}

impl Service {
    fn fichier_empreintes(&self) -> std::path::PathBuf {
        self.fichier_mesure.with_file_name("empreintes.json")
    }

    /// Pourquoi une copie n'est jamais proposée au retrait, s'il y a une raison.
    fn protection(&self, chemin: &Path, regle: Option<&(String, Famille)>) -> Option<String> {
        if let Some(raison) = doublons::protection_par_chemin(chemin) {
            return Some(raison.into());
        }
        if let Some((id, famille)) = regle {
            match famille {
                Famille::Sync => return Some(doublons::RAISON_SYNC.into()),
                Famille::Jeux => return Some(doublons::RAISON_JEU.into()),
                _ => {}
            }
            if self.catalogue.regle(id).is_some_and(|r| r.niveau == Niveau::Information) {
                return Some("Montré seulement : Clean n’y touche pas.".into());
            }
        }
        chemins::verifier_cible(chemin, &self.interdits).err().map(|refus| format!("Protégé : {refus}."))
    }

    /// Cherche les doublons de plus de 100 Mo dans l'arbre `generation` ; `rappel` reçoit
    /// l'avancement (octets lus sur octets à lire). Une recherche à la fois, annulable.
    pub fn chercher_doublons(
        &self,
        generation: u32,
        seuil: u64,
        rappel: &(dyn Fn(&Avancee) + Sync),
    ) -> Result<DoublonsVue, String> {
        let arbre = self.arbre(generation)?;
        let progression = Arc::new(Progression::default());
        {
            let mut en_cours = verrou(&self.doublons.en_cours);
            if en_cours.is_some() {
                return Err("Une recherche de doublons est déjà en cours.".into());
            }
            *en_cours = Some(Arc::clone(&progression));
        }
        let candidats = doublons::candidats(&arbre, seuil);
        let fichier = self.fichier_empreintes();
        let resultat = std::thread::scope(|s| {
            let fil = s.spawn(|| {
                let mut cache = Empreintes::lire(&fichier);
                let r = doublons::chercher(&arbre.racine, candidats, &mut cache, &progression);
                // Le cache sert à la recherche suivante ; s'il ne s'écrit pas, elle relira.
                let _ = cache.ecrire();
                r
            });
            while !fil.is_finished() {
                std::thread::sleep(Duration::from_millis(200));
                rappel(&progression.instantane());
            }
            fil.join()
        });
        *verrou(&self.doublons.en_cours) = None;
        let resultat = resultat.map_err(|_| "La recherche de doublons s’est arrêtée sur une erreur.".to_string())?;
        rappel(&progression.instantane());

        let couverture = self.couverture(&arbre);
        let id = self.prochain_id();
        let mut groupes = Vec::new();
        let mut vues = Vec::new();
        for (g, groupe) in resultat.groupes.into_iter().enumerate() {
            let protections: Vec<Option<String>> = groupe
                .copies
                .iter()
                .map(|copie| self.protection(&copie.chemin, couverture.regle(&copie.chemin).as_ref()))
                .collect();
            let mut copies: Vec<CopieVue> = groupe
                .copies
                .iter()
                .enumerate()
                .map(|(c, copie)| {
                    let regle = couverture.regle(&copie.chemin);
                    let se_retelecharge = protections[c].is_none()
                        && regle.as_ref().is_some_and(|(id, _)| {
                            self.catalogue.regle(id).is_some_and(|r| r.niveau != Niveau::Information)
                        });
                    CopieVue {
                        cle: format!("{id}:{g}:{c}"),
                        nom: nom_de(&copie.chemin),
                        dossier: dossier_de(&copie.chemin),
                        taille: copie.taille,
                        noeud: copie.noeud,
                        famille: regle.as_ref().map(|r| r.1),
                        regle: regle.map(|r| r.0),
                        se_retelecharge,
                        protegee: protections[c].clone(),
                    }
                })
                .collect();
            // Ce qui se retélécharge d'abord, puis le reste ; les copies protégées à la fin.
            copies.sort_by_key(|v| (v.protegee.is_some(), !v.se_retelecharge));
            // Ce qu'on peut vraiment rendre : les copies protégées restent ; sans elles, il faut en garder une.
            let libres: Vec<u64> = copies.iter().filter(|c| c.protegee.is_none()).map(|c| c.taille).collect();
            let recuperable = if libres.len() == copies.len() { groupe.recuperable() } else { libres.iter().sum() };
            vues.push(GroupeVue { longueur: groupe.longueur, recuperable, copies });
            groupes.push((groupe, protections));
        }
        // Les groupes qui rendent le plus d'abord (l'ordre interne des clés ne change pas).
        vues.sort_by_key(|v| std::cmp::Reverse(v.recuperable));
        *verrou(&self.doublons.derniere) = Some(Recherche { id, groupes });
        Ok(DoublonsVue {
            generation,
            recuperable: vues.iter().map(|g| g.recuperable).sum(),
            groupes: vues,
            candidats: resultat.candidats,
            lus: resultat.lus,
            ignores: resultat.ignores,
            duree_ms: resultat.duree_ms,
            complet: resultat.complet,
        })
    }

    pub fn annuler_doublons(&self) {
        if let Some(p) = verrou(&self.doublons.en_cours).as_ref() {
            p.annuler();
        }
    }

    /// L'aperçu de la mise à la corbeille des copies cochées. Refusé si une copie est protégée, si
    /// toutes les copies d'un groupe sont cochées, ou si un fichier a changé depuis la recherche.
    pub fn preparer_doublons(&self, cles: &[String]) -> Result<ApercuVue, String> {
        if cles.is_empty() {
            return Err("Aucune copie cochée.".into());
        }
        let derniere = verrou(&self.doublons.derniere);
        let recherche = derniere.as_ref().ok_or("Aucune recherche de doublons pour l’instant.")?;
        let mut cochees: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for cle in cles {
            let mut morceaux = cle.split(':');
            let (Some(id), Some(g), Some(c), None) =
                (morceaux.next(), morceaux.next(), morceaux.next(), morceaux.next())
            else {
                return Err("Copie inconnue : relancez la recherche.".into());
            };
            if id.parse::<u64>().ok() != Some(recherche.id) {
                return Err("Cette recherche a été remplacée par une plus récente. Revoyez les doublons.".into());
            }
            let (Ok(g), Ok(c)) = (g.parse::<usize>(), c.parse::<usize>()) else {
                return Err("Copie inconnue : relancez la recherche.".into());
            };
            let Some((groupe, _)) = recherche.groupes.get(g) else {
                return Err("Copie inconnue : relancez la recherche.".into());
            };
            if c >= groupe.copies.len() {
                return Err("Copie inconnue : relancez la recherche.".into());
            }
            let liste = cochees.entry(g).or_default();
            if !liste.contains(&c) {
                liste.push(c);
            }
        }

        let mut choix = Vec::new();
        let mut controles = Vec::new();
        for (g, liste) in cochees {
            let (groupe, protections) = &recherche.groupes[g];
            let nom = nom_de(&groupe.copies[liste[0]].chemin);
            if liste.len() >= groupe.copies.len() {
                return Err(format!("Gardez au moins une copie de {nom} : la dernière copie ne part jamais."));
            }
            for &c in &liste {
                if let Some(raison) = &protections[c] {
                    return Err(format!("{} : {raison}", nom_de(&groupe.copies[c].chemin)));
                }
            }
            let controle = Controle {
                nom: nom.clone(),
                longueur: groupe.longueur,
                partent: liste.iter().map(|&c| groupe.copies[c].clone()).collect(),
                restent: (0..groupe.copies.len())
                    .filter(|c| !liste.contains(c))
                    .map(|c| groupe.copies[c].clone())
                    .collect(),
            };
            controle.verifier()?;
            for copie in &controle.partent {
                let Some(dossier) = copie.chemin.parent() else { continue };
                choix.push(Choix {
                    regle: REGLE.into(),
                    nom: NOM.into(),
                    exclure: Vec::new(),
                    programmes: Vec::new(),
                    emplacements: vec![Emplacement {
                        fichiers: vec![copie.chemin.clone()],
                        libelle: Some(nom_de(&copie.chemin)),
                        ..Emplacement::simple(dossier.to_path_buf(), Methode::Fichiers)
                    }],
                });
            }
            controles.push(controle);
        }
        drop(derniere);
        self.preparer_choix(choix, controles, Vec::new(), false, &|_| {})
    }

    /// Les plus gros fichiers de l'arbre `generation`, avec la règle du catalogue de chacun.
    pub fn gros_fichiers(&self, generation: u32, nombre: u32) -> Result<Vec<GrosFichier>, String> {
        let arbre = self.arbre(generation)?;
        let couverture = self.couverture(&arbre);
        Ok(doublons::plus_gros(&arbre, nombre.clamp(1, GROS_MAX) as usize)
            .into_iter()
            .filter_map(|i| {
                let n = arbre.noeud(i)?;
                if n.genre != Genre::Fichier {
                    return None;
                }
                let chemin = arbre.chemin(i);
                let regle = couverture.regle(&chemin);
                Some(GrosFichier {
                    noeud: i,
                    nom: arbre.nom(i),
                    dossier: dossier_de(&chemin),
                    taille: n.taille,
                    modifie: n.modifie,
                    famille: regle.as_ref().map(|r| r.1),
                    regle: regle.map(|r| r.0),
                })
            })
            .collect())
    }
}
