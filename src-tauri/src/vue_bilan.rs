//! Écran « Bilan » (spec 014) côté service : rien que des mesures déjà faites ou ce que Windows
//! rapporte. Ni note, ni pourcentage de « santé », et **aucune recherche réseau**.

use std::sync::atomic::AtomicBool;

use serde::Serialize;

use clean_core::corbeille;
use clean_core::sante::Etat;

use crate::service::Service;

#[derive(Debug, Clone, Serialize)]
pub struct VolumeBilan {
    /// « C: ».
    pub volume: String,
    pub libre: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BilanVue {
    pub volumes: Vec<VolumeBilan>,
    /// Ce que la dernière mesure du catalogue propose de vider, et son heure.
    pub recuperable: Option<u64>,
    /// La part de `recuperable` qui se recrée seule (le chiffre de la barre latérale).
    pub se_recree: Option<u64>,
    pub mesure_le: Option<u64>,
    /// Contenu de la corbeille du volume du catalogue.
    pub corbeille: Option<u64>,
    /// Ce que Clean a retiré depuis le début (journal).
    pub total_retire: u64,
    /// Heure de la dernière recherche de mises à jour faite dans cette session.
    pub logiciels_cherches_le: Option<u64>,
    /// Copies de travail git fusionnées, rien en cours (spec 033) : place, nombre et heure de la
    /// dernière lecture de la session.
    pub depots: Option<DepotsBilan>,
    /// Les comptes de l'écran Sécurité (spec 034), d'après les lectures de la session.
    pub securite: Option<crate::vue_securite::SecuriteBilan>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct DepotsBilan {
    pub place: u64,
    pub copies: usize,
    pub lu_le: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SanteVue {
    pub volume: String,
    pub support: Option<String>,
    pub etat: Etat,
    pub phrase: String,
    pub alerte: bool,
}

impl Service {
    /// La partie rapide du bilan : espace des volumes fixes, dernière mesure, corbeille, journal.
    pub fn bilan(&self) -> BilanVue {
        let volumes = clean_core::disque::volumes()
            .into_iter()
            .filter_map(|racine| {
                let (libre, total) = corbeille::espace_volume(&racine).ok()?;
                Some(VolumeBilan { volume: racine.trim_end_matches('\\').to_string(), libre, total })
            })
            .collect();
        let mesure = self.derniere_mesure();
        BilanVue {
            volumes,
            recuperable: mesure.as_ref().map(|m| crate::vue_rappel::recuperable(m, &self.catalogue)),
            se_recree: mesure.as_ref().map(|m| crate::vue_rappel::se_recree(m, &self.catalogue)),
            mesure_le: mesure.map(|m| m.horodatage),
            corbeille: self.corbeille.etat(&self.volume).ok().map(|e| e.occupee),
            total_retire: self.journal.total_retire(),
            logiciels_cherches_le: self.entretien.logiciels.lock().ok().and_then(|g| g.as_ref().map(|(_, d)| *d)),
            depots: self.resume_depots().map(|(place, copies, lu_le)| DepotsBilan { place, copies, lu_le }),
            securite: self.resume_securite(),
        }
    }

    /// L'état des disques rapporté par Windows (quelques secondes, lecture seule).
    pub fn sante_disques(&self) -> Result<Vec<SanteVue>, String> {
        let etats = self.systeme.sante(&AtomicBool::new(false))?;
        Ok(etats
            .into_iter()
            .map(|e| SanteVue {
                alerte: e.etat.alerte(),
                volume: e.volume,
                support: e.support,
                etat: e.etat,
                phrase: e.phrase,
            })
            .collect())
    }
}
