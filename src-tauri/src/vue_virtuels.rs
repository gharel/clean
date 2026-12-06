//! Disques virtuels de WSL et de Docker (spec 008), vus de la fenêtre : l'aperçu du compactage,
//! le compactage, et le retrait (définitif) de ce que Docker n'utilise plus.
//!
//! Préparer n'arrête rien et ne lance rien qui écrive : `wsl --shutdown` n'est lancé qu'à la
//! validation d'un aperçu qui l'annonce, une seule fois, dans les dix minutes. Clean ne ferme
//! jamais Docker Desktop : il demande de le quitter.

use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;

use clean_core::catalogue::{Emplacement, Methode, Regle};
use clean_core::format::taille as afficher;
use clean_core::virtuels::{self, LigneDocker, commandes};

use crate::service::{Service, VALIDITE_APERCU, VirtuelMesure};

const GO: u64 = 1024 * 1024 * 1024;

/// Un aperçu de disque virtuel en attente de validation.
pub(crate) enum GardeVirtuel {
    Compactage {
        cree: Instant,
        regle: String,
        id: String,
        nom: String,
        fichier: PathBuf,
        distribution: Option<String>,
        creux: bool,
    },
    Docker {
        cree: Instant,
    },
}

impl GardeVirtuel {
    fn cree(&self) -> Instant {
        match self {
            GardeVirtuel::Compactage { cree, .. } | GardeVirtuel::Docker { cree } => *cree,
        }
    }
}

/// Ce que la fenêtre montre avant de compacter.
#[derive(Debug, Clone, Serialize)]
pub struct CompactageVue {
    pub id: u64,
    pub disque: String,
    pub chemin: String,
    pub taille: u64,
    /// Espace utilisé à l'intérieur, s'il a pu être lu sans rien démarrer.
    pub utilise: Option<u64>,
    /// « creux » (mode creux puis fstrim, sans droits) ou « classique » (aide élevée).
    pub methode: String,
    /// Ce qui sera arrêté.
    pub arrets: Vec<String>,
    /// Programmes Linux en cours, quand on peut les lire.
    pub programmes: Vec<String>,
    pub duree: String,
    pub blocages: Vec<String>,
    pub avertissements: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RapportCompactage {
    pub disque: String,
    pub avant: u64,
    pub apres: u64,
    pub methode: String,
    pub notes: Vec<String>,
}

/// Ce que Docker n'utilise plus, d'après `docker system df` (les volumes n'y sont jamais).
#[derive(Debug, Clone, Serialize)]
pub struct DockerVue {
    pub id: u64,
    pub lignes: Vec<LigneDocker>,
    pub recuperable: u64,
    /// Les commandes exactes qui seront lancées.
    pub commandes: Vec<String>,
    pub blocages: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RapportDocker {
    pub recupere: u64,
    pub note: String,
}

fn ligne(arguments: &[String]) -> String {
    format!("docker {}", arguments.join(" "))
}

impl Service {
    /// État des disques d'une règle « compacter », pour la mesure. Ne démarre rien : l'espace
    /// utilisé n'est lu que dans une distribution (ou un Docker) qui tourne déjà.
    pub(crate) fn etat_virtuels(&self, regle: &Regle, trouves: &[Emplacement]) -> Vec<VirtuelMesure> {
        if regle.methode != Methode::Compacter || trouves.is_empty() {
            return Vec::new();
        }
        let wsl = trouves.iter().any(|e| e.virtuel.as_deref().is_some_and(|id| id != virtuels::DOCKER));
        let en_cours = if wsl { self.outils.en_cours() } else { Vec::new() };
        trouves
            .iter()
            .filter_map(|e| {
                let id = e.virtuel.clone()?;
                if id == virtuels::DOCKER {
                    let en_cours = self.outils.docker_desktop_tourne();
                    let utilise =
                        if en_cours { self.outils.docker_df().map(|l| l.iter().map(|x| x.taille).sum()) } else { None };
                    Some(VirtuelMesure { id, utilise, en_cours })
                } else {
                    let distribution = e.libelle.clone().unwrap_or_default();
                    let tourne = en_cours.contains(&distribution);
                    let utilise = if tourne { self.outils.utilise(&distribution) } else { None };
                    Some(VirtuelMesure { id, utilise, en_cours: tourne })
                }
            })
            .collect()
    }

