//! Écran « Démarrage » (spec 011) côté service : la liste avec un conseil, et le réglage des
//! entrées de l'utilisateur seulement (HKCU). Les entrées de la machine et les tâches se règlent
//! dans le Gestionnaire des tâches ou le Planificateur.

use std::sync::atomic::AtomicBool;

use serde::Serialize;

use clean_core::categories::{self, Categorie};
use clean_core::demarrage::{Entree, Etat, Niveau, Source};

use crate::service::Service;

#[derive(Debug, Clone, Serialize)]
pub struct EntreeVue {
    #[serde(flatten)]
    pub entree: Entree,
    pub reglable: bool,
    /// Clean l'avait désactivée et elle est de nouveau active : le programme s'est réactivé seul.
    pub reactive_seul: bool,
    /// Où la régler quand Clean ne le fait pas : « gestionnaire », « planificateur »…
    pub ailleurs: Option<&'static str>,
    /// Sa catégorie (spec 019), pour l'icône de sa vignette.
    pub categorie: Categorie,
}

#[derive(Debug, Clone, Serialize)]
pub struct DemarrageVue {
    pub entrees: Vec<EntreeVue>,
    pub erreur_taches: Option<String>,
    pub actives: usize,
    pub desactivables: usize,
}

impl Service {
    /// Ce que Clean a désactivé et qui est de nouveau actif, d'après le journal.
    fn desactivees_par_clean(&self) -> Vec<String> {
        let mut dernier: Vec<(String, bool)> = Vec::new();
        for l in self.journal.lire().unwrap_or_default() {
            let desactive = match l["action"].as_str() {
                Some("demarrage-desactive") => true,
                Some("demarrage-reactive") => false,
                _ => continue,
            };
            let Some(id) = l["entree"].as_str() else { continue };
            dernier.retain(|(i, _)| i != id);
            dernier.push((id.to_string(), desactive));
        }
        dernier.into_iter().filter(|(_, d)| *d).map(|(i, _)| i).collect()
    }

    /// Ce qui se lance à l'ouverture de session (lecture seule).
    pub fn demarrage(&self) -> Result<DemarrageVue, String> {
        let (entrees, erreur_taches) = self.systeme.demarrage(&AtomicBool::new(false))?;
        if let Ok(mut garde) = self.entretien.demarrage.lock() {
            garde.clone_from(&entrees);
        }
        let desactivees = self.desactivees_par_clean();
        let actives = entrees.iter().filter(|e| e.etat == Etat::Activee).count();
        let desactivables =
            entrees.iter().filter(|e| e.etat == Etat::Activee && e.niveau == Niveau::Desactivable).count();
        let entrees = entrees
            .into_iter()
            .map(|e| EntreeVue {
                reglable: e.reglable(),
                reactive_seul: e.etat == Etat::Activee && desactivees.contains(&e.id),
                ailleurs: if e.reglable() { None } else { e.source.ailleurs() },
                categorie: categories::de_l_entree(&e),
                entree: e,
            })
            .collect();
        Ok(DemarrageVue { entrees, erreur_taches, actives, desactivables })
    }

    /// Désactive ou réactive une entrée **de l'utilisateur**, d'après son identifiant
    /// (`<source>:<nom>`), revérifié dans une lecture fraîche. Noté au journal avec la valeur
    /// d'avant.
    pub fn regler_demarrage(&self, id: &str, activer: bool) -> Result<Etat, String> {
        let (source, nom) = id.split_once(':').ok_or("Entrée inconnue.")?;
        let source = Source::depuis_nom(source).ok_or("Entrée inconnue.")?;
        if !source.reglable_par_clean() {
            return Err("Cette entrée vaut pour tous les comptes : réglez-la dans le Gestionnaire des tâches.".into());
        }
        let (entrees, _) = self.systeme.demarrage(&AtomicBool::new(false))?;
        let entree = entrees.iter().find(|e| e.id == id).ok_or("Entrée introuvable : relisez la liste.")?;
        if !entree.reglable() {
            return Err("Clean ne règle pas cette entrée.".into());
        }
        let avant = self
            .systeme
            .regler_demarrage(source, nom, activer)
            .map_err(|e| format!("Le réglage n’a pas pu être écrit : {e}."))?;
        let _ = self.journal.ecrire_demarrage(id, &entree.nom_affiche, activer, avant.as_deref());
        Ok(if activer { Etat::Activee } else { Etat::Desactivee })
    }
}
