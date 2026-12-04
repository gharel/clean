//! Icônes des programmes (spec 018, ADR 0008) : d'où les lire, quels fichiers on accepte
//! d'ouvrir, et leur forme pour la fenêtre (PNG en `data:` URL). Les appels à Windows sont dans
//! `win/icone.rs` et `win/paquets.rs` ; ici, des règles testées sans Windows.

use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

/// Taille des icônes, en pixels : nette jusqu'à 200 % pour une vignette de 32 px.
pub const TAILLE: u32 = 64;
/// Clés par demande de la fenêtre ; au-delà, les clés en trop ne rendent rien.
pub const LOT: usize = 64;
/// Plafond d'un fichier `.ico` ouvert pour son icône.
pub const PLAFOND_ICO: u64 = 1024 * 1024;
/// Plafond du logo d'une appli du Store, lu tel quel.
pub const PLAFOND_LOGO: u32 = 256 * 1024;

/// Où lire une icône.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Source {
    /// Une icône dans un fichier local ; un index négatif est un identifiant de ressource.
    Fichier { chemin: PathBuf, index: i32 },
    /// Le logo d'une appli du Store, par le nom complet de son paquet.
    Paquet(String),
}

/// Extensions dont on lit l'icône.
const EXTENSIONS: [&str; 3] = ["exe", "dll", "ico"];

/// Un programme de désinstallation : son icône générique ne dit rien du programme, l'initiale
/// est plus parlante.
fn desinstallateur(chemin: &Path) -> bool {
    let nom = chemin.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let unins = nom
        .strip_prefix("unins")
        .and_then(|r| r.strip_suffix(".exe"))
        .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()));
    unins || nom.starts_with("uninstall") || nom.starts_with("uninst.")
}

/// Lit une valeur `DisplayIcon` : `"C:\x.exe",0`, `C:\x.ico`, `%SystemRoot%\…,-101`.
/// `developper` remplace les variables d'environnement (avant le filtre de chemins).
pub fn depuis_display_icon(valeur: &str, developper: &dyn Fn(&str) -> String) -> Option<Source> {
    let v = valeur.trim();
    let (chemin, index) = match v.rsplit_once(',') {
        Some((c, i)) => match i.trim().parse::<i32>() {
            Ok(n) => (c, n),
            Err(_) => (v, 0),
        },
        None => (v, 0),
    };
    let chemin = chemin.trim().trim_matches('"').trim();
    let chemin = if chemin.contains('%') { developper(chemin) } else { chemin.to_string() };
    let chemin = PathBuf::from(chemin);
    (!chemin.as_os_str().is_empty() && !desinstallateur(&chemin)).then_some(Source::Fichier { chemin, index })
}

/// L'icône d'un exécutable lancé au démarrage, sauf un hôte de Windows (`rundll32`, un
/// interpréteur de scripts…) : sa propre icône serait la même pour dix entrées.
pub fn depuis_executable(chemin: &Path) -> Option<Source> {
    Some(Source::Fichier { chemin: chemin.to_path_buf(), index: 0 })
}

/// Le fichier peut-il être ouvert pour son icône ? Seulement un fichier local : forme `X:\…`
/// exacte (ni `\\serveur`, ni `\\?\`, ni `\\.\`, ni `C:x`), sans `..`, sans flux NTFS ni point ou
/// espace final, d'une extension connue, sur un disque fixe, sans lien ni jonction sur le chemin.
pub fn chemin_permis(chemin: &Path, disque_fixe: &dyn Fn(char) -> bool, lien: &dyn Fn(&Path) -> bool) -> bool {
    let Some(texte) = chemin.to_str() else { return false };
    let o = texte.as_bytes();
    if o.len() < 4 || !o[0].is_ascii_alphabetic() || o[1] != b':' || o[2] != b'\\' {
        return false;
    }
    if texte[2..].contains(':') || texte.contains('/') {
        return false;
    }
    let composants_sains = chemin.components().all(|c| match c {
        Component::Prefix(_) | Component::RootDir => true,
        Component::Normal(n) => {
            let n = n.to_string_lossy();
            !n.ends_with('.') && !n.ends_with(' ')
        }
        Component::CurDir | Component::ParentDir => false,
    });
    let extension = chemin.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    composants_sains
        && EXTENSIONS.contains(&extension.as_str())
        && disque_fixe(o[0] as char)
        && !chemin.ancestors().take_while(|a| a.parent().is_some()).any(lien)
}