    /// Le disque désigné par la fenêtre (`wsl:{GUID}` ou `docker`), retrouvé dans le catalogue.
    fn disque_virtuel(&self, id: &str) -> Result<(&Regle, Emplacement), String> {
        if !virtuels::id_valide(id) {
            return Err("Disque virtuel inconnu.".into());
        }
        let perimetre = self.perimetre();
        for regle in self.catalogue.regles.iter().filter(|r| r.methode == Methode::Compacter) {
            if let Some(e) = self
                .catalogue
                .emplacements_dans(regle, &*self.env, &perimetre)
                .into_iter()
                .find(|e| e.virtuel.as_deref() == Some(id))
            {
                return Ok((regle, e));
            }
        }
        Err("Ce disque virtuel n’existe plus. Relancez l’analyse.".into())
    }

    fn garder(&self, garde: GardeVirtuel) -> u64 {
        let id = self.prochain_id();
        if let Ok(mut table) = self.apercus_virtuels.lock() {
            table.retain(|_, g| g.cree().elapsed() < VALIDITE_APERCU);
            table.insert(id, garde);
        }
        id
    }

    fn reprendre(&self, id: u64) -> Result<GardeVirtuel, String> {
        let garde = self
            .apercus_virtuels
            .lock()
            .map_err(|_| "État interne illisible.".to_string())?
            .remove(&id)
            .ok_or("Cet aperçu n’existe pas ou a déjà servi. Revoyez-le.")?;
        if garde.cree().elapsed() >= VALIDITE_APERCU {
            return Err("Cet aperçu a plus de dix minutes. Revoyez-le.".into());
        }
        Ok(garde)
    }

    /// L'aperçu d'un compactage : ce qui sera arrêté, la durée probable, ce qui l'empêche.
    /// N'arrête rien.
    pub fn preparer_compactage(&self, id: &str) -> Result<CompactageVue, String> {
        let (regle, e) = self.disque_virtuel(id)?;
        let fichier = e.fichiers.first().cloned().ok_or("Disque virtuel introuvable.")?;
        let taille = virtuels::taille(&fichier).unwrap_or(0);
        let docker = id == virtuels::DOCKER;
        let nom = e.libelle.clone().unwrap_or_else(|| regle.nom.clone());
        let distribution = if docker { None } else { e.libelle.clone() };

        let en_cours = self.outils.en_cours();
        let mut arrets = vec![if en_cours.is_empty() {
            "WSL (wsl --shutdown) : aucune distribution ne tourne en ce moment.".to_string()
        } else {
            format!(
                "Toutes les distributions WSL (wsl --shutdown), pas seulement celle-ci. En ce moment : {}.",
                en_cours.join(", ")
            )
        }];
        let mut programmes = Vec::new();
        for d in &en_cours {
            programmes.extend(self.outils.programmes_linux(d).into_iter().map(|p| format!("{p} ({d})")));
        }
        let mut blocages = Vec::new();
        if self.outils.docker_desktop_tourne() {
            blocages.push(
                "Docker Desktop tourne : quittez-le (clic droit sur son icône près de l’horloge, « Quit Docker Desktop »), puis revoyez l’aperçu. Clean ne le ferme jamais lui-même."
                    .into(),
            );
        } else if docker {
            arrets.push("Docker Desktop est quitté : rien d’autre à arrêter.".into());
        }
        // Jamais deux fois de suite : rien n'a été écrit depuis le dernier compactage.
        if let (Some(fait), Some(ecrit)) = (self.journal.dernier_compactage(id), virtuels::modifie(&fichier))
            && fait >= ecrit
        {
            blocages.push(format!(
                "{nom} a déjà été compacté et rien n’y a été écrit depuis : un nouveau compactage ne rendrait rien."
            ));
        }

        let creux = !docker && self.outils.wsl_version().is_some_and(|(majeure, _, _)| majeure >= 2);
        let minutes = (taille / (5 * GO)).max(1);
        let duree = if creux {
            "Une à quelques minutes : WSL rend l’espace libre sans recopier le disque.".to_string()
        } else {
            format!("Environ {minutes} min pour {} : ne mettez pas le PC en veille.", afficher(taille))
        };
        let mut avertissements = vec![
            "Aucune donnée n’est retirée : seul l’espace libre du disque est rendu à Windows.".to_string(),
            "Sur un PC portable, branchez-le sur secteur avant de commencer.".to_string(),
        ];
        avertissements.push(if creux {
            "Clean active le mode creux de la distribution (il reste actif ensuite), puis lance fstrim dedans (elle démarre un instant). Si WSL refuse le mode creux, Clean passe au compactage classique : Windows demandera alors l’autorisation.".into()
        } else {
            "Windows demandera l’autorisation : seule une petite aide de Clean compacte le disque, puis s’arrête.".into()
        });

        let utilise = self.etat_virtuels(regle, std::slice::from_ref(&e)).first().and_then(|v| v.utilise);
        let apercu = self.garder(GardeVirtuel::Compactage {
            cree: Instant::now(),
            regle: regle.id.clone(),
            id: id.to_string(),
            nom: nom.clone(),
            fichier: fichier.clone(),
            distribution,
            creux,
        });
        Ok(CompactageVue {
            id: apercu,
            disque: nom,
            chemin: fichier.display().to_string(),
            taille,
            utilise,
            methode: if creux { "creux" } else { "classique" }.into(),
            arrets,
            programmes,
            duree,
            blocages,
            avertissements,
        })
    }

