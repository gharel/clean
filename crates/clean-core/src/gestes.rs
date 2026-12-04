//! Les trois gestes de l'écran Vitesse (spec 020, lot E, ADR 0010).
//!
//! Clean ne les propose que quand la mesure les justifie, ne les fait qu'au clic après une
//! confirmation, et les note au journal. Chacun passe par l'outil officiel de Windows, avec des
//! arguments **fixes** écrits ici : la fenêtre n'envoie que le nom du geste.
//!
//! - **Plan Équilibré** : `PowerSetActiveScheme`, comme le Panneau de configuration ; l'ancien plan
//!   reste installé et se reprend de la même façon.
//! - **TRIM** : `fsutil behavior set DisableDeleteNotify NTFS 0`, par l'invite UAC.
//! - **Analyse rapide de Defender** : `MpCmdRun.exe -Scan -ScanType 1`, en arrière-plan.
//!
//! Jamais sur le PC de développement : les essais réels ne tournent que dans l'intégration
//! continue (`CLEAN_ESSAI_ALIMENTATION`, `CLEAN_ESSAI_TRIM`, `CLEAN_ESSAI_DEFENDER`).

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use windows::core::GUID;

use crate::vitesse::Geste;
use crate::win;

/// Le plan Équilibré livré avec Windows.
const PLAN_EQUILIBRE: GUID = GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);

/// Les arguments de `fsutil` : remettre TRIM pour NTFS, rien d'autre.
pub const ARGUMENTS_TRIM: &str = "behavior set DisableDeleteNotify NTFS 0";
/// Les arguments de `MpCmdRun` : une analyse rapide.
pub const ARGUMENTS_ANALYSE: [&str; 3] = ["-Scan", "-ScanType", "1"];

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn system32() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join("System32")
}

/// `fsutil.exe`, par son chemin complet dans System32.
pub fn fsutil() -> PathBuf {
    system32().join("fsutil.exe")
}

/// `MpCmdRun.exe` de Microsoft Defender, s'il est installé.
pub fn mpcmdrun() -> Option<PathBuf> {
    let chemin = PathBuf::from(std::env::var_os("ProgramFiles")?).join("Windows Defender").join("MpCmdRun.exe");
    (chemin.is_absolute() && chemin.is_file()).then_some(chemin)
}

/// TRIM est-il coupé pour NTFS ? (Valeur absente : actif, comme le dit `fsutil`.)
pub fn trim_coupe() -> Option<bool> {
    let cle = win::registre::lire_cle(win::Ruche::Machine, r"SYSTEM\CurrentControlSet\Control\FileSystem")?;
    Some(cle.nombre("DisableDeleteNotification") == Some(1))
}

/// Fait le geste et rend ce qui a été fait, en une phrase.
pub fn faire(g: Geste) -> Result<String, String> {
    match g {
        Geste::PlanEquilibre => plan_equilibre(),
        Geste::ReactiverTrim => reactiver_trim(),
        Geste::AnalyseDefender => analyse_defender(),
    }
}

fn plan_equilibre() -> Result<String, String> {
    let avant = win::alimentation::plan_actif();
    win::alimentation::activer(&PLAN_EQUILIBRE)
        .map_err(|e| format!("Windows a refusé de changer de plan ({e})\u{a0}: rien n'a changé."))?;
    if win::alimentation::plan_actif() != Some(PLAN_EQUILIBRE) {
        return Err("Le plan actif n'a pas changé.".into());
    }
    Ok(if avant.is_some_and(|p| p != PLAN_EQUILIBRE) {
        "Plan Équilibré activé. L'ancien plan reste installé\u{a0}: les options d'alimentation permettent de le reprendre."
            .into()
    } else {
        "Plan Équilibré activé.".into()
    })
}

fn reactiver_trim() -> Result<String, String> {
    let processus = match win::eleve::lancer(&fsutil(), ARGUMENTS_TRIM, true) {
        Ok(p) => p,
        Err(e) if e.raw_os_error() == Some(win::eleve::ERREUR_ANNULEE) => {
            return Err("Invite refusée\u{a0}: rien n'a changé.".into());
        }
        Err(e) => return Err(format!("fsutil n'a pas pu être lancé ({e}).")),
    };
    if !processus.attendre_fin(60_000) {
        return Err("fsutil n'a pas répondu en une minute.".into());
    }
    match processus.code_sortie() {
        Some(0) => {}
        code => return Err(format!("fsutil a échoué (code {}).", code.map_or("inconnu".into(), |c| c.to_string()))),
    }
    match trim_coupe() {
        Some(false) => Ok("TRIM réactivé pour NTFS.".into()),
        _ => Err("fsutil a répondu, mais TRIM est toujours coupé.".into()),
    }
}