/// Le vrai disque : la lettre désigne-t-elle un disque fixe ?
pub fn disque_fixe(lettre: char) -> bool {
    crate::win::icone::disque_fixe(lettre)
}

/// Le vrai disque : ce chemin est-il un lien ou une jonction (ou absent) ?
pub fn est_lien(chemin: &Path) -> bool {
    std::fs::symlink_metadata(chemin).map_or(true, |m| m.file_attributes() & crate::win::ATTR_REPARSE != 0)
}

/// BGRA de Windows vers RGBA. Une icône ancienne a un alpha nul partout : sa transparence vient
/// alors du masque (blanc = transparent).
pub fn rgba(mut bgra: Vec<u8>, masque: Option<&[u8]>) -> Vec<u8> {
    let sans_alpha = bgra.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
    for (i, p) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        p.swap(0, 2);
        if sans_alpha {
            let transparent = masque.and_then(|m| m.get(i * 4)).is_some_and(|&b| b != 0);
            p[3] = if transparent { 0 } else { 255 };
        }
    }
    bgra
}

/// Un PNG RGBA de 8 bits par canal, compressé.
pub fn png(largeur: u32, hauteur: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    if rgba.len() != (largeur as usize) * (hauteur as usize) * 4 {
        return None;
    }
    let mut sortie = Vec::new();
    let mut encodeur = png::Encoder::new(&mut sortie, largeur, hauteur);
    encodeur.set_color(png::ColorType::Rgba);
    encodeur.set_depth(png::BitDepth::Eight);
    encodeur.set_compression(png::Compression::Best);
    let mut ecrivain = encodeur.write_header().ok()?;
    ecrivain.write_image_data(rgba).ok()?;
    ecrivain.finish().ok()?;
    Some(sortie)
}

/// Les octets commencent-ils par la signature PNG ?
pub fn est_png(octets: &[u8]) -> bool {
    octets.starts_with(b"\x89PNG\r\n\x1a\n")
}