    /// Compacte le disque de l'aperçu `apercu` (consommé, même en cas de refus). `etape` reçoit
    /// chaque étape. Rien ne s'arrête si Docker Desktop tourne ou si le disque a changé.
    pub fn compacter(&self, apercu: u64, etape: &dyn Fn(&str)) -> Result<RapportCompactage, String> {
        let GardeVirtuel::Compactage { regle, id, nom, fichier, distribution, creux, .. } = self.reprendre(apercu)?
        else {
            return Err("Cet aperçu n’est pas celui d’un compactage.".into());
        };
        if self.outils.docker_desktop_tourne() {
            return Err("Rien n’a été arrêté : Docker Desktop tourne. Quittez-le, puis revoyez l’aperçu.".into());
        }
        let (_, e) = self.disque_virtuel(&id)?;
        if e.fichiers.first() != Some(&fichier) {
            return Err("Le disque a changé depuis l’aperçu : rien n’a été arrêté. Revoyez l’aperçu.".into());
        }
        if let (Some(fait), Some(ecrit)) = (self.journal.dernier_compactage(&id), virtuels::modifie(&fichier))
            && fait >= ecrit
        {
            return Err(format!("{nom} a déjà été compacté et rien n’y a été écrit depuis : rien n’a été arrêté."));
        }
        let avant = virtuels::taille(&fichier).ok_or("Taille du disque illisible : rien n’a été arrêté.")?;
        let mut notes = Vec::new();
        let arreter = |etape: &dyn Fn(&str)| {
            etape("Arrêt de WSL");
            self.outils.arreter_wsl().map_err(|e| format!("WSL ne s’est pas arrêté ({e}) : rien n’a été compacté."))
        };
        arreter(etape)?;
        let mut methode = "classique";
        let mut classique = true;
        if let Some(d) = &distribution {
            let mut rendu_creux = false;
            if creux {
                etape("Mode creux");
                match self.outils.rendre_creux(d) {
                    Ok(()) => rendu_creux = true,
                    Err(e) => notes.push(note_creux(&e)),
                }
            }
            etape("Espace libre rendu au disque (fstrim)");
            match self.outils.fstrim(d) {
                Ok(()) if rendu_creux => {
                    methode = "creux";
                    classique = false;
                }
                Ok(()) => {}
                Err(e) => notes.push(note_fstrim(d, &e)),
            }
            if classique {
                arreter(etape)?;
            }
        }
        if classique {
            etape("Compactage (autorisation de Windows)");
            self.outils.compacter_par_aide(&id).map_err(|e| {
                let point = if e.ends_with('.') { "" } else { "." };
                format!("{e}{point} WSL redémarrera au prochain usage.")
            })?;
        }
        let apres = virtuels::taille(&fichier).unwrap_or(avant);
        if let Err(e) = self.journal.ecrire_compactage(&regle, &id, avant, apres) {
            notes.push(format!("Journal non écrit : {e}"));
        }
        if apres >= avant {
            notes.push("Rien n’a été rendu : le disque était déjà compact.".into());
        }
        Ok(RapportCompactage { disque: nom, avant, apres, methode: methode.into(), notes })
    }

