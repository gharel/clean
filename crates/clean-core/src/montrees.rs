//! Les commandes que Clean **montre** pour que vous les lanciez vous-même, et ne lance jamais :
//! retirer une distribution WSL (spec 035), retirer une entrée de démarrage de tout l'ordinateur
//! (spec 032, ADR 0013), protéger une clé ou retirer une exclusion de Defender (spec 034, ADR 0015).
//!
//! Ce module ne fait que construire du texte : aucun `Command`, aucun appel à Windows (un test lit
//! la source). Chaque valeur insérée a été vérifiée par l'appelant, ou est mise entre guillemets
//! simples de PowerShell, où seul `'` est spécial (doublé).

/// Une valeur entre guillemets simples de PowerShell : rien n'y est interprété, `'` est doublé.
pub fn guillemets_ps(valeur: &str) -> String {
    format!("'{}'", valeur.replace('\'', "''"))
}

/// Retirer une distribution vous-même (spec 035), dans PowerShell : l'exporter sur le Bureau,
/// puis la désinscrire (définitif). Le nom a été vérifié par `virtuels` : ni espace, ni
/// guillemet, ni option.
pub fn retirer_distribution(nom: &str) -> Vec<String> {
    vec![format!(r#"wsl --export {nom} "$env:USERPROFILE\Desktop\{nom}.tar""#), format!("wsl --unregister {nom}")]
}

/// Vrai si le texte peut aller entre guillemets simples de PowerShell **et** être passé tel quel
/// à un programme de Windows : pas de guillemet double (Windows PowerShell 5.1 le passerait mal),
/// pas de caractère de contrôle, pas vide.
fn argument_sur(t: &str) -> bool {
    !t.is_empty() && !t.contains('"') && !t.chars().any(char::is_control)
}

/// Protéger une clé privée par une phrase de passe (spec 034) : la clé publique ne change pas.
pub fn proteger_cle(chemin: &str) -> Option<Vec<String>> {
    argument_sur(chemin).then(|| vec![format!("ssh-keygen -p -f {}", guillemets_ps(chemin))])
}

/// Réserver un fichier à votre compte (spec 034) : héritage coupé, vous seul avec tous les droits.
pub fn reserver_au_compte(chemin: &str) -> Option<Vec<String>> {
    argument_sur(chemin)
        .then(|| vec![format!(r#"icacls {} /inheritance:r /grant:r "${{env:USERNAME}}:F""#, guillemets_ps(chemin))])
}

/// Ne plus suivre un fichier dans git, puis l'ignorer (spec 034). Le fichier reste sur le disque ;
/// le secret reste dans l'historique du dépôt.
pub fn ne_plus_suivre(depot: &str, relatif: &str) -> Option<Vec<String>> {
    if !argument_sur(depot) || !argument_sur(relatif) {
        return None;
    }
    let motif = relatif.replace('\\', "/");
    Some(vec![
        format!("git -C {} rm --cached -- {}", guillemets_ps(depot), guillemets_ps(&motif)),
        format!(
            "Add-Content -LiteralPath {} -Value {}",
            guillemets_ps(&format!("{depot}\\.gitignore")),
            guillemets_ps(&format!("/{motif}"))
        ),
    ])
}

/// Retirer une exclusion de Microsoft Defender (spec 034), dans un terminal administrateur.
/// `genre` : `Path`, `Extension`, `Process` ou `IpAddress`.
pub fn retirer_exclusion(genre: &str, valeur: &str) -> Option<Vec<String>> {
    let genre = ["Path", "Extension", "Process", "IpAddress"].into_iter().find(|g| *g == genre)?;
    argument_sur(valeur).then(|| vec![format!("Remove-MpPreference -Exclusion{genre} {}", guillemets_ps(valeur))])
}

/// Sauver la clé `Run` sur le Bureau, puis retirer **une** valeur (spec 032). Dans PowerShell ;
/// pour une clé de HKLM, dans un terminal administrateur. `None` si le nom ne peut pas être écrit
/// sans risque.
pub fn sauver_et_retirer_valeur(cle: &str, nom: &str) -> Option<Vec<String>> {
    if !argument_sur(cle) || !argument_sur(nom) {
        return None;
    }
    Some(vec![
        format!(r#"reg export {} "$env:USERPROFILE\Desktop\demarrage-sauvegarde.reg" /y"#, guillemets_ps(cle)),
        format!("reg delete {} /v {} /f", guillemets_ps(cle), guillemets_ps(nom)),
    ])
}

/// Sauver une tâche planifiée sur le Bureau (XML, à réimporter par `schtasks /Create /XML`), puis
/// la retirer (spec 032). Dans PowerShell.
pub fn sauver_et_retirer_tache(chemin: &str) -> Option<Vec<String>> {
    if !argument_sur(chemin) || !chemin.starts_with('\\') {
        return None;
    }
    let tn = guillemets_ps(chemin);
    Some(vec![
        format!(
            r#"schtasks /Query /TN {tn} /XML | Out-File -Encoding unicode "$env:USERPROFILE\Desktop\tache-sauvegarde.xml""#
        ),
        format!("schtasks /Delete /TN {tn} /F"),
    ])
}

/// Mettre de côté un raccourci du dossier Démarrage : le déplacer sur le Bureau (spec 032). Pour le
/// dossier commun, dans un terminal administrateur.
pub fn mettre_de_cote_raccourci(chemin: &std::path::Path) -> Option<Vec<String>> {
    let texte = chemin.to_string_lossy();
    if !argument_sur(&texte) {
        return None;
    }
    Some(vec![format!(r#"Move-Item -LiteralPath {} -Destination "$env:USERPROFILE\Desktop""#, guillemets_ps(&texte))])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guillemets_doubles() {
        assert_eq!(guillemets_ps(r"C:\a'b"), r"'C:\a''b'");
    }

    #[test]
    fn distribution() {
        let c = retirer_distribution("Debian");
        assert_eq!(c[0], r#"wsl --export Debian "$env:USERPROFILE\Desktop\Debian.tar""#);
        assert_eq!(c[1], "wsl --unregister Debian");
    }

    #[test]
    fn demarrage() {
        let c =
            sauver_et_retirer_valeur(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "Outil d'Éditeur").unwrap();
        assert_eq!(
            c[0],
            r#"reg export 'HKCU\Software\Microsoft\Windows\CurrentVersion\Run' "$env:USERPROFILE\Desktop\demarrage-sauvegarde.reg" /y"#
        );
        assert_eq!(c[1], r"reg delete 'HKCU\Software\Microsoft\Windows\CurrentVersion\Run' /v 'Outil d''Éditeur' /f");
        // `$`, `%`, `&`, `;` restent du texte entre guillemets simples.
        let c = sauver_et_retirer_valeur("HKCU\\x", "a $(calc) %b% & c; d").unwrap();
        assert!(c[1].ends_with("/v 'a $(calc) %b% & c; d' /f"));
        assert!(sauver_et_retirer_valeur("HKCU\\x", "a\"b").is_none());
        assert!(sauver_et_retirer_valeur("HKCU\\x", "a\nb").is_none());
        assert!(sauver_et_retirer_valeur("HKCU\\x", "").is_none());
        let t = sauver_et_retirer_tache(r"\Éditeur\Mise à jour").unwrap();
        assert_eq!(t[1], r"schtasks /Delete /TN '\Éditeur\Mise à jour' /F");
        assert!(sauver_et_retirer_tache("sans-barre").is_none());
        let r = mettre_de_cote_raccourci(std::path::Path::new(r"C:\Démarrage\x.lnk")).unwrap();
        assert_eq!(r[0], r#"Move-Item -LiteralPath 'C:\Démarrage\x.lnk' -Destination "$env:USERPROFILE\Desktop""#);
    }

    /// Ce module ne lance rien : ni processus, ni appel à Windows.
    #[test]
    fn ne_lance_rien() {
        let source = include_str!("montrees.rs");
        let source = source.split("#[cfg(test)]").next().unwrap_or_default();
        for interdit in ["Command::", "std::process", "crate::win", "powershell::"] {
            assert!(!source.contains(interdit), "« {interdit} » trouvé");
        }
    }
}
