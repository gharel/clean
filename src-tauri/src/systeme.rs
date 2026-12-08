//! Ce que l'entretien du PC demande à Windows (specs 010 à 014). Un faux le remplace dans les
//! tests : `cargo test` ne désinstalle, ne règle, ne cherche et ne met à jour jamais rien pour de
//! vrai.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use clean_core::{
    defender, demarrage, diagnostic, eleve, gestes, icones, logiciels, pilotes, ports, programmes, reglage_demarrage,
    sante, securite, usage, vitesse,
};

/// Ce que Clean demande à Windows.
pub trait Systeme: Send + Sync {
    /// Programmes du registre et applis du Store (lecture seule).
    fn programmes(&self) -> (Vec<programmes::Programme>, Option<String>);
    /// Lance la désinstallation officielle, attend la fin de l'assistant lancé (au plus 30 min)
    /// et rend son code de sortie quand il y en a un.
    fn desinstaller(&self, p: &programmes::Programme) -> Result<(programmes::Lancement, Option<u32>), String>;
    fn encore_installe(&self, p: &programmes::Programme) -> bool;
    fn executables_en_cours(&self) -> Vec<PathBuf>;
    fn demarrage(&self, annule: &AtomicBool) -> Result<(Vec<demarrage::Entree>, Option<String>), String>;
    /// Règle une entrée de l'utilisateur ; rend la valeur d'avant.
    fn regler_demarrage(&self, source: demarrage::Source, nom: &str, activer: bool)
    -> std::io::Result<Option<Vec<u8>>>;
    /// Active ou désactive une tâche planifiée de votre compte, sans droits (spec 036).
    fn regler_tache(&self, chemin: &str, activer: bool) -> std::io::Result<()>;
    /// Règle des entrées par l'aide élevée (ADR 0016), une seule invite de Windows. `None` :
    /// invite refusée.
    fn regler_demarrage_eleve(
        &self,
        ids: &[String],
        activer: bool,
    ) -> Result<Option<Vec<reglage_demarrage::Resultat>>, String>;
    fn chercher_logiciels(
        &self,
        accepter_sources: bool,
        annule: &AtomicBool,
    ) -> Result<logiciels::Analyse, logiciels::ErreurLogiciels>;
    fn mettre_a_jour(&self, m: &logiciels::MiseAJour, accepter_licences: bool) -> logiciels::Issue;
    fn chercher_pilotes(&self, annule: &AtomicBool) -> Result<pilotes::Recherche, pilotes::ErreurPilotes>;
    fn sante(&self, annule: &AtomicBool) -> Result<Vec<sante::EtatVolume>, String>;
    /// La mesure de l'écran « Vitesse » (spec 015), en lecture seule ; `processus` : avec la
    /// mesure de 3 s du processeur et de la mémoire de chaque programme.
    fn vitesse(&self, processus: bool, annule: &AtomicBool) -> Result<vitesse::Releve, String>;
    /// L'icône d'un programme en PNG (spec 018, ADR 0008), après le filtre des chemins.
    fn icone(&self, source: &icones::Source) -> Option<Vec<u8>>;
    /// Un geste de l'écran « Vitesse » (spec 020, lot E, ADR 0010), au clic seulement ; rend ce qui
    /// a été fait, en une phrase.
    fn geste(&self, g: vitesse::Geste) -> Result<String, String>;
    /// La durée des derniers démarrages (spec 020, lot D, ADR 0009) : l'aide élevée lit le journal
    /// Diagnostics-Performance. `None` : invite refusée.
    fn duree_demarrage(&self) -> Result<Option<diagnostic::DureeDemarrage>, String>;
    /// Les lancements connus de Windows (UserAssist, spec 029), en lecture seule.
    fn lancements(&self) -> Vec<usage::Lancement> {
        Vec::new()
    }
    /// Les inscriptions du Centre de sécurité (spec 029), en lecture seule.
    fn inscriptions_securite(&self) -> Vec<securite::Inscription> {
        Vec::new()
    }
    /// La valeur `Run` de l'utilisateur, telle quelle (spec 032).
    fn lire_valeur_run(&self, nom: &str) -> Option<demarrage::ValeurRun> {
        demarrage::lire_valeur_run(nom)
    }
    /// Retire la valeur `Run` de l'utilisateur si elle est encore `attendue` (ADR 0013).
    fn retirer_valeur_run(&self, attendue: &demarrage::ValeurRun) -> std::io::Result<()>;
    /// Remet une valeur `Run` retirée par Clean ; refusé si le nom est pris.
    fn remettre_valeur_run(&self, v: &demarrage::ValeurRun) -> std::io::Result<()>;
    /// Le raccourci de votre dossier Démarrage qui porte ce nom.
    fn raccourci_demarrage(&self, nom: &str) -> Option<PathBuf> {
        demarrage::raccourci_utilisateur(nom)
    }
    /// L'état de Microsoft Defender, sans droits (spec 034).
    fn etat_defender(&self) -> Result<defender::EtatDefender, String>;
    /// Les exclusions de Defender, par l'aide élevée en lecture seule (ADR 0015). `None` : invite
    /// refusée.
    fn exclusions_defender(
        &self,
        env: clean_core::catalogue::Environnement<'_>,
    ) -> Result<Option<Vec<defender::Exclusion>>, String>;
    /// Les ports en écoute, sans droits (spec 034).
    fn ports(&self) -> Result<Vec<ports::Ecoute>, String>;
    /// Un exécutable inscrit au Centre de sécurité existe-t-il encore ?
    fn executable_present(&self, chemin: &str) -> bool {
        securite::executable_present(chemin)
    }
}