    /// L'aperçu de ce que Docker n'utilise plus. Ne retire rien.
    pub fn preparer_docker(&self) -> Result<DockerVue, String> {
        let mut blocages = Vec::new();
        let lignes: Vec<LigneDocker> = match self.outils.docker_df() {
            Some(l) => l.into_iter().filter(|l| l.genre != "Local Volumes").collect(),
            None => {
                blocages.push(
                    "Docker ne répond pas : lancez Docker Desktop pour voir et retirer ses données inutilisées.".into(),
                );
                Vec::new()
            }
        };
        let recuperable = lignes.iter().map(|l| l.recuperable).sum();
        if blocages.is_empty() && recuperable == 0 {
            blocages.push("Docker n’a rien d’inutilisé à retirer.".into());
        }
        let id = self.garder(GardeVirtuel::Docker { cree: Instant::now() });
        Ok(DockerVue {
            id,
            lignes,
            recuperable,
            commandes: vec![ligne(&commandes::docker_prune()), ligne(&commandes::builder_prune())],
            blocages,
        })
    }

    /// Lance `docker system prune` puis `docker builder prune` (définitif, sans les volumes).
    pub fn nettoyer_docker(&self, apercu: u64) -> Result<RapportDocker, String> {
        let GardeVirtuel::Docker { .. } = self.reprendre(apercu)? else {
            return Err("Cet aperçu n’est pas celui de Docker.".into());
        };
        if self.outils.docker_df().is_none() {
            return Err("Docker ne répond plus : rien n’a été retiré.".into());
        }
        let recupere = self.outils.nettoyer_docker()?;
        let _ = self.journal.ecrire_docker("docker", recupere);
        Ok(RapportDocker {
            recupere,
            note: "Cette place reste dans le disque virtuel de Docker : elle ne revient à Windows qu’après un compactage. Quittez Docker Desktop, puis « Compacter… »."
                .into(),
        })
    }
}

/// Le refus du mode creux, en clair (spec 028) : WSL le désactive souvent par prudence, et le
/// compactage classique qui suit est aussi sûr.
pub(crate) fn note_creux(erreur: &str) -> String {
    let bas = erreur.to_lowercase();
    if ["sparse", "espac", "désactivé", "disabled"].iter().any(|m| bas.contains(m)) {
        "WSL a désactivé le mode creux par prudence : compactage classique, aussi sûr.".into()
    } else {
        format!("WSL a refusé le mode creux ({erreur}) : compactage classique.")
    }
}

/// L'échec de fstrim, en clair (spec 028) : le plus souvent, l'outil manque dans la distribution.
pub(crate) fn note_fstrim(distribution: &str, erreur: &str) -> String {
    let bas = erreur.to_lowercase();
    let absent = bas.contains("execvpe")
        || ["no such file", "not found", "introuvable", "aucun fichier"].iter().any(|m| bas.contains(m));
    if absent {
        format!("fstrim n’est pas installé dans {distribution} (paquet util-linux) : compactage classique.")
    } else {
        format!("fstrim n’a pas abouti ({erreur}) : compactage classique.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_de_wsl_en_clair() {
        let fr = "La prise en charge des VHD espacés est actuellement désactivée en raison d’une possible corruption des données.";
        assert_eq!(note_creux(fr), "WSL a désactivé le mode creux par prudence : compactage classique, aussi sûr.");
        assert_eq!(note_creux("Sparse VHD support is currently disabled"), note_creux(fr));
        assert!(note_creux("autre chose").contains("(autre chose)"));
        let absent = note_fstrim("Ubuntu", "execvpe(fstrim) failed: No such file or directory");
        assert_eq!(absent, "fstrim n’est pas installé dans Ubuntu (paquet util-linux) : compactage classique.");
        assert!(note_fstrim("Ubuntu", "délai dépassé").contains("(délai dépassé)"));
    }
}
