//! Aide élevée qui règle l'état d'entrées de démarrage (spec 036, ADR 0016).
//!
//! Au clic, après confirmation, le principal relance son propre exécutable par l'invite UAC avec
//! `--regler-demarrage <identifiants> <0|1> --canal <nom>`. Les identifiants (`<source>:<nom>`)
//! sont encodés en hexadécimal : la ligne de commande ne porte que `[0-9a-f.]`. L'aide **relit
//! elle-même** les entrées, refuse tout identifiant absent de sa lecture, non réglable, ou de votre
//! compte (le registre de l'utilisateur se règle sans droits, et l'aide peut tourner sous un autre
//! compte administrateur), règle les autres par le geste de l'outil de Windows, et rend un résultat
//! par identifiant. Rien n'est jamais retiré.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::demarrage::{self, Entree, Reglage, Source};
use crate::diagnostic;
use crate::eleve::{self, ErreurRapide};

pub const ARG_REGLER: &str = "--regler-demarrage";
/// Au plus 64 entrées par invite de Windows.
pub const MAX_IDS: usize = 64;

/// Les identifiants en hexadécimal, séparés par des points.
pub fn encoder(ids: &[String]) -> String {
    ids.iter().map(|id| id.bytes().map(|b| format!("{b:02x}")).collect::<String>()).collect::<Vec<_>>().join(".")
}

/// L'inverse d'[`encoder`] : refuse tout autre caractère, un identifiant vide ou plus de
/// [`MAX_IDS`] identifiants.
pub fn decoder(texte: &str) -> Result<Vec<String>, String> {
    let erreur = || "identifiants illisibles".to_string();
    if texte.is_empty() || !texte.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b) || b == b'.') {
        return Err(erreur());
    }
    let ids: Vec<String> = texte
        .split('.')
        .map(|h| {
            if h.is_empty() || !h.len().is_multiple_of(2) {
                return Err(erreur());
            }
            let octets: Option<Vec<u8>> =
                (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).ok()).collect();
            String::from_utf8(octets.ok_or_else(erreur)?).map_err(|_| erreur())
        })
        .collect::<Result<_, _>>()?;
    if ids.len() > MAX_IDS {
        return Err(format!("au plus {MAX_IDS} entrées à la fois"));
    }
    Ok(ids)
}

/// Une demande analysée : les identifiants, l'état voulu, le canal.
#[derive(Debug, PartialEq, Eq)]
pub struct Demande {
    pub ids: Vec<String>,
    pub activer: bool,
    pub canal: String,
}

/// Exactement `--regler-demarrage <hex> <0|1> --canal clean-mft-<32 hex>`.
pub fn analyser_arguments(arguments: &[String]) -> Result<Demande, String> {
    let message = || format!("arguments attendus : {ARG_REGLER} <identifiants> <0|1> --canal <nom>");
    let [ordre, ids, etat, canal_arg, canal] = arguments else {
        return Err(message());
    };
    if ordre != ARG_REGLER || canal_arg != eleve::ARG_CANAL || !eleve::canal_valide(canal) {
        return Err(message());
    }
    let activer = match etat.as_str() {
        "1" => true,
        "0" => false,
        _ => return Err(message()),
    };
    Ok(Demande { ids: decoder(ids)?, activer, canal: canal.clone() })
}

/// Le résultat du réglage d'une entrée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resultat {
    pub id: String,
    pub fait: bool,
    /// Pourquoi rien n'a changé.
    pub erreur: Option<String>,
    /// Les octets `StartupApproved` d'avant, en hexadécimal (entrées du registre), pour le journal.
    pub avant: Option<String>,
}

/// Le geste qui règle une entrée ; rend les octets `StartupApproved` d'avant (registre).
pub type Geste<'a> = dyn Fn(&Entree, bool) -> std::io::Result<Option<Vec<u8>>> + 'a;

