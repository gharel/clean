//! Catégories des programmes (spec 019) : vidéo, photo, bureautique… pour l'icône de leur vignette.
//!
//! Des règles écrites en données (`catalogue/programmes/categories.toml`, ADR 0004) : des mots cherchés en
//! mots entiers dans le nom, l'éditeur et l'identifiant. Rien n'est deviné ailleurs : un programme
//! qu'aucune règle ne reconnaît est rangé dans « Autre ».

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::demarrage::Entree;
use crate::logiciels::MiseAJour;
use crate::programmes::Programme;

/// Les règles livrées avec Clean.
const REGLES: &str = include_str!("../../../catalogue/programmes/categories.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Categorie {
    Pilote,
    ComposantWindows,
    Jeux,
    Ia,
    Developpement,
    Navigateur,
    Communication,
    Securite,
    StockageEnLigne,
    Video,
    Audio,
    TroisD,
    Photo,
    Bureautique,
    Utilitaire,
    Autre,
}

impl Categorie {
    /// Son nom en clair, comme dans la fenêtre.
    pub fn nom(self) -> &'static str {
        match self {
            Categorie::Pilote => "Pilote et matériel",
            Categorie::ComposantWindows => "Composant de Windows",
            Categorie::Jeux => "Jeux",
            Categorie::Ia => "IA",
            Categorie::Developpement => "Développement",
            Categorie::Navigateur => "Navigateur",
            Categorie::Communication => "Communication",
            Categorie::Securite => "Sécurité",
            Categorie::StockageEnLigne => "Stockage en ligne",
            Categorie::Video => "Vidéo",
            Categorie::Audio => "Musique et son",
            Categorie::TroisD => "3D et plans",
            Categorie::Photo => "Photo et dessin",
            Categorie::Bureautique => "Bureautique",
            Categorie::Utilitaire => "Utilitaire",
            Categorie::Autre => "Autre",
        }
    }
}

/// Une catégorie et ses mots, dans l'ordre du fichier.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Regle {
    pub id: Categorie,
    pub mots: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fichier {
    categorie: Vec<Regle>,
}

/// Lit un fichier de règles.
pub fn lire(texte: &str) -> Result<Vec<Regle>, toml::de::Error> {
    toml::from_str::<Fichier>(texte).map(|f| f.categorie)
}

fn regles() -> &'static [Regle] {
    static REGLES_LUES: OnceLock<Vec<Regle>> = OnceLock::new();
    // Le fichier est vérifié par les tests : une erreur ne peut venir que d'une règle mal écrite,
    // et tout serait alors « Autre », sans rien casser.
    REGLES_LUES.get_or_init(|| lire(REGLES).unwrap_or_default())
}

/// `mot` paraît-il dans `botte` comme un mot entier (ni lettre ni chiffre juste avant ou après) ?
pub(crate) fn contient_mot(botte: &str, mot: &str) -> bool {
    !mot.is_empty()
        && botte.match_indices(mot).any(|(i, _)| {
            let avant = botte[..i].chars().next_back();
            let apres = botte[i + mot.len()..].chars().next();
            !avant.is_some_and(char::is_alphanumeric) && !apres.is_some_and(char::is_alphanumeric)
        })
}

/// La catégorie d'après des textes (nom, éditeur, identifiant), selon les règles données.
pub fn selon(regles: &[Regle], textes: &[&str]) -> Categorie {
    let botte = textes.iter().map(|t| t.to_lowercase()).collect::<Vec<_>>().join(" | ");
    regles.iter().find(|r| r.mots.iter().any(|m| contient_mot(&botte, m))).map_or(Categorie::Autre, |r| r.id)
}

/// La catégorie d'après des textes, selon les règles livrées.
pub fn categorie(textes: &[&str]) -> Categorie {
    selon(regles(), textes)
}

/// Un programme installé : un jeu s'il vient d'un lanceur, sinon d'après son nom, son éditeur et
/// sa clé (nom de la clé du registre ou du paquet du Store).
pub fn du_programme(p: &Programme) -> Categorie {
    if p.lanceur.is_some() {
        return Categorie::Jeux;
    }
    categorie(&[&p.nom, p.editeur.as_deref().unwrap_or(""), &p.id])
}

