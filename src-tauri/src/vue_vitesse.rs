//! Écran « Vitesse » (specs 015 et 020) côté service : la mesure, en lecture seule ; la durée des
//! démarrages, lue par une aide élevée qui ne fait que lire (ADR 0009) ; et trois gestes, au clic,
//! seulement quand la dernière mesure les propose (ADR 0010). Les autres boutons ouvrent un outil
//! de Windows (`ouvrir_outil`, liste fermée) ou un autre écran de Clean.

use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use clean_core::diagnostic::DureeDemarrage;
use clean_core::vitesse::{self, Constat, Externes, Geste, Verdict};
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
        if let Ok(mut gestes) = self.entretien.gestes.lock() {
            *gestes = constats.iter().filter_map(|c| c.geste.as_ref().map(|g| g.id)).collect();
        }
        Ok(VitesseVue { constats, a_regler, processus, date })
    }

    /// Fait un geste proposé par la dernière mesure (spec 020, lot E), puis le note au journal. Fait,
    /// il n'est plus proposé : la mesure suivante dira si le point est réglé.
    pub fn faire_geste(&self, g: Geste) -> Result<String, String> {
        let _occupe = EtatEntretien::occuper(&self.entretien.geste_en_cours, "Un geste est déjà en cours.")?;
        let propose = self.entretien.gestes.lock().map(|l| l.contains(&g)).unwrap_or(false);
        if !propose {
            return Err("La dernière mesure ne propose pas ce geste\u{a0}: mesurez de nouveau.".into());
        }
        let issue = self.systeme.geste(g);
        let (fait, message) = match &issue {
            Ok(m) => (true, m.as_str()),
            Err(m) => (false, m.as_str()),
        };
        let _ = self.journal.ecrire_geste(g.id(), g.nom(), fait, message);
        if fait && let Ok(mut gestes) = self.entretien.gestes.lock() {
            gestes.retain(|x| *x != g);
        }
        issue
    }

    /// La durée des derniers démarrages (spec 020, lot D) ; `None` si l'invite UAC est refusée.
    pub fn duree_demarrage(&self) -> Result<Option<DureeDemarrage>, String> {
        let _occupe = EtatEntretien::occuper(&self.entretien.lecture_duree, "Une lecture est déjà en cours.")?;
        self.systeme.duree_demarrage()
    }

    pub fn annuler_vitesse(&self) {
        self.entretien.annule_vitesse.store(true, Ordering::SeqCst);
    }
}
