//! Écran « Démarrage » (spec 011) côté service : la liste avec un conseil, et le réglage de toutes
//! les entrées (spec 036, ADR 0016) : celles de votre compte sans droits, vos tâches planifiées par
//! `schtasks`, le reste par l'aide élevée, une seule invite de Windows par lot. Une entrée de
//! l'utilisateur dont le programme est introuvable se retire, et se remet (spec 032, ADR 0013).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde::Serialize;

use clean_core::categories::{self, Categorie};
use clean_core::corbeille::Issue;
use clean_core::demarrage::{Entree, Etat, Niveau, Reglage, Retrait, Source, ValeurRun};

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
    /// Les entrées retirées par Clean et pas encore remises (spec 032).
    pub retirees: Vec<RetireeVue>,
    /// Ce que Clean a désactivé et qui l'est encore : « Tout réactiver » (spec 036).
    pub a_reactiver: Vec<String>,
}

/// Le résultat d'un réglage par l'invite de Windows ou d'un lot (spec 036).
#[derive(Debug, Clone, Default, Serialize)]
pub struct LotVue {
    /// Les identifiants réglés.
    pub faits: Vec<String>,
    /// Ce qui n'a pas changé, avec la raison.
    pub refus: Vec<RefusVue>,
    /// L'invite de Windows a été refusée : les entrées qui la demandaient n'ont pas changé.
    pub invite_refusee: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RefusVue {
    pub id: String,
    pub nom: String,
    pub raison: String,
}

/// Une entrée retirée par Clean (spec 032), d'après le journal.
#[derive(Debug, Clone, Serialize)]
pub struct RetireeVue {
    pub id: String,
    pub nom: String,
    pub horodatage: u64,
    /// Vrai pour une valeur du registre (« Remettre l'entrée ») ; faux pour un raccourci, qui se
    /// remet depuis la corbeille.
    pub remettable: bool,
}

impl Service {
    /// Ce que Clean a désactivé en dernier (d'après le journal), actif ou non depuis.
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

    /// Les entrées retirées par Clean et pas encore remises, avec la valeur notée (spec 032).
    fn retirees(&self) -> Vec<(RetireeVue, Option<ValeurRun>)> {
        let mut liste: Vec<(RetireeVue, Option<ValeurRun>)> = Vec::new();
        for l in self.journal.lire().unwrap_or_default() {
            let Some(id) = l["entree"].as_str() else { continue };
            match l["action"].as_str() {
                Some("demarrage-retire") => {
                    let valeur: Option<ValeurRun> = serde_json::from_value(l["valeur"].clone()).ok();
                    liste.retain(|(r, _)| r.id != id);
                    liste.push((
                        RetireeVue {
                            id: id.to_string(),
                            nom: l["nom"].as_str().unwrap_or(id).to_string(),
                            horodatage: l["horodatage"].as_u64().unwrap_or(0),
                            remettable: valeur.is_some(),
                        },
                        valeur,
                    ));
                }
                Some("demarrage-remis" | "demarrage-non-retire") => liste.retain(|(r, _)| r.id != id),
                _ => {}
            }
        }
        liste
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
        let entrees: Vec<EntreeVue> = entrees
            .into_iter()
            .map(|e| EntreeVue {
                reglable: e.reglable(),
                reactive_seul: e.etat == Etat::Activee && desactivees.contains(&e.id),
                ailleurs: if e.reglable() { None } else { e.source.ailleurs() },
                categorie: categories::de_l_entree(&e),
                entree: e,
            })
            .collect();
        let retirees = self.retirees().into_iter().map(|(r, _)| r).collect();
        let a_reactiver = entrees_vues_a_reactiver(&entrees, &desactivees);
        Ok(DemarrageVue { entrees, erreur_taches, actives, desactivables, retirees, a_reactiver })
    }

