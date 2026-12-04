//! Icônes des programmes pour la fenêtre (spec 018, ADR 0008).
//!
//! La fenêtre n'envoie que des clés opaques (`programme:<id>`, `logiciel:<id>`,
//! `demarrage:<id>`) ; le service retrouve la source dans sa dernière liste, jamais un chemin
//! donné par la fenêtre.

use std::path::Path;

use clean_core::icones::{self, Source};
use clean_core::{demarrage, logiciels};

use crate::service::Service;

/// La date de modification d'un fichier d'icône, pour qu'une mise à jour du programme change
/// son icône dans le cache. Seulement après le filtre des chemins : jamais un accès au réseau.
fn marque(source: &Source) -> Option<u64> {
    match source {
        Source::Fichier { chemin, .. } if icones::chemin_permis(chemin, &icones::disque_fixe, &icones::est_lien) => {
            std::fs::metadata(chemin)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
        }
        _ => None,
    }
}

/// L'icône d'une entrée de démarrage : le fichier vraiment lancé ; rien pour un hôte de Windows
/// dont on ne sait pas ce qu'il lance (sa propre icône serait trompeuse).
fn source_demarrage(e: &demarrage::Entree) -> Option<Source> {
    match demarrage::cible_reelle(e.cible.clone(), &e.commande) {
        (Some(fichier), false) => icones::depuis_executable(Path::new(&fichier)),
        _ => None,
    }
}

impl Service {
    fn source_icone(&self, cle: &str) -> Option<Source> {
        let (genre, id) = cle.split_once(':')?;
        match genre {
            "programme" => self.entretien.programmes.lock().ok()?.iter().find(|p| p.id == id)?.source_icone(),
            "demarrage" => source_demarrage(self.entretien.demarrage.lock().ok()?.iter().find(|e| e.id == id)?),
            "logiciel" => {
                let m = {
                    let garde = self.entretien.logiciels.lock().ok()?;
                    garde.as_ref()?.0.mises_a_jour.iter().find(|m| m.id == id)?.clone()
                };
                // La liste des programmes n'est peut-être pas encore lue (écran pas ouvert).
                let mut liste = self.entretien.programmes.lock().ok()?;
                if liste.is_empty() {
                    *liste = self.systeme.programmes().0;
                }
                logiciels::programme_installe(&liste, &m)?.source_icone()
            }
            _ => None,
        }
    }

    /// Les icônes demandées, dans l'ordre des clés, en `data:` URL ; `None` pour une clé
    /// inconnue, une icône absente ou au-delà des `icones::LOT` premières clés.
    pub fn icones(&self, cles: &[String]) -> Vec<Option<String>> {
        cles.iter()
            .enumerate()
            .map(|(i, cle)| {
                if i >= icones::LOT {
                    return None;
                }
                let source = self.source_icone(cle)?;
                let index = (source.clone(), marque(&source));
                if let Some(connue) = self.entretien.icones.lock().ok()?.get(&index) {
                    return connue.clone();
                }
                let lue = self.systeme.icone(&source).map(|png| icones::data_url(&png));
                if let Ok(mut cache) = self.entretien.icones.lock() {
                    cache.insert(index, lue.clone());
                }
                lue
            })
            .collect()
    }
}
