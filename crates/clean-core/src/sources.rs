//! Emplacements lus dans les fichiers d'un outil : manifestes d'Ollama, bibliothèques de Steam,
//! d'Epic, de GOG et d'Ubisoft, anciennes versions d'un logiciel, chaînes d'outils de rustup.
//!
//! Tout est en lecture seule. Les jeux ne sont jamais que montrés : ils se désinstallent par leur
//! lanceur (validation du catalogue).

use std::collections::HashMap;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::catalogue::{Emplacement, Environnement, Methode, Regle, Source, developper};
use crate::win;

pub(crate) fn resoudre(source: Source, regle: &Regle, env: Environnement<'_>) -> Vec<Emplacement> {
    let racines = racines(regle, env);
    match source {
        Source::Ollama => racines.first().map(|r| ollama(r)).unwrap_or_default(),
        Source::Steam => racines.iter().flat_map(|r| steam(r)).collect(),
        Source::Epic => racines.iter().flat_map(|r| epic(r)).collect(),
        Source::Gog | Source::Ubisoft => {
            let variable = if source == Source::Gog { "GOG_JEUX" } else { "UBISOFT_JEUX" };
            env(variable).map(|liste| jeux_listes(&liste)).unwrap_or_default()
        }
        Source::AnciennesVersions => racines.iter().flat_map(|r| anciennes_versions(r)).collect(),
        Source::Rustup => racines.first().map(|r| rustup(r)).unwrap_or_default(),
        Source::Wsl | Source::Docker => crate::virtuels::emplacements(source, env),
    }
}

/// Les dossiers réels (ni liens ni jonctions) désignés par les emplacements de la règle, sans doublon.
fn racines(regle: &Regle, env: Environnement<'_>) -> Vec<PathBuf> {
    let mut vus = Vec::new();
    for chemin in regle.emplacements.iter().filter_map(|m| developper(m, env)).filter(|c| c.is_absolute()) {
        let candidats: Vec<PathBuf> = if chemin.to_string_lossy().contains('*') {
            crate::catalogue::etendre(&chemin).into_iter().map(|(c, _)| c).collect()
        } else {
            vec![chemin]
        };
        for chemin in candidats {
            if dossier_reel(&chemin)
                && let Ok(c) = fs::canonicalize(&chemin)
                && !vus.contains(&c)
            {
                vus.push(c);
            }
        }
    }
    vus
}

fn dossier_reel(chemin: &Path) -> bool {
    fs::symlink_metadata(chemin).is_ok_and(|m| m.is_dir() && m.file_attributes() & win::ATTR_REPARSE == 0)
}

fn fichier_reel(chemin: &Path) -> bool {
    fs::symlink_metadata(chemin).is_ok_and(|m| m.is_file() && m.file_attributes() & win::ATTR_REPARSE == 0)
}