/// Règle chaque identifiant d'après `entrees` (une lecture fraîche) ; `agir` fait le geste.
pub fn appliquer(ids: &[String], activer: bool, entrees: &[Entree], agir: &Geste<'_>) -> Vec<Resultat> {
    ids.iter()
        .map(|id| {
            let refus = |texte: &str| Resultat { id: id.clone(), fait: false, erreur: Some(texte.into()), avant: None };
            let Some(e) = entrees.iter().find(|e| &e.id == id) else {
                return refus("Entrée introuvable : relisez la liste.");
            };
            if !e.reglable() {
                return refus("Clean ne règle pas cette entrée.");
            }
            if !matches!(e.reglage, Reglage::Administrateur | Reglage::Tache) {
                return refus("Cette entrée se règle sans l'invite de Windows.");
            }
            match agir(e, activer) {
                Ok(avant) => Resultat {
                    id: id.clone(),
                    fait: true,
                    erreur: None,
                    avant: avant.map(|o| o.iter().map(|b| format!("{b:02x}")).collect()),
                },
                Err(err) => refus(&err.to_string()),
            }
        })
        .collect()
}

/// Le geste réel : `schtasks.exe /Change` pour une tâche, `StartupApproved` de HKLM sinon.
pub fn agir(e: &Entree, activer: bool) -> std::io::Result<Option<Vec<u8>>> {
    match e.source {
        Source::Tache => demarrage::regler_tache(&e.nom, activer).map(|()| None),
        Source::HklmRun | Source::HklmRun32 | Source::HklmDossier => {
            demarrage::regler_machine(e.source, &e.nom, activer, filetime_maintenant())
        }
        _ => Err(std::io::Error::other("Clean ne règle pas cette entrée ici.")),
    }
}

/// L'heure actuelle en FILETIME (centaines de nanosecondes depuis 1601), pour `StartupApproved`.
fn filetime_maintenant() -> u64 {
    let secondes = std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    (secondes + 11_644_473_600) * 10_000_000
}

/// Point d'entrée de l'aide : rend le code de sortie.
pub fn servir(arguments: &[String]) -> i32 {
    let Some(canal) = arguments.get(4).filter(|c| eleve::canal_valide(c)) else { return 2 };
    let Ok(mut tube) = eleve::ouvrir_tube_client(canal) else { return 3 };
    let resultat = analyser_arguments(arguments).and_then(|d| {
        let (entrees, _) = demarrage::lire(&std::sync::atomic::AtomicBool::new(false))?;
        serde_json::to_value(appliquer(&d.ids, d.activer, &entrees, &agir)).map_err(|e| e.to_string())
    });
    if diagnostic::envoyer_json(&mut tube, resultat).is_ok() { 0 } else { 5 }
}

