//! Rappel quand le disque du système dépasse 90 % (spec 009). Désactivé par défaut. Activé, il
//! crée une **tâche planifiée de l'utilisateur**, sans droits, qui lance `clean-app.exe --verifier`
//! une fois par jour (au plus) ; la vérification se termine sans rien afficher sous le seuil, sinon
//! elle montre une notification de Windows. Désactiver le rappel ou désinstaller Clean retire la
//! tâche. Aucun processus ne reste en mémoire entre deux vérifications.

use std::io;
use std::path::Path;
use std::process::Command;

use crate::format;

/// Nom de la tâche planifiée (aussi dans `src-tauri/windows/hooks.nsh`, pour la désinstallation).
pub const TACHE: &str = "Clean - rappel disque plein";
/// Argument de `clean-app.exe` qui lance la vérification.
pub const ARG_VERIFIER: &str = "--verifier";
/// Occupation à partir de laquelle le rappel se montre, en pourcentage.
pub const SEUIL_PAR_DEFAUT: u32 = 90;
/// Identifiant d'application des notifications : celui que l'installateur donne au raccourci du
/// menu Démarrer (l'identifiant du paquet dans `tauri.conf.json`).
pub const APPLICATION: &str = "io.github.gharel.clean";

fn echapper(texte: &str) -> String {
    texte.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// La définition XML de la tâche : chaque jour à midi, ou dès que possible si le PC était éteint
/// (une seule fois), au nom de l'utilisateur connecté, sans élévation, cinq minutes au plus.
pub fn definition(exe: &Path) -> String {
    let exe = echapper(&exe.display().to_string());
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Clean : un rappel par jour, seulement si le disque du système est plein à plus de 90 %. Se désactive dans les Réglages de Clean.</Description>
  </RegistrationInfo>
  <Triggers>
    <CalendarTrigger>
      <StartBoundary>2026-01-01T12:00:00</StartBoundary>
      <Enabled>true</Enabled>
      <ScheduleByDay>
        <DaysInterval>1</DaysInterval>
      </ScheduleByDay>
    </CalendarTrigger>
  </Triggers>
  <Principals>
    <Principal id="Utilisateur">
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <ExecutionTimeLimit>PT5M</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Utilisateur">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>{ARG_VERIFIER}</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

fn schtasks(arguments: &[&str]) -> io::Result<std::process::Output> {
    use std::os::windows::process::CommandExt;
    const SANS_FENETRE: u32 = 0x0800_0000;
    Command::new("schtasks.exe").args(arguments).creation_flags(SANS_FENETRE).output()
}

fn sortie(o: &std::process::Output) -> String {
    let texte = String::from_utf8_lossy(&o.stderr).trim().to_string();
    if texte.is_empty() { String::from_utf8_lossy(&o.stdout).trim().to_string() } else { texte }
}

/// Crée (ou remplace) la tâche planifiée de l'utilisateur. Sans droits.
pub fn creer(exe: &Path) -> io::Result<()> {
    let fichier = std::env::temp_dir().join(format!("clean-rappel-{}.xml", std::process::id()));
    // Le Planificateur lit le XML en UTF-16, avec sa marque d'ordre des octets.
    let mut octets = vec![0xFF, 0xFE];
    octets.extend(definition(exe).encode_utf16().flat_map(u16::to_le_bytes));
    std::fs::write(&fichier, octets)?;
    let nom = fichier.display().to_string();
    let resultat = schtasks(&["/Create", "/F", "/TN", TACHE, "/XML", &nom]);
    // Fichier provisoire écrit ci-dessus, et lui seulement.
    let _ = std::fs::remove_file(&fichier);
    let o = resultat?;
    if o.status.success() { Ok(()) } else { Err(io::Error::other(sortie(&o))) }
}

/// Vrai si la tâche existe.
pub fn existe() -> bool {
    schtasks(&["/Query", "/TN", TACHE]).is_ok_and(|o| o.status.success())
}

/// Retire la tâche ; ne fait rien si elle n'existe pas.
pub fn supprimer() -> io::Result<()> {
    if !existe() {
        return Ok(());
    }
    let o = schtasks(&["/Delete", "/F", "/TN", TACHE])?;
    if o.status.success() { Ok(()) } else { Err(io::Error::other(sortie(&o))) }
}

/// Occupation d'un volume en pourcentage entier (arrondi vers le bas), d'après l'espace libre et
/// l'espace total.
pub fn occupation(libre: u64, total: u64) -> u32 {
    if total == 0 { 0 } else { (total.saturating_sub(libre) as u128 * 100 / total as u128) as u32 }
}

/// Le texte de la notification : « C: est plein à 93 % : 41 Go peuvent se vider (mesure du
/// 3 décembre 2026). » Sans mesure enregistrée, il invite à ouvrir Clean. `decalage` : minutes
/// de l'heure locale par rapport à l'UTC.
pub fn message(volume: &str, pourcentage: u32, mesure: Option<(u64, u64)>, decalage: i64) -> String {
    let volume = volume.trim_end_matches('\\');
    match mesure {
        Some((recuperable, date)) if recuperable > 0 => format!(
            "{volume} est plein à {pourcentage}\u{a0}% : {} peuvent se vider (mesure du {}).",
            format::taille(recuperable),
            format::date(date, decalage)
        ),
        _ => format!("{volume} est plein à {pourcentage}\u{a0}%. Ouvrez Clean pour voir ce qui peut se vider."),
    }
}

/// Montre une notification de Windows et attend au plus `attente` qu'on clique dessus : vrai si
/// elle a été cliquée. Si Windows refuse la notification (application non installée), une simple
/// boîte de message la remplace.
pub fn notifier(titre: &str, texte: &str, attente: std::time::Duration) -> bool {
    crate::win::notification::montrer(APPLICATION, titre, texte, attente)
}

/// Minutes à ajouter à l'UTC pour l'heure locale de ce PC.
pub fn decalage_local() -> i64 {
    crate::win::notification::decalage_local()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definition_de_la_tache() {
        let xml = definition(Path::new(r"C:\Users\Utilisateur\AppData\Local\Clean\R&D <1>\clean-app.exe"));
        assert!(
            xml.contains(
                r"<Command>C:\Users\Utilisateur\AppData\Local\Clean\R&amp;D &lt;1&gt;\clean-app.exe</Command>"
            )
        );
        assert!(xml.contains("<Arguments>--verifier</Arguments>"));
        assert!(xml.contains("<LogonType>InteractiveToken</LogonType>"), "au nom de l'utilisateur connecté");
        assert!(xml.contains("<RunLevel>LeastPrivilege</RunLevel>"), "jamais élevée");
        assert!(xml.contains("<DaysInterval>1</DaysInterval>"));
        assert!(xml.contains("<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>"));
        assert!(xml.contains("<StartWhenAvailable>true</StartWhenAvailable>"));
        assert!(!xml.contains("HighestAvailable"));
        assert!(!xml.contains("<UserId>"), "aucun compte ni nom d'utilisateur écrit");
    }

    #[test]
    fn occupation_et_message() {
        assert_eq!(occupation(0, 0), 0);
        assert_eq!(occupation(70, 1000), 93);
        assert_eq!(occupation(101, 1000), 89);
        assert_eq!(occupation(0, u64::MAX), 100);
        let go = 1u64 << 30;
        // 4 décembre 2026, 0 h UTC.
        let date = 1_796_342_400;
        assert_eq!(
            message("C:\\", 93, Some((41 * go, date)), 0),
            "C: est plein à 93\u{a0}% : 41,0\u{a0}Go peuvent se vider (mesure du 4\u{a0}décembre\u{a0}2026)."
        );
        assert_eq!(
            message("C:", 95, None, 0),
            "C: est plein à 95\u{a0}%. Ouvrez Clean pour voir ce qui peut se vider."
        );
        assert_eq!(message("C:", 95, Some((0, date)), 0), message("C:", 95, None, 0));
    }
}