    /// Retire une entrée de l'utilisateur dont le programme est introuvable (spec 032, ADR 0013),
    /// d'après son identifiant. Le cœur relit l'entrée et sa cible : si l'entrée a changé depuis
    /// la liste montrée, ou si le programme est revenu, rien n'est retiré. Une valeur `Run` est
    /// notée au journal **avant** d'être retirée ; un raccourci va à la corbeille.
    pub fn retirer_demarrage(&self, id: &str) -> Result<String, String> {
        let (source, nom) = id.split_once(':').ok_or("Entrée inconnue.")?;
        let source = Source::depuis_nom(source).ok_or("Entrée inconnue.")?;
        if source.retrait() != Retrait::Clean {
            return Err("Clean ne retire pas cette entrée : lancez vous-même la commande affichée.".into());
        }
        let montree = self
            .entretien
            .demarrage
            .lock()
            .map_err(|_| "Liste indisponible : relisez-la.")?
            .iter()
            .find(|e| e.id == id)
            .cloned()
            .ok_or("Entrée inconnue : relisez la liste.")?;
        let (fraiches, _) = self.systeme.demarrage(&AtomicBool::new(false))?;
        let Some(e) = fraiches.iter().find(|e| e.id == id) else {
            return Err("L’entrée n’existe plus : rien à retirer.".into());
        };
        if e.cible_existe {
            return Err("Le programme est de nouveau là : l’entrée est gardée.".into());
        }
        if e.commande != montree.commande {
            return Err("L’entrée a changé depuis la lecture : rien n’est retiré. Relisez la liste.".into());
        }
        if !e.introuvable {
            return Err("Clean ne peut pas dire que son programme a disparu : l’entrée est gardée.".into());
        }
        match source {
            Source::HkcuRun => {
                let valeur = self.systeme.lire_valeur_run(nom).ok_or("L’entrée n’existe plus : rien à retirer.")?;
                self.journal
                    .ecrire_retrait_demarrage(id, &e.nom_affiche, Some(&valeur), None)
                    .map_err(|err| format!("Le journal n’a pas pu être écrit, rien n’est retiré : {err}."))?;
                if let Err(err) = self.systeme.retirer_valeur_run(&valeur) {
                    let _ = self.journal.ecrire_remise_demarrage(id, &e.nom_affiche, false);
                    return Err(format!("L’entrée n’a pas été retirée : {err}."));
                }
            }
            Source::HkcuDossier => {
                let chemin: PathBuf = self.systeme.raccourci_demarrage(nom).ok_or("Raccourci introuvable.")?;
                let attendu = chemin.clone();
                let garde: clean_core::corbeille::Garde = Arc::new(move |p| p == attendu && p.is_file());
                let resultat = self
                    .corbeille
                    .recycler(std::slice::from_ref(&chemin), garde)
                    .map_err(|err| format!("Le raccourci n’a pas été mis à la corbeille : {err}."))?;
                if !matches!(resultat.first().map(|r| &r.issue), Some(Issue::Corbeille(_))) {
                    return Err("Le raccourci n’a pas été mis à la corbeille.".into());
                }
                let _ = self.journal.ecrire_retrait_demarrage(id, &e.nom_affiche, None, Some(&chemin));
            }
            _ => return Err("Clean ne retire pas cette entrée.".into()),
        }
        if let Ok(mut garde) = self.entretien.demarrage.lock() {
            garde.retain(|x| x.id != id);
        }
        Ok(if source == Source::HkcuRun {
            format!("{} est retirée du démarrage. Clean garde de quoi la remettre.", e.nom_affiche)
        } else {
            format!("Le raccourci de {} est dans la corbeille.", e.nom_affiche)
        })
    }

    /// Remet une valeur `Run` retirée par Clean, à l'identique (spec 032) ; refusé si une entrée
    /// du même nom existe déjà.
    pub fn remettre_demarrage(&self, id: &str) -> Result<String, String> {
        let (retiree, valeur) = self
            .retirees()
            .into_iter()
            .find(|(r, _)| r.id == id)
            .ok_or("Cette entrée n’a pas été retirée par Clean, ou elle est déjà remise.")?;
        let valeur = valeur.ok_or("Ce raccourci se remet depuis la corbeille.")?;
        self.systeme.remettre_valeur_run(&valeur).map_err(|err| {
            if err.kind() == std::io::ErrorKind::AlreadyExists {
                "Une entrée du même nom existe déjà : rien n’est écrasé.".to_string()
            } else {
                format!("L’entrée n’a pas été remise : {err}.")
            }
        })?;
        let _ = self.journal.ecrire_remise_demarrage(id, &retiree.nom, true);
        Ok(format!("{} est remise au démarrage, à l’identique.", retiree.nom))
    }

    /// Désactive ou réactive une entrée qui se règle **sans droits** (votre compte, vos tâches
    /// planifiées), d'après son identifiant (`<source>:<nom>`), revérifié dans une lecture fraîche.
    /// Noté au journal avec la valeur d'avant. Une entrée qui demande l'administrateur passe par
    /// [`Service::regler_demarrage_eleve`].
    pub fn regler_demarrage(&self, id: &str, activer: bool) -> Result<Etat, String> {
        let (entrees, _) = self.systeme.demarrage(&AtomicBool::new(false))?;
        let entree = entrees.iter().find(|e| e.id == id).ok_or("Entrée introuvable : relisez la liste.")?;
        self.regler_sans_droits(entree, activer)?;
        Ok(if activer { Etat::Activee } else { Etat::Desactivee })
    }

    fn regler_sans_droits(&self, entree: &Entree, activer: bool) -> Result<(), String> {
        if !entree.reglable() {
            return Err("Clean ne règle pas cette entrée.".into());
        }
        let avant = match entree.reglage {
            Reglage::Clean => self
                .systeme
                .regler_demarrage(entree.source, &entree.nom, activer)
                .map_err(|e| format!("Le réglage n’a pas pu être écrit : {e}."))?,
            Reglage::Tache => {
                self.systeme.regler_tache(&entree.nom, activer).map_err(|e| format!("Windows a refusé : {e}."))?;
                None
            }
            Reglage::Administrateur => return Err("Cette entrée demande l’autorisation de Windows.".into()),
            Reglage::Aucun => return Err("Clean ne règle pas cette entrée.".into()),
        };
        let _ = self.journal.ecrire_demarrage(&entree.id, &entree.nom_affiche, activer, avant.as_deref());
        Ok(())
    }