/// Le vrai Windows.
pub struct SystemeWindows;

/// L'heure actuelle en FILETIME (centaines de nanosecondes depuis 1601).
pub fn filetime_maintenant() -> u64 {
    let secondes = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    (secondes + 11_644_473_600) * 10_000_000
}

impl Systeme for SystemeWindows {
    fn programmes(&self) -> (Vec<programmes::Programme>, Option<String>) {
        programmes::lire()
    }

    fn lancements(&self) -> Vec<usage::Lancement> {
        usage::lire()
    }

    fn inscriptions_securite(&self) -> Vec<securite::Inscription> {
        securite::lire(&AtomicBool::new(false))
    }

    fn desinstaller(&self, p: &programmes::Programme) -> Result<(programmes::Lancement, Option<u32>), String> {
        let (lancement, assistant) = programmes::desinstaller(p).map_err(|e| e.to_string())?;
        let code = assistant.and_then(|a| a.attendre(30 * 60 * 1000));
        Ok((lancement, code))
    }

    fn encore_installe(&self, p: &programmes::Programme) -> bool {
        programmes::encore_installe(p)
    }

    fn executables_en_cours(&self) -> Vec<PathBuf> {
        programmes::executables_en_cours()
    }

    fn demarrage(&self, annule: &AtomicBool) -> Result<(Vec<demarrage::Entree>, Option<String>), String> {
        demarrage::lire(annule)
    }

    fn regler_demarrage(
        &self,
        source: demarrage::Source,
        nom: &str,
        activer: bool,
    ) -> std::io::Result<Option<Vec<u8>>> {
        demarrage::regler(source, nom, activer, filetime_maintenant())
    }

    fn retirer_valeur_run(&self, attendue: &demarrage::ValeurRun) -> std::io::Result<()> {
        demarrage::retirer_valeur_run(attendue)
    }

    fn remettre_valeur_run(&self, v: &demarrage::ValeurRun) -> std::io::Result<()> {
        demarrage::remettre_valeur_run(v)
    }

    fn chercher_logiciels(
        &self,
        accepter_sources: bool,
        annule: &AtomicBool,
    ) -> Result<logiciels::Analyse, logiciels::ErreurLogiciels> {
        logiciels::chercher(accepter_sources, annule)
    }

    fn mettre_a_jour(&self, m: &logiciels::MiseAJour, accepter_licences: bool) -> logiciels::Issue {
        logiciels::mettre_a_jour(m, accepter_licences)
    }

    fn chercher_pilotes(&self, annule: &AtomicBool) -> Result<pilotes::Recherche, pilotes::ErreurPilotes> {
        pilotes::chercher(annule)
    }

    fn sante(&self, annule: &AtomicBool) -> Result<Vec<sante::EtatVolume>, String> {
        sante::lire(annule)
    }

    fn vitesse(&self, processus: bool, annule: &AtomicBool) -> Result<vitesse::Releve, String> {
        vitesse::lire(processus, annule)
    }

    fn icone(&self, source: &icones::Source) -> Option<Vec<u8>> {
        icones::lire(source)
    }

    fn geste(&self, g: vitesse::Geste) -> Result<String, String> {
        gestes::faire(g)
    }

