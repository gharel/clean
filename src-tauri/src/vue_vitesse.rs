//! Écran « Vitesse » (spec 015) côté service : la mesure, en lecture seule, et rien d'autre.
//! Aucune commande de cet écran ne change un réglage de Windows : les boutons ouvrent un outil de
//! Windows (`ouvrir_outil`, liste fermée) ou un autre écran de Clean.

use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use clean_core::vitesse::{self, Constat, Externes, Verdict};
use clean_core::{corbeille, rappel};

use crate::service::Service;
use crate::systeme::EtatEntretien;

#[derive(Debug, Clone, Serialize)]
pub struct VitesseVue {
    pub constats: Vec<Constat>,
    /// Le nombre de points « À régler » : jamais une note.
    pub a_regler: usize,
    /// Avec la mesure du processeur (l'écran) ou sans (le bilan).
    pub processus: bool,
    /// Secondes depuis 1970.
    pub date: u64,
}

fn maintenant() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Service {
    /// Mesure la vitesse du PC : le script de lecture et la liste du démarrage en parallèle.
    /// `processus` : avec la mesure de 3 s du processeur et de la mémoire de chaque programme
    /// (pas pour le bilan, que le lancement de Clean fausserait).
    pub fn vitesse(&self, processus: bool) -> Result<VitesseVue, String> {
        let _occupe = EtatEntretien::occuper(&self.entretien.mesure_vitesse, "Une mesure est déjà en cours.")?;
        EtatEntretien::remettre(&self.entretien.annule_vitesse);
        let (releve, demarrage) = std::thread::scope(|s| {
            let demarrage = s.spawn(|| self.demarrage().ok().map(|d| d.desactivables));
            let releve = self.systeme.vitesse(processus, &self.entretien.annule_vitesse);
            (releve, demarrage.join().ok().flatten())
        });
        if self.entretien.annule_vitesse.load(Ordering::SeqCst) {
            return Err("Mesure annulée.".into());
        }
        let releve = releve?;
        let place = corbeille::espace_volume(&self.volume)
            .ok()
            .map(|(libre, total)| (self.volume.trim_end_matches('\\').to_string(), libre, total));
        let date = maintenant();
        let externes =
            Externes { place, desactivables: demarrage, maintenant: date, decalage: rappel::decalage_local() };
        let constats = vitesse::constats(&releve, &externes);
        let a_regler = constats.iter().filter(|c| c.verdict == Verdict::ARegler).count();
        Ok(VitesseVue { constats, a_regler, processus, date })
    }

    pub fn annuler_vitesse(&self) {
        self.entretien.annule_vitesse.store(true, Ordering::SeqCst);
    }
}