/// `data:image/png;base64,…`
pub fn data_url(png: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(22 + png.len().div_ceil(3) * 4);
    s.push_str("data:image/png;base64,");
    for bloc in png.chunks(3) {
        let n = (u32::from(bloc[0]) << 16)
            | (u32::from(bloc.get(1).copied().unwrap_or(0)) << 8)
            | u32::from(bloc.get(2).copied().unwrap_or(0));
        for (k, decalage) in [18, 12, 6, 0].into_iter().enumerate() {
            if k <= bloc.len() {
                s.push(ALPHABET[((n >> decalage) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// Lit l'icône pour de vrai, après le filtre : PNG prêt à envoyer, ou `None`.
pub fn lire(source: &Source) -> Option<Vec<u8>> {
    match source {
        Source::Fichier { chemin, index } => {
            if !chemin_permis(chemin, &disque_fixe, &est_lien) {
                return None;
            }
            let ico = chemin.extension().is_some_and(|e| e.eq_ignore_ascii_case("ico"));
            if ico && std::fs::metadata(chemin).map_or(true, |m| m.len() > PLAFOND_ICO) {
                return None;
            }
            let (l, h, bgra, masque) = crate::win::icone::extraire(chemin, *index, TAILLE)?;
            png(l, h, &rgba(bgra, masque.as_deref()))
        }
        Source::Paquet(nom_complet) => {
            #[allow(clippy::cast_precision_loss)]
            let octets = crate::win::paquets::logo(nom_complet, TAILLE as f32, PLAFOND_LOGO)?;
            est_png(&octets).then_some(octets)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixe(c: char) -> bool {
        c == 'C'
    }
    fn jamais(_: &Path) -> bool {
        false
    }
    fn permis(t: &str) -> bool {
        chemin_permis(Path::new(t), &fixe, &jamais)
    }

    #[test]
    fn display_icon_lu_avec_ou_sans_index_ni_guillemets() {
        let dev = |t: &str| t.replace("%SystemRoot%", r"C:\Windows");
        let f = |c: &str, i| Some(Source::Fichier { chemin: PathBuf::from(c), index: i });
        assert_eq!(depuis_display_icon(r#""C:\Prog\Outil\outil.exe",0"#, &dev), f(r"C:\Prog\Outil\outil.exe", 0));
        assert_eq!(depuis_display_icon(r"C:\Prog\Outil\outil.ico", &dev), f(r"C:\Prog\Outil\outil.ico", 0));
        assert_eq!(
            depuis_display_icon(r"%SystemRoot%\System32\shell32.dll,-101", &dev),
            f(r"C:\Windows\System32\shell32.dll", -101)
        );
        assert_eq!(depuis_display_icon(r"C:\Prog\a,b\outil.exe", &dev), f(r"C:\Prog\a,b\outil.exe", 0));
        assert_eq!(depuis_display_icon("  ", &dev), None);
    }

    #[test]
    fn un_desinstallateur_donne_l_initiale() {
        let dev = |t: &str| t.to_string();
        for v in [r"C:\Prog\Outil\unins000.exe", r"C:\Prog\Outil\Uninstall.exe,0", r"C:\Prog\Outil\uninst.exe"] {
            assert_eq!(depuis_display_icon(v, &dev), None, "{v}");
        }
        assert!(depuis_display_icon(r"C:\Prog\Outil\uninstaller-ui.dll", &dev).is_none());
        assert!(depuis_display_icon(r"C:\Prog\Outil\unicorn.exe", &dev).is_some());
    }

    #[test]
    fn seuls_les_fichiers_locaux_sont_ouverts() {
        assert!(permis(r"C:\Program Files\Outil\outil.exe"));
        assert!(permis(r"C:\Windows\System32\shell32.dll"));
        assert!(permis(r"C:\Prog\outil.ICO"));
        for refuse in [
            r"\\serveur\partage\outil.ico",
            r"\\?\UNC\serveur\partage\outil.exe",
            r"\\?\C:\Prog\outil.exe",
            r"\\.\C:\Prog\outil.exe",
            r"\\?\GLOBALROOT\Device\Mup\serveur\x.exe",
            r"C:outil.exe",
            r"outil.exe",
            r"C:\Prog\..\Windows\outil.exe",
            r"C:\Prog\outil.exe:flux",
            r"C:\Prog\outil.exe.",
            r"C:\Prog.\outil.exe",
            r"C:\Prog\outil.exe ",
            r"C:/Prog/outil.exe",
            r"C:\Prog\outil.lnk",
            r"C:\Prog\outil.png",
            r"C:\Prog\outil",
            r"Z:\Prog\outil.exe",
        ] {
            assert!(!permis(refuse), "{refuse}");
        }
    }

    #[test]
    fn un_lien_sur_le_chemin_est_refuse() {
        let lien = |p: &Path| p == Path::new(r"C:\Prog\Lien");
        assert!(!chemin_permis(Path::new(r"C:\Prog\Lien\outil.exe"), &fixe, &lien));
        assert!(!chemin_permis(Path::new(r"C:\Prog\Lien"), &fixe, &lien));
        assert!(chemin_permis(Path::new(r"C:\Prog\Autre\outil.exe"), &fixe, &lien));
    }

    #[test]
    fn bgra_vers_rgba_et_masque_des_anciennes_icones() {
        // Deux pixels : bleu opaque, rouge à moitié transparent.
        assert_eq!(rgba(vec![255, 0, 0, 255, 0, 0, 255, 128], None), vec![0, 0, 255, 255, 255, 0, 0, 128]);
        // Sans alpha : le masque décide (blanc = transparent).
        let masque = [255, 255, 255, 0, 0, 0, 0, 0];
        assert_eq!(rgba(vec![1, 2, 3, 0, 4, 5, 6, 0], Some(&masque)), vec![3, 2, 1, 0, 6, 5, 4, 255]);
        assert_eq!(rgba(vec![1, 2, 3, 0], None), vec![3, 2, 1, 255]);
    }

    #[test]
    fn png_valide_relu_a_l_identique() {
        let pixels: Vec<u8> = (0..16u32 * 16 * 4).map(|i| (i % 251) as u8).collect();
        let octets = png(16, 16, &pixels).expect("png");
        assert!(est_png(&octets));
        let mut lecteur = png::Decoder::new(octets.as_slice()).read_info().expect("en-tête");
        let mut relu = vec![0; lecteur.output_buffer_size()];
        let info = lecteur.next_frame(&mut relu).expect("image");
        assert_eq!((info.width, info.height, info.color_type), (16, 16, png::ColorType::Rgba));
        assert_eq!(relu, pixels);
        assert!(png(16, 16, &pixels[..10]).is_none());
        assert!(!est_png(b"GIF89a"));
    }

    #[test]
    fn data_url_en_base64() {
        assert_eq!(data_url(b""), "data:image/png;base64,");
        assert_eq!(data_url(b"M"), "data:image/png;base64,TQ==");
        assert_eq!(data_url(b"Ma"), "data:image/png;base64,TWE=");
        assert_eq!(data_url(b"Man"), "data:image/png;base64,TWFu");
        assert_eq!(data_url(&[0xfb, 0xff]), "data:image/png;base64,+/8=");
    }

    /// Lecture seule : le logo que Windows donne pour une appli du Store est un PNG (quand le PC
    /// en a ; l'intégration continue peut n'en avoir aucune).
    #[test]
    fn logo_des_applis_du_store_en_png() {
        let paquets = crate::win::paquets::lister().unwrap_or_default();
        let mut lus = 0;
        for p in paquets.iter().filter(|p| !p.systeme).take(15) {
            if let Some(octets) = lire(&Source::Paquet(p.nom_complet.clone())) {
                assert!(est_png(&octets) && octets.len() <= PLAFOND_LOGO as usize);
                lus += 1;
            }
        }
        eprintln!("logos lus : {lus} sur {}", paquets.iter().filter(|p| !p.systeme).take(15).count());
    }

    /// Lecture seule : l'icône du Bloc-notes, puis 300 lectures sans fuite d'objets GDI.
    #[test]
    fn icone_du_bloc_notes_sans_fuite() {
        let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let source = Source::Fichier { chemin: PathBuf::from(format!(r"{windir}\System32\notepad.exe")), index: 0 };
        let octets = lire(&source).expect("icône du Bloc-notes");
        let mut lecteur = png::Decoder::new(octets.as_slice()).read_info().expect("en-tête");
        let mut pixels = vec![0; lecteur.output_buffer_size()];
        let info = lecteur.next_frame(&mut pixels).expect("image");
        assert_eq!((info.width, info.height), (TAILLE, TAILLE));
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0), "icône vide");
        // Un index qui n'existe pas : rien (S_FALSE n'est pas un succès).
        assert!(
            lire(&Source::Fichier { chemin: PathBuf::from(format!(r"{windir}\System32\notepad.exe")), index: 9999 })
                .is_none()
        );
        let avant = crate::win::icone::objets_gdi();
        for _ in 0..300 {
            let _ = lire(&source);
        }
        assert!(crate::win::icone::objets_gdi() <= avant + 2, "fuite d'objets GDI");
    }
}