fn fichiers_sous(dossier: &Path, profondeur: u32, resultat: &mut Vec<PathBuf>) {
    let Ok(entrees) = fs::read_dir(dossier) else { return };
    for entree in entrees.flatten() {
        let Ok(meta) = entree.metadata() else { continue };
        if meta.file_attributes() & win::ATTR_REPARSE != 0 {
            continue;
        }
        if meta.is_dir() && profondeur > 1 {
            fichiers_sous(&entree.path(), profondeur - 1, resultat);
        } else if meta.is_file() {
            resultat.push(entree.path());
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Ollama
// ---------------------------------------------------------------------------------------------

/// Couches citées par un manifeste d'Ollama, sous leur nom de fichier (`sha256-…`).
pub(crate) fn couches_ollama(texte: &str) -> Option<Vec<String>> {
    let json: serde_json::Value = serde_json::from_str(texte).ok()?;
    let mut couches = Vec::new();
    let config = json.get("config").and_then(|c| c.get("digest")).and_then(|d| d.as_str());
    let calques = json.get("layers")?.as_array()?;
    for digest in config.into_iter().chain(calques.iter().filter_map(|l| l.get("digest")?.as_str())) {
        let nom = digest.replace(':', "-");
        if !nom.starts_with("sha256-") || nom.len() != 71 || !nom[7..].chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        if !couches.contains(&nom) {
            couches.push(nom);
        }
    }
    Some(couches)
}

fn nom_modele(relatif: &Path) -> String {
    let parties: Vec<String> = relatif.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    match parties.as_slice() {
        [registre, espace, modele, etiquette] if registre == "registry.ollama.ai" && espace == "library" => {
            format!("{modele}:{etiquette}")
        }
        [registre, espace, modele, etiquette] if registre == "registry.ollama.ai" => {
            format!("{espace}/{modele}:{etiquette}")
        }
        _ => parties.join("/"),
    }
}

/// Un modèle par emplacement (son manifeste et les couches qu'il est seul à utiliser) ; les couches
/// partagées, montrées à part sans être proposées ; les couches qu'aucun manifeste ne cite.
fn ollama(racine: &Path) -> Vec<Emplacement> {
    let mut manifestes = Vec::new();
    fichiers_sous(&racine.join("manifests"), 5, &mut manifestes);
    manifestes.sort();
    let mut lus: Vec<(PathBuf, Option<Vec<String>>)> = Vec::new();
    let mut usages: HashMap<String, usize> = HashMap::new();
    for manifeste in manifestes {
        let couches = fs::read_to_string(&manifeste).ok().and_then(|t| couches_ollama(&t));
        for couche in couches.iter().flatten() {
            *usages.entry(couche.clone()).or_default() += 1;
        }
        lus.push((manifeste, couches));
    }
    let blobs = racine.join("blobs");
    let mut resultat = Vec::new();
    let mut tout_compris = true;
    for (manifeste, couches) in &lus {
        let relatif = manifeste.strip_prefix(racine.join("manifests")).unwrap_or(manifeste);
        let mut e = Emplacement::simple(racine.to_path_buf(), Methode::Fichiers);
        e.libelle = Some(nom_modele(relatif));
        e.fichiers.push(manifeste.clone());
        match couches {
            Some(couches) => {
                let mut propres: Vec<PathBuf> = couches
                    .iter()
                    .filter(|c| usages.get(*c) == Some(&1))
                    .map(|c| blobs.join(c))
                    .filter(|c| fichier_reel(c))
                    .collect();
                propres.sort();
                propres.dedup();
                e.fichiers.extend(propres);
            }
            None => {
                // Manifeste illisible : on ne sait pas quelles couches il utilise. Il est montré,
                // jamais proposé, et aucune couche n'est dite « sans modèle ».
                e.information = true;
                tout_compris = false;
            }
        }
        resultat.push(e);
    }
    let mut partagees = Vec::new();
    let mut orphelines = Vec::new();
    if let Ok(entrees) = fs::read_dir(&blobs) {
        for entree in entrees.flatten() {
            if !fichier_reel(&entree.path()) {
                continue;
            }
            let nom = entree.file_name().to_string_lossy().into_owned();
            match usages.get(&nom) {
                Some(n) if *n > 1 => partagees.push(entree.path()),
                Some(_) => {}
                None => orphelines.push(entree.path()),
            }
        }
    }
    partagees.sort();
    orphelines.sort();
    if !partagees.is_empty() {
        let mut e = Emplacement::simple(racine.to_path_buf(), Methode::Fichiers);
        e.libelle = Some("Couches partagées par plusieurs modèles".into());
        e.fichiers = partagees;
        e.information = true;
        resultat.push(e);
    }
    if !orphelines.is_empty() && tout_compris {
        let mut e = Emplacement::simple(racine.to_path_buf(), Methode::Fichiers);
        e.libelle = Some("Couches qu’aucun modèle n’utilise".into());
        e.fichiers = orphelines;
        resultat.push(e);
    }
    resultat
}

// ---------------------------------------------------------------------------------------------
// Jeux
// ---------------------------------------------------------------------------------------------

/// Paires « clé » « valeur » d'un fichier VDF de Steam (une par ligne), barres obliques défaites.
pub(crate) fn paires_vdf(texte: &str) -> Vec<(String, String)> {
    let mut paires = Vec::new();
    for ligne in texte.lines() {
        let mut morceaux = Vec::new();
        let mut courant = String::new();
        let mut dedans = false;
        let mut echappe = false;
        for c in ligne.chars() {
            match (dedans, echappe, c) {
                (true, false, '\\') => echappe = true,
                (true, true, _) => {
                    courant.push(c);
                    echappe = false;
                }
                (true, false, '"') => {
                    morceaux.push(std::mem::take(&mut courant));
                    dedans = false;
                }
                (true, false, _) => courant.push(c),
                (false, _, '"') => dedans = true,
                _ => {}
            }
        }
        if let [cle, valeur] = morceaux.as_slice() {
            paires.push((cle.to_lowercase(), valeur.clone()));
        }
    }
    paires
}

fn steam(racine: &Path) -> Vec<Emplacement> {
    let mut bibliotheques = vec![racine.to_path_buf()];
    if let Ok(texte) = fs::read_to_string(racine.join(r"steamapps\libraryfolders.vdf")) {
        for (cle, valeur) in paires_vdf(&texte) {
            let chemin = PathBuf::from(valeur.replace('/', "\\"));
            if cle == "path" && chemin.is_absolute() && !bibliotheques.contains(&chemin) {
                bibliotheques.push(chemin);
            }
        }
    }
    let mut jeux = Vec::new();
    for bibliotheque in bibliotheques {
        let apps = bibliotheque.join("steamapps");
        let Ok(entrees) = fs::read_dir(&apps) else { continue };
        for entree in entrees.flatten() {
            let nom = entree.file_name().to_string_lossy().to_lowercase();
            if !nom.starts_with("appmanifest_") || !nom.ends_with(".acf") {
                continue;
            }
            let Ok(texte) = fs::read_to_string(entree.path()) else { continue };
            let paires: HashMap<String, String> = paires_vdf(&texte).into_iter().collect();
            let (Some(id), Some(dossier)) = (paires.get("appid"), paires.get("installdir")) else { continue };
            let chemin = apps.join("common").join(dossier);
            if !id.chars().all(|c| c.is_ascii_digit()) || dossier.contains(['\\', '/']) || !dossier_reel(&chemin) {
                continue;
            }
            let mut e = Emplacement::simple(chemin, Methode::Dossier);
            e.libelle = Some(paires.get("name").cloned().unwrap_or_else(|| dossier.clone()));
            e.date = paires.get("lastplayed").and_then(|d| d.parse().ok()).filter(|d| *d > 0);
            e.lien = Some(format!("steam://uninstall/{id}"));
            jeux.push(e);
        }
    }
    jeux.sort_by(|a, b| a.libelle.cmp(&b.libelle));
    jeux
}

fn epic(racine: &Path) -> Vec<Emplacement> {
    let mut jeux = Vec::new();
    let Ok(entrees) = fs::read_dir(racine) else { return jeux };
    for entree in entrees.flatten() {
        if !entree.file_name().to_string_lossy().to_lowercase().ends_with(".item") {
            continue;
        }
        let Some(json) =
            fs::read_to_string(entree.path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        else {
            continue;
        };
        let Some(lieu) = json.get("InstallLocation").and_then(|v| v.as_str()) else { continue };
        let chemin = PathBuf::from(lieu.replace('/', "\\"));
        if !chemin.is_absolute() || !dossier_reel(&chemin) {
            continue;
        }
        let mut e = Emplacement::simple(chemin, Methode::Dossier);
        e.libelle = json.get("DisplayName").and_then(|v| v.as_str()).map(str::to_string);
        jeux.push(e);
    }
    jeux.sort_by(|a, b| a.libelle.cmp(&b.libelle));
    jeux
}

/// Jeux donnés comme lignes « nom<TAB>dossier » (GOG et Ubisoft, lus dans le registre).
fn jeux_listes(liste: &str) -> Vec<Emplacement> {
    let mut jeux = Vec::new();
    for ligne in liste.lines() {
        let Some((nom, dossier)) = ligne.split_once('\t') else { continue };
        let chemin = PathBuf::from(dossier.trim().replace('/', "\\"));
        if chemin.is_absolute() && dossier_reel(&chemin) {
            let mut e = Emplacement::simple(chemin, Methode::Dossier);
            e.libelle = Some(nom.trim().to_string());
            jeux.push(e);
        }
    }
    jeux.sort_by(|a, b| a.libelle.cmp(&b.libelle));
    jeux
}

/// Jeux GOG et Ubisoft installés, lus dans le registre de la machine (lecture seule).
pub(crate) fn jeux_du_registre(gog: bool) -> Option<String> {
    let (cle, valeur_nom, valeur_dossier) = if gog {
        (r"SOFTWARE\WOW6432Node\GOG.com\Games", "gameName", "path")
    } else {
        (r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs", "", "InstallDir")
    };
    let mut lignes = Vec::new();
    for sous in win::sous_cles(win::Ruche::Machine, cle) {
        let chemin = format!(r"{cle}\{sous}");
        let Some(dossier) = win::texte_registre(win::Ruche::Machine, &chemin, valeur_dossier) else { continue };
        let nom =
            if valeur_nom.is_empty() { None } else { win::texte_registre(win::Ruche::Machine, &chemin, valeur_nom) };
        let nom = nom.unwrap_or_else(|| {
            Path::new(dossier.trim_end_matches(['\\', '/']))
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| sous.clone())
        });
        lignes.push(format!("{}\t{dossier}", nom.replace(['\t', '\n'], " ")));
    }
    (!lignes.is_empty()).then(|| lignes.join("\n"))
}

// ---------------------------------------------------------------------------------------------
// Anciennes versions, rustup, npm
// ---------------------------------------------------------------------------------------------

/// Découpe « PhpStorm2025.2 » en (« phpstorm », [2025, 2]) et « ms-python.python-2026.1.0-win32-x64 »
/// en (« ms-python.python », [2026, 1, 0]).
pub(crate) fn produit_et_version(nom: &str) -> Option<(String, Vec<u64>)> {
    let mut base = nom;
    for suffixe in ["-win32-x64", "-win32-arm64", "-win32-ia32", "-universal"] {
        if let Some(sans) = base.strip_suffix(suffixe) {
            base = sans;
        }
    }
    let debut = base.char_indices().rev().take_while(|(_, c)| c.is_ascii_digit() || *c == '.').last()?.0;
    let (produit, version) = base.split_at(debut);
    let version = version.trim_start_matches('.');
    let produit = produit.trim_end_matches(['-', '_', ' ', '.']);
    if produit.is_empty() || version.is_empty() {
        return None;
    }
    let numeros: Vec<u64> = version.split('.').filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect();
    (!numeros.is_empty()).then(|| (produit.to_lowercase(), numeros))
}

fn anciennes_versions(racine: &Path) -> Vec<Emplacement> {
    let mut groupes: HashMap<String, Vec<(Vec<u64>, PathBuf, String)>> = HashMap::new();
    let Ok(entrees) = fs::read_dir(racine) else { return Vec::new() };
    for entree in entrees.flatten() {
        if !dossier_reel(&entree.path()) {
            continue;
        }
        let nom = entree.file_name().to_string_lossy().into_owned();
        if let Some((produit, version)) = produit_et_version(&nom) {
            groupes.entry(produit).or_default().push((version, entree.path(), nom));
        }
    }
    let mut anciennes = Vec::new();
    for (_, mut versions) in groupes {
        versions.sort();
        versions.pop();
        for (_, chemin, nom) in versions {
            let mut e = Emplacement::simple(chemin, Methode::Dossier);
            e.libelle = Some(nom);
            anciennes.push(e);
        }
    }
    anciennes.sort_by(|a, b| a.libelle.cmp(&b.libelle));
    anciennes
}

fn rustup(racine: &Path) -> Vec<Emplacement> {
    let reglages: toml::Table =
        fs::read_to_string(racine.join("settings.toml")).ok().and_then(|t| t.parse().ok()).unwrap_or_default();
    let mut gardees: Vec<String> = Vec::new();
    if let Some(defaut) = reglages.get("default_toolchain").and_then(|v| v.as_str()) {
        gardees.push(defaut.to_lowercase());
    }
    if let Some(surcharges) = reglages.get("overrides").and_then(|v| v.as_table()) {
        gardees.extend(surcharges.values().filter_map(|v| v.as_str()).map(str::to_lowercase));
    }
    // Sans chaîne par défaut connue, rien n'est proposé : on ne sait pas laquelle sert.
    if gardees.is_empty() {
        return Vec::new();
    }
    let mut autres = Vec::new();
    let Ok(entrees) = fs::read_dir(racine.join("toolchains")) else { return autres };
    for entree in entrees.flatten() {
        let nom = entree.file_name().to_string_lossy().into_owned();
        let bas = nom.to_lowercase();
        let gardee = gardees.iter().any(|g| bas == *g || bas.starts_with(&format!("{g}-")));
        if !gardee && dossier_reel(&entree.path()) {
            let mut e = Emplacement::simple(entree.path(), Methode::Dossier);
            e.libelle = Some(nom);
            autres.push(e);
        }
    }
    autres.sort_by(|a, b| a.libelle.cmp(&b.libelle));
    autres
}

/// Le cache réglé dans un `.npmrc` (`cache=…`), s'il y en a un.
pub(crate) fn cache_npmrc(texte: &str) -> Option<String> {
    texte.lines().find_map(|ligne| {
        let ligne = ligne.trim();
        let (cle, valeur) = ligne.split_once('=')?;
        (cle.trim() == "cache").then(|| valeur.trim().trim_matches(['"', '\'']).to_string()).filter(|v| !v.is_empty())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_des_logiciels() {
        assert_eq!(produit_et_version("PhpStorm2025.2"), Some(("phpstorm".into(), vec![2025, 2])));
        assert_eq!(
            produit_et_version("ms-python.python-2026.1.0-win32-x64"),
            Some(("ms-python.python".into(), vec![2026, 1, 0]))
        );
        assert_eq!(produit_et_version("Toolbox"), None);
        assert_eq!(produit_et_version("2026"), None);
    }

    #[test]
    fn vdf_et_npmrc() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}";
        assert_eq!(paires_vdf(vdf), vec![("path".to_string(), r"D:\SteamLibrary".to_string())]);
        assert_eq!(cache_npmrc("; commentaire\nprefix=x\ncache = \"D:\\npm\"\n"), Some(r"D:\npm".into()));
        assert_eq!(cache_npmrc("prefix=x"), None);
    }

    #[test]
    fn manifestes_ollama() {
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        let texte = format!(r#"{{"config":{{"digest":"sha256:{a}"}},"layers":[{{"digest":"sha256:{b}"}}]}}"#);
        assert_eq!(couches_ollama(&texte), Some(vec![format!("sha256-{a}"), format!("sha256-{b}")]));
        assert_eq!(couches_ollama(r#"{"layers":[{"digest":"sha256:..\\..\\x"}]}"#), None, "nom de couche piégé");
        assert_eq!(couches_ollama("pas du json"), None);
    }
}