    fn duree_demarrage(&self) -> Result<Option<diagnostic::DureeDemarrage>, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        match diagnostic::mesurer(&exe, true) {
            Ok(d) => Ok(Some(d)),
            Err(eleve::ErreurRapide::Refusee | eleve::ErreurRapide::Annulee) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn etat_defender(&self) -> Result<defender::EtatDefender, String> {
        defender::lire_etat()
    }

    fn regler_tache(&self, chemin: &str, activer: bool) -> std::io::Result<()> {
        demarrage::regler_tache(chemin, activer)
    }

    fn regler_demarrage_eleve(
        &self,
        ids: &[String],
        activer: bool,
    ) -> Result<Option<Vec<reglage_demarrage::Resultat>>, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        match reglage_demarrage::regler_par_aide(&exe, ids, activer, true) {
            Ok(r) => Ok(Some(r)),
            Err(eleve::ErreurRapide::Refusee | eleve::ErreurRapide::Annulee) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn exclusions_defender(
        &self,
        env: clean_core::catalogue::Environnement<'_>,
    ) -> Result<Option<Vec<defender::Exclusion>>, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        match defender::lire_exclusions(&exe, true, env) {
            Ok(l) => Ok(Some(l)),
            Err(eleve::ErreurRapide::Refusee | eleve::ErreurRapide::Annulee) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn ports(&self) -> Result<Vec<ports::Ecoute>, String> {
        ports::lire()
    }
}

/// L'état de l'entretien gardé par le service entre deux commandes.
#[derive(Default)]
pub struct EtatEntretien {
    /// La dernière liste des programmes : la fenêtre ne donne que leurs identifiants.
    pub programmes: Mutex<Vec<programmes::Programme>>,
    /// Restes proposés, par clé opaque : `(programme, chemin)`.
    pub restes: Mutex<Vec<(String, String, PathBuf)>>,
    /// Programmes dont la désinstallation est déjà notée au journal.
    pub notes: Mutex<Vec<String>>,
    /// La dernière recherche de winget et son heure (secondes depuis 1970).
    pub logiciels: Mutex<Option<(logiciels::Analyse, u64)>>,
    pub annule_logiciels: AtomicBool,
    pub annule_pilotes: AtomicBool,
    /// « Arrêter après celle-ci ».
    pub arret_file: AtomicBool,
    /// Une file de mises à jour tourne.
    pub file_en_cours: AtomicBool,
    /// Une recherche de winget, une recherche de pilotes, une désinstallation en cours : une seule
    /// de chaque à la fois, même si la fenêtre en demandait deux.
    pub recherche_logiciels: AtomicBool,
    pub recherche_pilotes: AtomicBool,
    pub desinstallation: AtomicBool,
    /// La mesure de l'écran « Vitesse » : une à la fois, annulable.
    pub mesure_vitesse: AtomicBool,
    pub annule_vitesse: AtomicBool,
    /// Les gestes proposés par la dernière mesure de la vitesse (spec 020) : la fenêtre ne peut
    /// demander que l'un d'eux.
    pub gestes: Mutex<Vec<vitesse::Geste>>,
    /// Un geste, une lecture de la durée du démarrage : un à la fois.
    pub geste_en_cours: AtomicBool,
    pub lecture_duree: AtomicBool,
    /// La dernière liste du démarrage : la fenêtre ne demande ses icônes que par identifiant.
    pub demarrage: Mutex<Vec<demarrage::Entree>>,
    /// Les éléments de la dernière lecture des dépôts git (spec 033), par clé opaque.
    pub depots: Mutex<Vec<(String, crate::vue_depots::Element)>>,
    /// Place et nombre des copies fusionnées de cette lecture, et son heure (pour le Bilan).
    pub resume_depots: Mutex<Option<(u64, usize, u64)>>,
    /// Écran Sécurité (spec 034) : les fichiers des trouvailles et les exécutables des écoutes, par
    /// indice de clé opaque ; les comptes du Bilan ; la recherche des secrets, une à la fois.
    pub fichiers_secrets: Mutex<Vec<PathBuf>>,
    pub chemins_ecoutes: Mutex<Vec<Option<PathBuf>>>,
    pub resume_securite: Mutex<crate::vue_securite::SecuriteBilan>,
    pub recherche_secrets: AtomicBool,
    pub annule_secrets: AtomicBool,
    /// Icônes déjà lues pendant la session, par source et date de modification du fichier.
    pub icones: Mutex<CacheIcones>,
}

/// Les icônes lues, par (source, date de modification du fichier) : `None` quand il n'y en a pas.
pub type CacheIcones = std::collections::HashMap<(icones::Source, Option<u64>), Option<String>>;

/// Tant qu'il vit, le drapeau reste levé ; il retombe tout seul, même après une erreur.
pub struct Occupe<'a>(&'a AtomicBool);

impl Drop for Occupe<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl EtatEntretien {
    pub fn remettre(drapeau: &AtomicBool) {
        drapeau.store(false, Ordering::SeqCst);
    }

    /// Lève le drapeau, ou refuse s'il l'est déjà.
    pub fn occuper<'a>(drapeau: &'a AtomicBool, deja: &str) -> Result<Occupe<'a>, String> {
        if drapeau.swap(true, Ordering::SeqCst) { Err(deja.to_string()) } else { Ok(Occupe(drapeau)) }
    }
}

/// Délai d'attente d'un assistant de désinstallation.
pub const ATTENTE_ASSISTANT: Duration = Duration::from_secs(30 * 60);