fn analyse_defender() -> Result<String, String> {
    let exe = mpcmdrun().ok_or("MpCmdRun.exe introuvable\u{a0}: Microsoft Defender n'est peut-être pas installé.")?;
    let mut analyse = Command::new(&exe)
        .args(ARGUMENTS_ANALYSE)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("L'analyse n'a pas pu être lancée ({e})."))?;
    // Un refus de Defender (service arrêté, antivirus tiers) arrive en une ou deux secondes : on
    // l'attend un peu pour ne pas annoncer une analyse qui n'a pas lieu. Au-delà, elle tourne.
    let debut = Instant::now();
    while debut.elapsed() < ATTENTE_REFUS {
        match analyse.try_wait() {
            Ok(Some(statut)) if statut.success() => {
                return Ok("Analyse rapide terminée\u{a0}: Sécurité Windows donne le résultat.".into());
            }
            Ok(Some(statut)) => {
                let code = statut.code().map_or("inconnu".into(), |c| format!("{:#x}", c as u32));
                return Err(format!(
                    "Microsoft Defender a répondu par une erreur (code {code})\u{a0}: Sécurité Windows en dit plus."
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(format!("L'analyse n'a pas pu être suivie ({e}).")),
        }
    }
    Ok("Analyse rapide en cours\u{a0}: Microsoft Defender la poursuit en arrière-plan, Sécurité Windows donne le résultat."
        .into())
}

/// Le temps laissé à Defender pour refuser l'analyse.
const ATTENTE_REFUS: Duration = Duration::from_secs(5);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programmes_et_arguments_fixes() {
        let f = fsutil();
        assert!(f.is_absolute() && f.ends_with(r"System32\fsutil.exe"));
        assert_eq!(ARGUMENTS_TRIM, "behavior set DisableDeleteNotify NTFS 0");
        assert!(ARGUMENTS_TRIM.ends_with(" 0"), "jamais 1 : Clean ne coupe pas TRIM");
        assert_eq!(ARGUMENTS_ANALYSE, ["-Scan", "-ScanType", "1"], "une analyse rapide, jamais complète");
        if let Some(m) = mpcmdrun() {
            assert!(m.is_absolute() && m.ends_with(r"Windows Defender\MpCmdRun.exe"));
        }
        assert_eq!(format!("{PLAN_EQUILIBRE:?}").to_lowercase(), crate::vitesse::PLAN_EQUILIBRE);
    }

    /// Lecture seule, sur tout PC.
    #[test]
    fn lectures() {
        assert!(trim_coupe().is_some());
        assert!(win::alimentation::plan_actif().is_some());
    }

    /// Intégration continue seulement : le plan Équilibré activé, puis l'ancien plan remis.
    #[test]
    fn plan_equilibre_reel() {
        if std::env::var_os("CLEAN_ESSAI_ALIMENTATION").is_none() {
            return;
        }
        let avant = win::alimentation::plan_actif().expect("plan actif");
        let message = faire(Geste::PlanEquilibre).expect("geste");
        assert!(message.starts_with("Plan Équilibré activé"), "{message}");
        assert_eq!(win::alimentation::plan_actif(), Some(PLAN_EQUILIBRE));
        win::alimentation::activer(&avant).expect("plan remis");
        assert_eq!(win::alimentation::plan_actif(), Some(avant));
    }

    /// Intégration continue seulement (droits sans invite) : TRIM déjà actif y reste actif.
    #[test]
    fn trim_reel() {
        if std::env::var_os("CLEAN_ESSAI_TRIM").is_none() {
            return;
        }
        assert_eq!(faire(Geste::ReactiverTrim), Ok("TRIM réactivé pour NTFS.".into()));
        assert_eq!(trim_coupe(), Some(false));
    }

    /// Intégration continue seulement : l'analyse se lance (son résultat ne compte pas ici).
    #[test]
    fn analyse_defender_reelle() {
        if std::env::var_os("CLEAN_ESSAI_DEFENDER").is_none() || mpcmdrun().is_none() {
            return;
        }
        // Lancée, ou refusée par Defender (service arrêté sur la machine d'essai) : dit, jamais tu.
        match faire(Geste::AnalyseDefender) {
            Ok(m) => assert!(m.starts_with("Analyse rapide"), "{m}"),
            Err(e) => assert!(e.contains("Microsoft Defender"), "{e}"),
        }
    }
}