/// Côté principal : lance l'aide (par l'invite UAC si `eleve`) et rend ses résultats.
pub fn regler_par_aide(exe: &Path, ids: &[String], activer: bool, eleve: bool) -> Result<Vec<Resultat>, ErreurRapide> {
    if ids.is_empty() || ids.len() > MAX_IDS {
        return Err(ErreurRapide::Aide(format!("de 1 à {MAX_IDS} entrées à la fois")));
    }
    let ordre = format!("{ARG_REGLER} {} {}", encoder(ids), if activer { 1 } else { 0 });
    let json = diagnostic::lancer_aide(exe, &ordre, eleve)?;
    serde_json::from_value(json).map_err(|e| ErreurRapide::Aide(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demarrage::{Etat, Niveau, Retrait};

    fn entree(source: Source, nom: &str, pour_tous: bool) -> Entree {
        Entree {
            id: format!("{}:{nom}", source.nom()),
            source,
            nom: nom.into(),
            nom_affiche: nom.into(),
            commande: String::new(),
            cible: None,
            cible_existe: true,
            script_inconnu: false,
            editeur: None,
            etat: Etat::Activee,
            niveau: Niveau::Desactivable,
            conseil: String::new(),
            systeme: false,
            declencheurs: Vec::new(),
            pour_tous,
            introuvable: false,
            retrait: Retrait::ALaMain,
            commandes_retrait: Vec::new(),
            reglage: source.reglage(pour_tous),
            verrouille: false,
        }
    }

    #[test]
    fn identifiants_encodes_sans_caractere_dangereux() {
        let ids = vec![r"tache:\Éditeur\Mise à jour".to_string(), "hklm-run:Nom \"x\" & y".to_string()];
        let texte = encoder(&ids);
        assert!(texte.bytes().all(|b| b.is_ascii_hexdigit() || b == b'.'));
        assert_eq!(decoder(&texte).unwrap(), ids);
        for mauvais in ["", "zz", "abc", "41..42", "41 42", "4G", "41;42", "ff"] {
            assert!(decoder(mauvais).is_err(), "{mauvais}");
        }
        let trop: Vec<String> = (0..=MAX_IDS).map(|i| format!("tache:\\t{i}")).collect();
        assert!(decoder(&encoder(&trop)).is_err());
    }

    #[test]
    fn arguments_analyses_strictement() {
        let canal = format!("clean-mft-{}", "a".repeat(32));
        let ids = encoder(&["tache:\\T".to_string()]);
        let a = |v: &[&str]| analyser_arguments(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            a(&[ARG_REGLER, &ids, "0", "--canal", &canal]),
            Ok(Demande { ids: vec!["tache:\\T".into()], activer: false, canal: canal.clone() })
        );
        assert!(a(&[ARG_REGLER, &ids, "1", "--canal", &canal]).unwrap().activer);
        for v in [
            vec![ARG_REGLER, &ids, "2", "--canal", &canal],
            vec![ARG_REGLER, "tache:T", "0", "--canal", &canal],
            vec![ARG_REGLER, &ids, "0", "--canal", "autre"],
            vec![ARG_REGLER, &ids, "0", "--canal"],
            vec![ARG_REGLER, &ids, "0", "--canal", &canal, "x"],
            vec![diagnostic::ARG_DUREE, &ids, "0", "--canal", &canal],
        ] {
            assert!(a(&v).is_err(), "{v:?}");
        }
    }

    #[test]
    fn seules_les_entrees_relues_et_reglables_par_l_aide() {
        let mut systeme = entree(Source::HklmRun, "Systeme", true);
        systeme.systeme = true;
        let mut verrou = entree(Source::HklmRun, "Antivirus", true);
        verrou.verrouille = true;
        let entrees = vec![
            entree(Source::HklmRun, "Machine", true),
            entree(Source::Tache, r"\T", false),
            entree(Source::HkcuRun, "Vous", false),
            entree(Source::Strategie, "Imposee", true),
            systeme,
            verrou,
        ];
        let fait = std::cell::RefCell::new(Vec::new());
        let agir = |e: &Entree, activer: bool| {
            fait.borrow_mut().push((e.id.clone(), activer));
            Ok(Some(vec![2, 0]))
        };
        let ids: Vec<String> = [
            "hklm-run:Machine",
            r"tache:\T",
            "hkcu-run:Vous",
            "strategie:Imposee",
            "hklm-run:Systeme",
            "hklm-run:Antivirus",
            "hklm-run:Absente",
        ]
        .map(String::from)
        .to_vec();
        let r = appliquer(&ids, false, &entrees, &agir);
        assert_eq!(r.iter().map(|x| x.fait).collect::<Vec<_>>(), [true, true, false, false, false, false, false]);
        assert_eq!(r[0].avant.as_deref(), Some("0200"));
        assert_eq!(*fait.borrow(), [("hklm-run:Machine".to_string(), false), (r"tache:\T".to_string(), false)]);
    }

    #[test]
    fn jamais_de_retrait_ni_d_interprete() {
        let source = include_str!("reglage_demarrage.rs");
        let code = source.split("#[cfg(test)]").next().unwrap_or_default();
        for interdit in ["/Delete", "retirer_valeur", "remove_file", "powershell", "cmd.exe", "Remove-"] {
            assert!(!code.contains(interdit), "{interdit}");
        }
    }
}
