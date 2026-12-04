//! Rappel quand le disque dépasse 90 % (spec 009) côté application : le réglage (qui crée ou
//! retire la tâche planifiée) et la vérification `clean-app.exe --verifier [--seuil N]`.

use std::path::Path;
use std::time::Duration;

use clean_core::catalogue::{Catalogue, Methode, Niveau};
use clean_core::chemins::Interdits;
use clean_core::corbeille;
use clean_core::rappel;

use crate::service::{MesureSauvee, Service, dossier_donnees};

/// La tâche planifiée du rappel ; un faux dans les tests (jamais de vraie tâche hors de
/// l'intégration continue).
pub trait Planificateur: Send + Sync {
    fn creer(&self, exe: &Path) -> std::io::Result<()>;
    fn supprimer(&self) -> std::io::Result<()>;
}

pub struct PlanificateurWindows;

impl Planificateur for PlanificateurWindows {
    fn creer(&self, exe: &Path) -> std::io::Result<()> {
        rappel::creer(exe)
    }
    fn supprimer(&self) -> std::io::Result<()> {
        rappel::supprimer()
    }
}

/// Ce qui peut se vider d'après une mesure enregistrée : les emplacements proposés des règles qui
/// passent par la corbeille (ni information, ni disque virtuel).
pub fn recuperable(mesure: &MesureSauvee, catalogue: &Catalogue) -> u64 {
    somme(mesure, catalogue, |n| n != Niveau::Information)
}

/// La part de [`recuperable`] qui se recrée seule (niveau « se recrée ») : le chiffre de la barre
/// latérale, pour que le bilan et « Nettoyage » se recoupent.
pub fn se_recree(mesure: &MesureSauvee, catalogue: &Catalogue) -> u64 {
    somme(mesure, catalogue, |n| n == Niveau::SeRecree)
}

fn somme(mesure: &MesureSauvee, catalogue: &Catalogue, garder: impl Fn(Niveau) -> bool) -> u64 {
    mesure
        .lignes
        .iter()
        .filter(|l| catalogue.regle(&l.id).is_some_and(|r| garder(r.niveau) && r.methode != Methode::Compacter))
        .flat_map(|l| l.emplacements.iter())
        .filter(|e| !e.information && e.virtuel.is_none())
        .map(|e| e.taille)
        .sum()
}

impl Service {
    /// Active ou désactive le rappel : la tâche planifiée est créée ou retirée d'abord ; le réglage
    /// n'est enregistré que si cela a réussi.
    pub fn regler_rappel(&self, actif: bool) -> Result<(), String> {
        if actif {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            self.planificateur.creer(&exe).map_err(|e| format!("Le rappel n’a pas pu être programmé : {e}."))?;
        } else {
            self.planificateur.supprimer().map_err(|e| format!("Le rappel n’a pas pu être retiré : {e}."))?;
        }
        self.changer_reglages(|r| {
            r.rappel = actif;
            Ok(())
        })
    }
}

/// `clean-app.exe --verifier [--seuil N]` : rien sous le seuil (90 % par défaut) ; au-delà, une
/// notification qui ouvre Clean au clic. Rend le code de sortie, puis le processus s'arrête.
pub fn verifier(arguments: &[String]) -> i32 {
    let args: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let seuil = match args.as_slice() {
        [rappel::ARG_VERIFIER] => rappel::SEUIL_PAR_DEFAUT,
        [rappel::ARG_VERIFIER, "--seuil", n] => match n.parse::<u32>() {
            Ok(n) if (1..=100).contains(&n) => n,
            _ => return 1,
        },
        _ => return 1,
    };
    let volume = format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()));
    let Ok((libre, total)) = corbeille::espace_volume(&volume) else { return 2 };
    let pourcentage = rappel::occupation(libre, total);
    if pourcentage < seuil {
        return 0;
    }
    let mesure = dossier_donnees()
        .ok()
        .and_then(|d| std::fs::read(d.join("derniere-mesure.json")).ok())
        .and_then(|o| serde_json::from_slice::<MesureSauvee>(&o).ok())
        .and_then(|m| {
            let catalogue = Catalogue::integre(&Interdits::du_systeme()).ok()?;
            Some((recuperable(&m, &catalogue), m.horodatage))
        });
    let texte = rappel::message(&volume, pourcentage, mesure, rappel::decalage_local());
    if rappel::notifier("Disque presque plein", &texte, Duration::from_secs(25))
        && let Ok(exe) = std::env::current_exe()
    {
        let _ = std::process::Command::new(exe).spawn();
    }
    0
}