    /// Règle des entrées par l'aide élevée (ADR 0016) : une seule invite de Windows. L'aide relit
    /// tout elle-même ; ce qui est fait est noté au journal.
    pub fn regler_demarrage_eleve(&self, ids: &[String], activer: bool) -> Result<LotVue, String> {
        let (entrees, _) = self.systeme.demarrage(&AtomicBool::new(false))?;
        let mut lot = LotVue::default();
        let mut a_envoyer = Vec::new();
        for id in ids {
            match entrees.iter().find(|e| &e.id == id) {
                Some(e) if e.reglable() && matches!(e.reglage, Reglage::Administrateur | Reglage::Tache) => {
                    a_envoyer.push(e.clone());
                }
                Some(e) => lot.refus.push(refus(e, "Clean ne règle pas cette entrée par l’invite de Windows.")),
                None => lot.refus.push(RefusVue {
                    id: id.clone(),
                    nom: id.clone(),
                    raison: "Entrée introuvable : relisez la liste.".into(),
                }),
            }
        }
        self.envoyer_a_l_aide(&a_envoyer, activer, &mut lot)?;
        Ok(lot)
    }

    fn envoyer_a_l_aide(&self, entrees: &[Entree], activer: bool, lot: &mut LotVue) -> Result<(), String> {
        if entrees.is_empty() {
            return Ok(());
        }
        let ids: Vec<String> = entrees.iter().map(|e| e.id.clone()).collect();
        // L'aide élevée en échec : ce qui est déjà réglé sans droits reste fait et compté (spec 040).
        let reponse = match self.systeme.regler_demarrage_eleve(&ids, activer) {
            Ok(r) => r,
            Err(erreur) => {
                lot.refus.extend(entrees.iter().map(|e| refus(e, &format!("L’aide de Windows a échoué : {erreur}"))));
                return Ok(());
            }
        };
        let Some(resultats) = reponse else {
            lot.invite_refusee = true;
            lot.refus.extend(entrees.iter().map(|e| refus(e, "Invite de Windows refusée : rien n’a changé.")));
            return Ok(());
        };
        for e in entrees {
            match resultats.iter().find(|r| r.id == e.id) {
                Some(r) if r.fait => {
                    let avant = r.avant.as_deref().and_then(depuis_hex);
                    let _ = self.journal.ecrire_demarrage(&e.id, &e.nom_affiche, activer, avant.as_deref());
                    lot.faits.push(e.id.clone());
                }
                Some(r) => lot.refus.push(refus(e, r.erreur.as_deref().unwrap_or("Rien n’a changé."))),
                None => lot.refus.push(refus(e, "L’aide n’a pas répondu pour cette entrée.")),
            }
        }
        Ok(())
    }

    /// Un lot (spec 036) : désactiver les entrées conseillées (`activer` faux), ou réactiver ce
    /// que Clean a désactivé (`activer` vrai). Ce qui se règle sans droits l'est d'abord ; le reste
    /// passe par une seule invite de Windows.
    pub fn lot_demarrage(&self, activer: bool) -> Result<LotVue, String> {
        let (entrees, _) = self.systeme.demarrage(&AtomicBool::new(false))?;
        let desactivees = self.desactivees_par_clean();
        let choisies: Vec<&Entree> = entrees
            .iter()
            .filter(|e| e.reglable())
            .filter(|e| {
                if activer {
                    e.etat == Etat::Desactivee && desactivees.contains(&e.id)
                } else {
                    e.etat == Etat::Activee && e.niveau == Niveau::Desactivable
                }
            })
            .collect();
        let mut lot = LotVue::default();
        let mut eleve = Vec::new();
        for e in choisies {
            match e.reglage {
                Reglage::Administrateur => eleve.push(e.clone()),
                _ => match self.regler_sans_droits(e, activer) {
                    Ok(()) => lot.faits.push(e.id.clone()),
                    // Une tâche que Windows refuse sans droits passe par l'invite.
                    Err(_) if e.reglage == Reglage::Tache => eleve.push(e.clone()),
                    Err(raison) => lot.refus.push(refus(e, &raison)),
                },
            }
        }
        self.envoyer_a_l_aide(&eleve, activer, &mut lot)?;
        Ok(lot)
    }
}

fn refus(e: &Entree, raison: &str) -> RefusVue {
    RefusVue { id: e.id.clone(), nom: e.nom_affiche.clone(), raison: raison.to_string() }
}

fn depuis_hex(t: &str) -> Option<Vec<u8>> {
    if !t.len().is_multiple_of(2) {
        return None;
    }
    (0..t.len()).step_by(2).map(|i| u8::from_str_radix(t.get(i..i + 2)?, 16).ok()).collect()
}

/// Les entrées désactivées par Clean (d'après le journal), encore désactivées et réglables.
fn entrees_vues_a_reactiver(entrees: &[EntreeVue], desactivees: &[String]) -> Vec<String> {
    entrees
        .iter()
        .filter(|e| e.reglable && e.entree.etat == Etat::Desactivee && desactivees.contains(&e.entree.id))
        .map(|e| e.entree.id.clone())
        .collect()
}
