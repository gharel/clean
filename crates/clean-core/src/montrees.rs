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