/// Un logiciel proposé par winget : son nom et son identifiant (`VideoLAN.VLC`).
pub fn de_la_mise_a_jour(m: &MiseAJour) -> Categorie {
    categorie(&[&m.nom, &m.id])
}

/// Une entrée de démarrage : ses noms, son éditeur et le nom du fichier lancé.
pub fn de_l_entree(e: &Entree) -> Categorie {
    let fichier = e.cible.as_deref().and_then(|c| c.file_name()).map(|n| n.to_string_lossy().into_owned());
    categorie(&[&e.nom_affiche, &e.nom, e.editeur.as_deref().unwrap_or(""), fichier.as_deref().unwrap_or("")])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(nom: &str, editeur: &str) -> Categorie {
        categorie(&[nom, editeur])
    }

    #[test]
    fn le_fichier_se_lit_sans_mot_vide_ni_double() {
        let regles = lire(REGLES).unwrap();
        assert_eq!(regles.len(), 15, "une règle par catégorie, sauf « Autre »");
        let mut vus = std::collections::HashSet::new();
        let mut categories = std::collections::HashSet::new();
        for r in &regles {
            assert!(categories.insert(r.id), "catégorie en double : {:?}", r.id);
            assert_ne!(r.id, Categorie::Autre);
            for m in &r.mots {
                assert!(!m.trim().is_empty(), "mot vide dans {:?}", r.id);
                assert_eq!(m, &m.to_lowercase(), "mot pas en minuscules : {m}");
                assert_eq!(m, m.trim(), "espace autour de « {m} »");
                assert!(vus.insert(m.clone()), "mot en double : {m}");
            }
        }
    }

    #[test]
    fn exemples_connus_par_categorie() {
        assert_eq!(c("Realtek High Definition Audio Driver", "Realtek Semiconductor Corp."), Categorie::Pilote);
        assert_eq!(c("NVIDIA App", "NVIDIA Corporation"), Categorie::Pilote);
        assert_eq!(
            c("Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.40.33810", ""),
            Categorie::ComposantWindows
        );
        assert_eq!(c("Microsoft Edge WebView2 Runtime", "Microsoft Corporation"), Categorie::ComposantWindows);
        assert_eq!(c("Mozilla Maintenance Service", "Mozilla"), Categorie::ComposantWindows);
        assert_eq!(c("Steam", "Valve Corporation"), Categorie::Jeux);
        assert_eq!(c("Ollama", ""), Categorie::Ia);
        assert_eq!(c("Notepad++ (64-bit x64)", "Notepad++ Team"), Categorie::Developpement);
        assert_eq!(c("Microsoft Visual Studio Code", "Microsoft Corporation"), Categorie::Developpement);
        assert_eq!(c("Python 3.12.0 (64-bit)", "Python Software Foundation"), Categorie::Developpement);
        assert_eq!(c("Mozilla Firefox (x64 fr)", "Mozilla"), Categorie::Navigateur);
        assert_eq!(c("Microsoft Edge", "Microsoft Corporation"), Categorie::Navigateur);
        assert_eq!(c("Mozilla Thunderbird", "Mozilla"), Categorie::Communication);
        assert_eq!(c("Discord", "Discord Inc."), Categorie::Communication);
        assert_eq!(c("Malwarebytes version 5", "Malwarebytes"), Categorie::Securite);
        assert_eq!(c("Microsoft OneDrive", "Microsoft Corporation"), Categorie::StockageEnLigne);
        assert_eq!(c("VLC media player", "VideoLAN"), Categorie::Video);
        assert_eq!(c("Spotify", "Spotify AB"), Categorie::Audio);
        assert_eq!(c("Blender", "Blender Foundation"), Categorie::TroisD);
        assert_eq!(c("Paint 3D", "Microsoft Corporation"), Categorie::TroisD);
        assert_eq!(c("GIMP 2.10.38", "The GIMP Team"), Categorie::Photo);
        assert_eq!(c("LibreOffice 24.8.3.2", "The Document Foundation"), Categorie::Bureautique);
        assert_eq!(c("Adobe Acrobat (64-bit)", "Adobe"), Categorie::Bureautique);
        assert_eq!(c("7-Zip 24.08 (x64)", "Igor Pavlov"), Categorie::Utilitaire);
        assert_eq!(c("Programme inconnu", "Éditeur inconnu"), Categorie::Autre);
    }

    #[test]
    fn mots_entiers_seulement() {
        // « edge » dans « knowledge », « intel » dans « intellij », « git » dans « digital ».
        assert!(!contient_mot("knowledge base", "edge"));
        assert!(!contient_mot("intellij idea", "intel"));
        assert!(!contient_mot("digital", "git"));
        assert!(contient_mot("intel(r) graphics", "intel"));
        assert!(contient_mot("videolan.vlc", "vlc"));
        assert!(contient_mot("notepad++ (64-bit)", "notepad++"));
        assert!(contient_mot("sécurité windows", "sécurité"));
        assert!(!contient_mot("insécurité", "sécurité"));
        assert!(!contient_mot("x", ""));
        assert_eq!(c("IntelliJ IDEA Community Edition", "JetBrains s.r.o."), Categorie::Developpement);
    }

    #[test]
    fn la_premiere_regle_l_emporte() {
        let regles = lire(
            r#"
            [[categorie]]
            id = "composant-windows"
            mots = ["runtime"]
            [[categorie]]
            id = "navigateur"
            mots = ["edge"]
            "#,
        )
        .unwrap();
        assert_eq!(selon(&regles, &["Edge Runtime"]), Categorie::ComposantWindows);
        assert_eq!(selon(&regles, &["Edge"]), Categorie::Navigateur);
        assert_eq!(selon(&regles, &["Autre chose"]), Categorie::Autre);
        assert!(lire("[[categorie]]\nid = \"inconnue\"\nmots = []").is_err());
    }

    /// Les exemples du faux cœur (`src/api-simulee-entretien.ts`, `CATEGORIES_SIMULEES`) : la
    /// fenêtre d'essai montre ce que le vrai cœur donnerait.
    #[test]
    fn exemples_du_faux_coeur() {
        assert_eq!(categorie(&["Outil de numérisation", "Exemple Matériel", "hklm:Outil ancien"]), Categorie::Pilote);
        assert_eq!(categorie(&["Pilote audio Exemple", "Exemple Audio", "hklm:Pilote audio"]), Categorie::Pilote);
        assert_eq!(categorie(&["Éditeur de code (pour vous)", "Exemple Logiciels"]), Categorie::Developpement);
        assert_eq!(
            categorie(&["Podcasts", "Exemple Studio", "msix:Exemple.Podcasts_1.4.2.0_x64__abc"]),
            Categorie::Audio
        );
        assert_eq!(
            categorie(&["Microsoft Store", "Microsoft Corporation", "msix:Microsoft.WindowsStore"]),
            Categorie::ComposantWindows
        );
        assert_eq!(categorie(&["Clean", "gharel", "hkcu:Clean"]), Categorie::Utilitaire);
        assert_eq!(
            categorie(&["Messagerie", "Messagerie", "Exemple Logiciels", "Update.exe"]),
            Categorie::Communication
        );
        assert_eq!(categorie(&["Notes", "Notes.lnk", "", ""]), Categorie::Bureautique);
        assert_eq!(categorie(&["Ancien outil", "Ancien", "", "ancien.exe"]), Categorie::Utilitaire);
        assert_eq!(
            categorie(&["OneDrive", "OneDrive", "Microsoft Corporation", "OneDrive.exe"]),
            Categorie::StockageEnLigne
        );
        assert_eq!(
            categorie(&["Sécurité Windows", "SecurityHealth", "Microsoft Corporation", ""]),
            Categorie::Securite
        );
        assert_eq!(categorie(&["demarre", "demarre", "", "demarre.cmd"]), Categorie::Autre);
        assert_eq!(
            categorie(&["Mise à jour Exemple", r"\Exemple\MiseAJour", "Exemple Logiciels", ""]),
            Categorie::Autre
        );
    }

    #[test]
    fn identifiants_winget_et_paquets_du_store() {
        assert_eq!(categorie(&["VLC media player", "VideoLAN.VLC"]), Categorie::Video);
        assert_eq!(categorie(&["App Installer", "Microsoft.AppInstaller"]), Categorie::ComposantWindows);
        assert_eq!(
            categorie(&["Programme d'installation", "msix:Microsoft.DesktopAppInstaller"]),
            Categorie::ComposantWindows
        );
        assert_eq!(
            categorie(&["Microsoft Visual C++ 2015-2022", "Microsoft.VCRedist.2015+.x64"]),
            Categorie::ComposantWindows
        );
    }
}
