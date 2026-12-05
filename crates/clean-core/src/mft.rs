//! Scan rapide (spec 006) : lecture de la table des fichiers de NTFS (MFT).
//!
//! L'analyseur travaille sur des tranches d'octets, en Rust sûr : corrections de secteur,
//! attributs, listes de plages. Un enregistrement libre est ignoré ; un enregistrement invalide
//! est ignoré et compté, jamais de panique ni d'indice hors bornes. Les seuls appels Windows
//! (ouvrir le volume **en lecture seule**, lire des octets) sont dans `win::volume`.
//!
//! L'arbre produit est le même que celui du parcours standard (`disque`) : taille sur le disque
//! (taille allouée de tous les flux `$DATA`, ou taille compressée), lien physique compté une
//! fois, points d'analyse montrés sans être suivis, fichiers en ligne seulement à zéro. Les
//! métadonnées de NTFS (`$MFT`, `$LogFile`…) forment une entrée « Métadonnées de NTFS », marquées
//! [`disque::SYSTEME`]. Un flux aux plages creuses sans drapeau « creux » (`$BadClus:$Bad`, dont la
//! taille allouée est celle du volume entier) ne compte que ses plages réelles (spec 025).
//!
//! Les enregistrements d'extension (fichiers aux attributs trop nombreux pour un seul
//! enregistrement, décrits par une `$ATTRIBUTE_LIST`) portent la référence de leur enregistrement
//! de base : leurs noms et leurs flux lui sont rattachés, dans n'importe quel ordre de lecture.

use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Instant;

use crate::disque::{
    self, Arbre, Batisseur, Compteurs, EN_LIGNE, ErreurDisque, Genre, LIEN_PHYSIQUE, Noms, Progression,
};
use crate::win;

const SIGNATURE: &[u8; 4] = b"FILE";
/// Les corrections de secteur portent toujours sur des tranches de 512 octets.
const PAS_SECTEUR: usize = 512;
const FIN_ATTRIBUTS: u32 = 0xFFFF_FFFF;

const A_INFORMATION: u32 = 0x10;
const A_LISTE: u32 = 0x20;
const A_NOM: u32 = 0x30;
const A_DONNEES: u32 = 0x80;
const A_REPARSE: u32 = 0xC0;

const ESPACE_DOS: u8 = 2;
const DRAPEAU_COMPRESSE: u16 = 0x00FF;
const DRAPEAU_CREUX: u16 = 0x8000;

/// Enregistrement de la racine du volume ; ceux d'avant 16 sont les métadonnées de NTFS.
pub(crate) const RACINE: u32 = 5;
const METADONNEES: u32 = 16;
/// Nom de l'entrée qui regroupe les métadonnées.
pub const SYSTEME_DE_FICHIERS: &str = "Métadonnées de NTFS";

const TAG_LIEN_SYMBOLIQUE: u32 = 0xA000_000C;
const TAG_JONCTION: u32 = 0xA000_0003;
const ATTR_REPARSE: u32 = 0x400;
const ATTR_EN_LIGNE: u32 = 0x1000 | 0x4_0000 | 0x40_0000;
const FILETIME_1970: u64 = 116_444_736_000_000_000;

fn u16le(b: &[u8], o: usize) -> Option<u16> {
    let s = b.get(o..o.checked_add(2)?)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn u32le(b: &[u8], o: usize) -> Option<u32> {
    let s = b.get(o..o.checked_add(4)?)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn u64le(b: &[u8], o: usize) -> Option<u64> {
    let s = b.get(o..o.checked_add(8)?)?;
    let mut t = [0u8; 8];
    t.copy_from_slice(s);
    Some(u64::from_le_bytes(t))
}

/// Pourquoi un enregistrement est ignoré.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rejet {
    Signature,
    Correction,
    Structure,
}

/// Applique les corrections de secteur (« fixups ») : la fin de chaque tranche de 512 octets
/// porte un numéro de séquence, remplacé par sa vraie valeur. Un enregistrement déchiré (écriture
/// interrompue) ou mal formé est refusé.
pub(crate) fn corriger(enreg: &mut [u8]) -> Result<(), Rejet> {
    if enreg.get(0..4) != Some(SIGNATURE.as_slice()) {
        return Err(Rejet::Signature);
    }
    let (Some(position), Some(nombre)) = (u16le(enreg, 4), u16le(enreg, 6)) else {
        return Err(Rejet::Structure);
    };
    let (position, nombre) = (usize::from(position), usize::from(nombre));
    if nombre < 2 || (nombre - 1) * PAS_SECTEUR > enreg.len() || position + 2 * nombre > enreg.len() {
        return Err(Rejet::Correction);
    }
    let sequence = u16le(enreg, position).ok_or(Rejet::Correction)?;
    for i in 1..nombre {
        let fin = i * PAS_SECTEUR - 2;
        if u16le(enreg, fin) != Some(sequence) {
            return Err(Rejet::Correction);
        }
        let vraie = u16le(enreg, position + 2 * i).ok_or(Rejet::Correction)?;
        let Some(cible) = enreg.get_mut(fin..fin + 2) else { return Err(Rejet::Correction) };
        cible.copy_from_slice(&vraie.to_le_bytes());
    }
    Ok(())
}

/// Ce qu'on retient d'un enregistrement (réutilisé d'un enregistrement à l'autre).
#[derive(Debug, Default)]
pub(crate) struct Analyse {
    pub en_usage: bool,
    /// Enregistrement d'extension : numéro de l'enregistrement de base.
    pub base: Option<u32>,
    pub dossier: bool,
    /// Attributs de fichier et date d'écriture (`$STANDARD_INFORMATION`).
    pub attributs: Option<u32>,
    pub modifie: Option<u64>,
    /// Taille sur le disque de ses flux `$DATA` vus ici.
    pub taille: u64,
    pub reparse: Option<u32>,
    /// Noms (hors noms courts DOS) : dossier parent et place du nom dans `texte`.
    pub noms: Vec<(u32, Range<usize>)>,
    pub texte: String,
}

impl Analyse {
    fn vider(&mut self) {
        self.en_usage = false;
        self.base = None;
        self.dossier = false;
        self.attributs = None;
        self.modifie = None;
        self.taille = 0;
        self.reparse = None;
        self.noms.clear();
        self.texte.clear();
    }

    pub(crate) fn nom(&self, i: usize) -> &str {
        self.noms.get(i).and_then(|(_, r)| self.texte.get(r.clone())).unwrap_or("")
    }
}

/// Un attribut lu dans un enregistrement.
struct Attribut<'a> {
    genre: u32,
    octets: &'a [u8],
    non_resident: bool,
    nomme: bool,
    drapeaux: u16,
}

impl<'a> Attribut<'a> {
    /// Valeur d'un attribut résident.
    fn valeur(&self) -> Option<&'a [u8]> {
        let longueur = u32le(self.octets, 0x10)? as usize;
        let position = usize::from(u16le(self.octets, 0x14)?);
        self.octets.get(position..position.checked_add(longueur)?)
    }
}

/// Taille allouée d'un flux non résident sans drapeau « creux », moins ses plages creuses :
/// `$BadClus:$Bad` déclare la taille du volume mais n'a qu'une plage creuse (0 octet réel).
fn allouee_hors_creux(attr: &Attribut<'_>) -> Result<u64, Rejet> {
    let allouee = u64le(attr.octets, 0x28).ok_or(Rejet::Structure)?;
    let debut = usize::from(u16le(attr.octets, 0x20).ok_or(Rejet::Structure)?);
    let Some(plages) = attr.octets.get(debut..).and_then(decoder_plages) else { return Ok(allouee) };
    let total: u128 = plages.iter().map(|p| u128::from(p.longueur)).sum();
    let creux: u128 = plages.iter().filter(|p| p.lcn.is_none()).map(|p| u128::from(p.longueur)).sum();
    if creux == 0 || total == 0 {
        return Ok(allouee);
    }
    let reel = u128::from(allouee) * (total - creux.min(total)) / total;
    Ok(u64::try_from(reel).unwrap_or(allouee))
}

/// Parcourt les attributs d'un enregistrement corrigé, en vérifiant chaque borne.
fn attributs(enreg: &[u8]) -> Result<Vec<Attribut<'_>>, Rejet> {
    let premier = usize::from(u16le(enreg, 0x14).ok_or(Rejet::Structure)?);
    let utilise = (u32le(enreg, 0x18).ok_or(Rejet::Structure)? as usize).min(enreg.len());
    let mut liste = Vec::new();
    let mut position = premier;
    loop {
        let genre = u32le(enreg, position).ok_or(Rejet::Structure)?;
        if genre == FIN_ATTRIBUTS {
            break;
        }
        let longueur = u32le(enreg, position + 4).ok_or(Rejet::Structure)? as usize;
        if longueur < 0x18 || position + longueur > utilise {
            return Err(Rejet::Structure);
        }
        let octets = &enreg[position..position + longueur];
        liste.push(Attribut {
            genre,
            octets,
            non_resident: octets[8] != 0,
            nomme: octets[9] != 0,
            drapeaux: u16le(octets, 0x0C).ok_or(Rejet::Structure)?,
        });
        position += longueur;
    }
    Ok(liste)
}

/// Analyse un enregistrement déjà corrigé.
pub(crate) fn analyser(enreg: &[u8], a: &mut Analyse) -> Result<(), Rejet> {
    a.vider();
    let drapeaux = u16le(enreg, 0x16).ok_or(Rejet::Structure)?;
    a.en_usage = drapeaux & 1 != 0;
    if !a.en_usage {
        return Ok(());
    }
    a.dossier = drapeaux & 2 != 0;
    let base = u64le(enreg, 0x20).ok_or(Rejet::Structure)? & 0xFFFF_FFFF_FFFF;
    if base != 0 {
        a.base = Some(u32::try_from(base).map_err(|_| Rejet::Structure)?);
    }
    for attr in attributs(enreg)? {
        match attr.genre {
            A_INFORMATION if !attr.non_resident => {
                let v = attr.valeur().ok_or(Rejet::Structure)?;
                a.modifie = u64le(v, 0x08);
                a.attributs = u32le(v, 0x20);
            }
            A_NOM if !attr.non_resident => {
                let v = attr.valeur().ok_or(Rejet::Structure)?;
                let parent = u64le(v, 0).ok_or(Rejet::Structure)? & 0xFFFF_FFFF_FFFF;
                let longueur = usize::from(*v.get(0x40).ok_or(Rejet::Structure)?);
                let espace = *v.get(0x41).ok_or(Rejet::Structure)?;
                let octets = v.get(0x42..0x42 + 2 * longueur).ok_or(Rejet::Structure)?;
                if espace == ESPACE_DOS {
                    continue;
                }
                let parent = u32::try_from(parent).map_err(|_| Rejet::Structure)?;
                let debut = a.texte.len();
                let unites = octets.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c));
                a.texte.extend(char::decode_utf16(unites).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)));
                a.noms.push((parent, debut..a.texte.len()));
            }
            A_DONNEES => {
                let taille = if attr.non_resident {
                    // Les tailles ne sont valables que dans le premier morceau (VCN 0) de l'attribut.
                    if u64le(attr.octets, 0x10).ok_or(Rejet::Structure)? != 0 {
                        0
                    } else if attr.drapeaux & (DRAPEAU_COMPRESSE | DRAPEAU_CREUX) != 0 {
                        u64le(attr.octets, 0x40).ok_or(Rejet::Structure)?
                    } else {
                        allouee_hors_creux(&attr)?
                    }
                } else {
                    // Résident : dans l'enregistrement lui-même, arrondi à 8 octets comme le dit
                    // la liste du dossier.
                    let longueur = u64::from(u32le(attr.octets, 0x10).ok_or(Rejet::Structure)?);
                    longueur.div_ceil(8) * 8
                };
                a.taille = a.taille.saturating_add(taille);
            }
            A_REPARSE if !attr.non_resident => {
                a.reparse = attr.valeur().and_then(|v| u32le(v, 0));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Une plage de clusters d'un flux non résident : `lcn` absent pour une plage creuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Plage {
    pub lcn: Option<u64>,
    pub longueur: u64,
}

fn entier(octets: &[u8], signe: bool) -> i64 {
    let mut v: i64 = 0;
    for (k, &b) in octets.iter().enumerate() {
        v |= i64::from(b) << (8 * k);
    }
    if signe && octets.len() < 8 && octets.last().is_some_and(|&b| b & 0x80 != 0) {
        v |= -1i64 << (8 * octets.len());
    }
    v
}

/// Décode une liste de plages (« data runs ») ; `None` si elle est mal formée.
pub(crate) fn decoder_plages(octets: &[u8]) -> Option<Vec<Plage>> {
    let mut plages = Vec::new();
    let mut i = 0usize;
    let mut lcn: i64 = 0;
    while let Some(&tete) = octets.get(i) {
        if tete == 0 {
            break;
        }
        let (tl, td) = (usize::from(tete & 0x0F), usize::from(tete >> 4));
        if tl == 0 || tl > 8 || td > 8 {
            return None;
        }
        let longueur = entier(octets.get(i + 1..i + 1 + tl)?, false) as u64;
        if td == 0 {
            plages.push(Plage { lcn: None, longueur });
        } else {
            lcn = lcn.checked_add(entier(octets.get(i + 1 + tl..i + 1 + tl + td)?, true))?;
            plages.push(Plage { lcn: Some(u64::try_from(lcn).ok()?), longueur });
        }
        i += 1 + tl + td;
        if plages.len() > 1 << 20 {
            return None;
        }
    }
    Some(plages)
}

/// Plages du flux `$DATA` sans nom d'un enregistrement corrigé, avec le VCN de départ de chaque
/// morceau.
pub(crate) fn morceaux_donnees(enreg: &[u8]) -> Result<Vec<(u64, Vec<Plage>)>, Rejet> {
    let mut morceaux = Vec::new();
    for attr in attributs(enreg)? {
        if attr.genre == A_DONNEES && attr.non_resident && !attr.nomme {
            let debut = u64le(attr.octets, 0x10).ok_or(Rejet::Structure)?;
            let position = usize::from(u16le(attr.octets, 0x20).ok_or(Rejet::Structure)?);
            let plages =
                decoder_plages(attr.octets.get(position..).ok_or(Rejet::Structure)?).ok_or(Rejet::Structure)?;
            morceaux.push((debut, plages));
        }
    }
    Ok(morceaux)
}

/// La liste d'attributs (`$ATTRIBUTE_LIST`) d'un enregistrement corrigé : sa valeur quand elle
/// est résidente, sinon ses plages sur le disque et sa taille réelle (MFT très fragmentée).
pub(crate) enum ListeAttributs<'a> {
    Residente(&'a [u8]),
    NonResidente { plages: Vec<Plage>, taille: u64 },
}

pub(crate) fn liste_attributs(enreg: &[u8]) -> Result<Option<ListeAttributs<'_>>, Rejet> {
    for attr in attributs(enreg)? {
        if attr.genre != A_LISTE {
            continue;
        }
        if !attr.non_resident {
            return Ok(Some(ListeAttributs::Residente(attr.valeur().ok_or(Rejet::Structure)?)));
        }
        let position = usize::from(u16le(attr.octets, 0x20).ok_or(Rejet::Structure)?);
        let plages = decoder_plages(attr.octets.get(position..).ok_or(Rejet::Structure)?).ok_or(Rejet::Structure)?;
        let taille = u64le(attr.octets, 0x30).ok_or(Rejet::Structure)?;
        return Ok(Some(ListeAttributs::NonResidente { plages, taille }));
    }
    Ok(None)
}

/// Enregistrements d'extension qui portent un morceau du flux `$DATA` sans nom, d'après le
/// contenu d'une liste d'attributs.
pub(crate) fn extensions_depuis(v: &[u8], numero: u32) -> Result<Vec<u32>, Rejet> {
    let mut liste = Vec::new();
    let mut position = 0usize;
    while position + 0x1A <= v.len() {
        let genre = u32le(v, position).ok_or(Rejet::Structure)?;
        let longueur = usize::from(u16le(v, position + 4).ok_or(Rejet::Structure)?);
        let nom = v[position + 6];
        let reference = u64le(v, position + 0x10).ok_or(Rejet::Structure)? & 0xFFFF_FFFF_FFFF;
        if longueur < 0x1A {
            return Err(Rejet::Structure);
        }
        let reference = u32::try_from(reference).map_err(|_| Rejet::Structure)?;
        if genre == A_DONNEES && nom == 0 && reference != numero && !liste.contains(&reference) {
            liste.push(reference);
        }
        position += longueur;
    }
    Ok(liste)
}

/// Comme [`extensions_depuis`], pour la liste résidente d'un enregistrement (tests).
#[cfg(test)]
pub(crate) fn extensions_donnees(enreg: &[u8], numero: u32) -> Result<Vec<u32>, Rejet> {
    match liste_attributs(enreg)? {
        None => Ok(Vec::new()),
        Some(ListeAttributs::Residente(v)) => extensions_depuis(v, numero),
        Some(ListeAttributs::NonResidente { .. }) => Err(Rejet::Structure),
    }
}

/// Alignement des tampons de lecture : la lecture directe d'un volume exige des adresses
/// alignées sur son secteur physique (4 Kio au plus sur les disques actuels).
const ALIGNEMENT: usize = 4096;

/// Un tampon dont la partie utile commence à une adresse alignée sur [`ALIGNEMENT`] (code sûr :
/// le décalage vient de `align_offset`).
#[derive(Default)]
struct Tampon {
    octets: Vec<u8>,
    debut: usize,
    longueur: usize,
}

impl Tampon {
    fn preparer(&mut self, longueur: usize) -> &mut [u8] {
        if self.octets.len() < longueur + ALIGNEMENT {
            self.octets.resize(longueur + ALIGNEMENT, 0);
        }
        self.debut = self.octets.as_ptr().align_offset(ALIGNEMENT).min(ALIGNEMENT);
        self.longueur = longueur;
        &mut self.octets[self.debut..self.debut + longueur]
    }

    fn utile(&self) -> &[u8] {
        &self.octets[self.debut..self.debut + self.longueur]
    }

    fn utile_mut(&mut self) -> &mut [u8] {
        &mut self.octets[self.debut..self.debut + self.longueur]
    }
}

/// Tailles de lecture essayées : une lecture refusée est refaite en morceaux plus petits
/// (certains pilotes refusent les grandes lectures directes).
const PAS_LECTURE: [usize; 3] = [8 << 20, 1 << 20, 64 << 10];

/// Remplit tout `tampon` à partir de l'octet `octet`. Une lecture refusée est refaite en
/// morceaux plus petits ; une lecture incomplète est poursuivie.
fn lire_tout(
    lire: &mut dyn FnMut(u64, &mut [u8]) -> std::io::Result<usize>,
    octet: u64,
    tampon: &mut [u8],
    secteur: usize,
) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    let mut fait = 0usize;
    let mut pas = 0usize;
    while fait < tampon.len() {
        let morceau = PAS_LECTURE[pas].min(tampon.len() - fait);
        let position = octet + fait as u64;
        match lire(position, &mut tampon[fait..fait + morceau]) {
            Ok(0) => return Err(Error::new(ErrorKind::UnexpectedEof, format!("rien de lu à l’octet {position}"))),
            Ok(lus) if lus < morceau && lus % secteur.max(1) != 0 => {
                return Err(Error::new(
                    ErrorKind::InvalidData,
                    format!("{lus} octets lus à l’octet {position}, hors secteur"),
                ));
            }
            Ok(lus) => fait += lus.min(morceau),
            Err(e) => match PAS_LECTURE.iter().position(|&p| p < morceau) {
                Some(i) => pas = i,
                None => return Err(e),
            },
        }
    }
    Ok(())
}

/// [`lire_tout`] sur un volume ouvert.
fn lire_volume_tout(vol: &win::volume::Volume, octet: u64, tampon: &mut [u8], secteur: usize) -> std::io::Result<()> {
    lire_tout(&mut |o, t| win::volume::lire(vol, o, t), octet, tampon, secteur)
}

/// Ce qu'on garde d'un enregistrement de base : 16 octets.
#[derive(Debug, Default, Clone, Copy)]
struct Info {
    taille: u64,
    modifie: u32,
    bits: u32,
}

const I_USAGE: u32 = 1 << 31;
const I_DOSSIER: u32 = 1 << 30;
const I_LIEN: u32 = 1 << 29;
const I_ATTRIBUTS: u32 = 0x00FF_FFFF;

/// Un nom d'un fichier dans un dossier (un fichier à liens physiques en a plusieurs).
#[derive(Debug, Clone, Copy)]
struct Lien {
    enreg: u32,
    parent: u32,
    nom: u32,
    long: u16,
}

/// Construit l'arbre à partir des enregistrements, lus dans n'importe quel ordre.
pub(crate) struct Construction {
    infos: Vec<Info>,
    liens: Vec<Lien>,
    noms: Noms,
    analyse: Analyse,
    pub rejetes: u64,
    pub fichiers: u64,
}

impl Construction {
    pub(crate) fn nouvelle(enregistrements: usize) -> Self {
        Construction {
            infos: vec![Info::default(); enregistrements],
            liens: Vec::with_capacity(enregistrements),
            noms: Noms::default(),
            analyse: Analyse::default(),
            rejetes: 0,
            fichiers: 0,
        }
    }

    /// Ajoute un enregistrement brut (corrigé ici, en place).
    pub(crate) fn ajouter(&mut self, numero: u32, enreg: &mut [u8]) {
        if (numero as usize) >= self.infos.len() || enreg.get(0..4).is_none_or(|s| s == [0u8; 4]) {
            return;
        }
        if corriger(enreg).is_err() {
            self.rejetes += 1;
            return;
        }
        let mut a = std::mem::take(&mut self.analyse);
        match analyser(enreg, &mut a) {
            Err(_) => self.rejetes += 1,
            Ok(()) if a.en_usage => self.retenir(numero, &a),
            Ok(()) => {}
        }
        self.analyse = a;
    }

    fn retenir(&mut self, numero: u32, a: &Analyse) {
        let cible = a.base.unwrap_or(numero);
        let Some(info) = self.infos.get_mut(cible as usize) else {
            self.rejetes += 1;
            return;
        };
        info.taille = info.taille.saturating_add(a.taille);
        if a.reparse == Some(TAG_LIEN_SYMBOLIQUE) || a.reparse == Some(TAG_JONCTION) {
            info.bits |= I_LIEN;
        }
        if a.base.is_none() {
            info.bits |= I_USAGE;
            if a.dossier {
                info.bits |= I_DOSSIER;
            } else {
                self.fichiers += 1;
            }
            if let Some(attributs) = a.attributs {
                info.bits |= attributs & I_ATTRIBUTS;
            }
            if let Some(m) = a.modifie {
                info.modifie = (m.saturating_sub(FILETIME_1970) / 10_000_000).min(u64::from(u32::MAX)) as u32;
            }
        }
        for i in 0..a.noms.len() {
            let (parent, _) = a.noms[i];
            let (nom, long) = self.noms.ranger(a.nom(i));
            self.liens.push(Lien { enreg: cible, parent, nom, long });
        }
    }

    /// Range les noms par dossier parent et bâtit l'arbre en largeur depuis la racine : les
    /// enfants d'un dossier sont contigus et après lui. Chaque dossier n'est déplié qu'une fois.
    pub(crate) fn finir(self, racine: PathBuf, duree_ms: u64) -> Arbre {
        let Construction { infos, liens, noms, rejetes, .. } = self;
        let n = infos.len();
        let info = |enreg: u32| infos.get(enreg as usize).copied().unwrap_or_default();
        let valide = |l: &Lien| {
            let parent = info(l.parent);
            l.parent != l.enreg
                && info(l.enreg).bits & I_USAGE != 0
                && parent.bits & (I_USAGE | I_DOSSIER) == (I_USAGE | I_DOSSIER)
        };
        // Tri par dossier parent (tri par comptage) : `fin[p]` devient la fin de la plage de p.
        let mut fin = vec![0u32; n];
        for l in &liens {
            if valide(l) {
                fin[l.parent as usize] += 1;
            }
        }
        let mut cumul = 0u32;
        for c in fin.iter_mut() {
            let v = *c;
            *c = cumul;
            cumul += v;
        }
        let mut ordre = vec![0u32; cumul as usize];
        for (k, l) in liens.iter().enumerate() {
            if valide(l) {
                let p = l.parent as usize;
                ordre[fin[p] as usize] = k as u32;
                fin[p] += 1;
            }
        }
        let plage = |p: u32| -> Range<usize> {
            let p = p as usize;
            let debut = if p == 0 { 0 } else { fin.get(p - 1).copied().unwrap_or(0) as usize };
            debut..fin.get(p).copied().unwrap_or(0) as usize
        };

        let mut noms = noms;
        let systeme = noms.ranger(SYSTEME_DE_FICHIERS);
        let mut b = Batisseur::nouveau(noms, info(RACINE).modifie);
        let mut enreg_de: Vec<u32> = vec![RACINE];
        // Nœuds sous « Métadonnées de NTFS » (y compris `$Extend\$UsnJrnl`) : marqués SYSTEME.
        let mut interne: Vec<bool> = vec![false];
        let mut deplie = vec![0u64; n.div_ceil(64)];
        let mut compte = vec![0u64; n.div_ceil(64)];
        let bit = |v: &mut Vec<u64>, i: u32| -> bool {
            let (mot, masque) = ((i / 64) as usize, 1u64 << (i % 64));
            let deja = v.get(mot).is_some_and(|m| m & masque != 0);
            if let Some(m) = v.get_mut(mot) {
                *m |= masque;
            }
            deja
        };
        let mut c = Compteurs { dossiers: 1, complet: true, rapide: true, rejetes, duree_ms, ..Default::default() };
        const SYNTHESE: u32 = u32::MAX;
        let mut i = 0u32;
        while i < b.len() {
            let enreg = enreg_de[i as usize];
            let parent_interne = enreg == SYNTHESE || interne.get(i as usize).copied().unwrap_or(false);
            let source = if enreg == SYNTHESE { RACINE } else { enreg };
            let depliable = b.genre(i) == Some(Genre::Dossier) && (enreg == SYNTHESE || !bit(&mut deplie, enreg));
            if depliable {
                let premier = b.len();
                for k in plage(source) {
                    let l = liens[ordre[k] as usize];
                    // Sous la racine : les métadonnées vont dans « Système de fichiers », et seulement là.
                    let meta = l.enreg < METADONNEES;
                    if source == RACINE && meta != (enreg == SYNTHESE) {
                        continue;
                    }
                    let fiche = info(l.enreg);
                    let genre = genre_de(fiche);
                    let (mut taille, mut drapeaux) = (0u64, if parent_interne { disque::SYSTEME } else { 0 });
                    match genre {
                        Genre::Dossier => c.dossiers += 1,
                        Genre::Lien => c.liens += 1,
                        Genre::Fichier => {
                            c.fichiers += 1;
                            if fiche.bits & ATTR_EN_LIGNE != 0 {
                                drapeaux |= EN_LIGNE;
                                c.en_ligne += 1;
                            } else if fiche.taille > 0 && bit(&mut compte, l.enreg) {
                                drapeaux |= LIEN_PHYSIQUE;
                            } else {
                                taille = fiche.taille;
                            }
                        }
                    }
                    b.pousser(i, (l.nom, l.long), genre, taille, fiche.modifie, drapeaux);
                    enreg_de.push(l.enreg);
                    interne.push(parent_interne);
                }
                if enreg == RACINE && i == 0 {
                    b.pousser(i, systeme, Genre::Dossier, 0, 0, 0);
                    enreg_de.push(SYNTHESE);
                    interne.push(false);
                    c.dossiers += 1;
                }
                let nombre = b.len() - premier;
                b.fixer_enfants(i, premier, nombre);
            }
            i += 1;
        }
        b.finir(racine, c)
    }
}

/// Le genre d'un enregistrement : un dossier qui est un point d'analyse (jonction, dossier
/// synchronisé…) n'est jamais suivi, comme dans le parcours standard.
fn genre_de(i: Info) -> Genre {
    if i.bits & I_DOSSIER != 0 {
        if i.bits & ATTR_REPARSE != 0 { Genre::Lien } else { Genre::Dossier }
    } else if i.bits & I_LIEN != 0 {
        Genre::Lien
    } else {
        Genre::Fichier
    }
}

/// Lit la MFT d'un volume NTFS (« C: ») et construit son arbre. Demande les droits
/// administrateur ; n'ouvre le volume qu'en lecture.
pub fn scanner_volume(volume: &str, progression: &Progression) -> Result<Arbre, ErreurDisque> {
    scanner_volume_sans(volume, progression, &[])
}

/// Comme [`scanner_volume`], puis retire les dossiers `exclus` de l'arbre ([`Arbre::exclure`]).
pub fn scanner_volume_sans(volume: &str, progression: &Progression, exclus: &[PathBuf]) -> Result<Arbre, ErreurDisque> {
    let mut arbre = lire_volume(volume, progression)?;
    arbre.exclure(exclus);
    Ok(arbre)
}

fn lire_volume(volume: &str, progression: &Progression) -> Result<Arbre, ErreurDisque> {
    let debut = Instant::now();
    let racine = disque::verifier_volume(volume)?;
    if !win::systeme_ntfs(&racine) {
        return Err(ErreurDisque::Refuse(format!("{racine} n’est pas en NTFS : le scan rapide ne lit que NTFS")));
    }
    let lettre = racine.chars().next().unwrap_or('C');
    let vol = win::volume::ouvrir(lettre).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            ErreurDisque::Refuse("le scan rapide demande les droits administrateur".into())
        } else {
            ErreurDisque::Illisible(racine.clone(), e)
        }
    })?;
    let illisible = |e: std::io::Error| ErreurDisque::Illisible(racine.clone(), e);
    let geo = win::volume::geometrie(&vol).map_err(illisible)?;
    let taille_enreg = geo.octets_par_enregistrement;
    let cluster = geo.octets_par_cluster;
    if !(512..=65536).contains(&taille_enreg)
        || !taille_enreg.is_power_of_two()
        || !(512..=(1 << 21)).contains(&cluster)
        || !cluster.is_power_of_two()
    {
        return Err(ErreurDisque::Refuse(format!("géométrie NTFS inattendue sur {racine}")));
    }
    let structure =
        |quoi: &str| ErreurDisque::Refuse(format!("{quoi} illisible sur {racine} : utilisez l’analyse standard"));
    let secteur = geo.octets_par_secteur.max(512) as usize;

    // L'enregistrement 0 décrit la MFT elle-même : ses plages, éventuellement continuées dans des
    // enregistrements d'extension.
    let lire_enreg = |plages: &[Plage], numero: u64| -> Result<Vec<u8>, ErreurDisque> {
        let octet = numero * taille_enreg;
        let (lcn, dans) =
            position(plages, octet, cluster).ok_or_else(|| structure("la MFT (enregistrement hors de ses plages)"))?;
        let bloc = taille_enreg.max(geo.octets_par_secteur).max(512);
        let depart = lcn
            .checked_mul(cluster)
            .and_then(|o| o.checked_add(dans))
            .ok_or_else(|| structure("la MFT (position hors du volume)"))?;
        let aligne = depart - depart % bloc;
        let longueur = (depart - aligne + taille_enreg).div_ceil(bloc) * bloc;
        let mut tampon = Tampon::default();
        lire_volume_tout(&vol, aligne, tampon.preparer(longueur as usize), secteur).map_err(illisible)?;
        let debut = (depart - aligne) as usize;
        let mut enreg = tampon
            .utile()
            .get(debut..debut + taille_enreg as usize)
            .ok_or_else(|| structure("la MFT (lecture incomplète d’un enregistrement)"))?
            .to_vec();
        corriger(&mut enreg).map_err(|_| structure("l’enregistrement de la MFT"))?;
        Ok(enreg)
    };
    let premiere = [Plage { lcn: Some(geo.debut_mft), longueur: u64::MAX / cluster / 2 }];
    let zero = lire_enreg(&premiere, 0)?;
    let mut morceaux = morceaux_donnees(&zero).map_err(|_| structure("la liste des plages de la MFT"))?;
    let liste = liste_attributs(&zero).map_err(|_| structure("la liste d’attributs de la MFT"))?;
    let extensions = match liste {
        None => Vec::new(),
        Some(ListeAttributs::Residente(v)) => {
            extensions_depuis(v, 0).map_err(|_| structure("la liste d’attributs de la MFT"))?
        }
        Some(ListeAttributs::NonResidente { plages, taille }) => {
            const PLAFOND: u64 = 64 << 20;
            let quoi = "la liste d’attributs non résidente de la MFT";
            if taille > PLAFOND {
                return Err(structure(&format!("{quoi} (trop grande)")));
            }
            let mut octets = Vec::with_capacity(taille as usize);
            let mut tampon = Tampon::default();
            for p in &plages {
                if octets.len() as u64 >= taille {
                    break;
                }
                let longueur = p
                    .longueur
                    .checked_mul(cluster)
                    .filter(|l| *l <= PLAFOND)
                    .ok_or_else(|| structure(&format!("{quoi} (plage trop grande)")))?;
                match p.lcn {
                    Some(lcn) => {
                        let depart = lcn
                            .checked_mul(cluster)
                            .ok_or_else(|| structure(&format!("{quoi} (position hors du volume)")))?;
                        lire_volume_tout(&vol, depart, tampon.preparer(longueur as usize), secteur)
                            .map_err(|e| structure(&format!("{quoi} (lecture refusée : {e})")))?;
                        octets.extend_from_slice(tampon.utile());
                    }
                    None => octets.resize(octets.len() + longueur as usize, 0),
                }
            }
            if (octets.len() as u64) < taille {
                return Err(structure(&format!("{quoi} (incomplète)")));
            }
            octets.truncate(taille as usize);
            extensions_depuis(&octets, 0).map_err(|_| structure(quoi))?
        }
    };
    if !extensions.is_empty() {
        let mut deja: Vec<Plage> = Vec::new();
        morceaux.sort_by_key(|m| m.0);
        for (_, p) in &morceaux {
            deja.extend_from_slice(p);
        }
        for e in extensions {
            let enreg = lire_enreg(&deja, u64::from(e))?;
            morceaux.extend(morceaux_donnees(&enreg).map_err(|_| structure("un morceau de la MFT"))?);
        }
    }
    morceaux.sort_by_key(|m| m.0);
    let plages: Vec<Plage> = morceaux.into_iter().flat_map(|m| m.1).collect();
    let allouee: u64 = plages.iter().map(|p| p.longueur.saturating_mul(cluster)).fold(0, u64::saturating_add);
    let valide = geo.taille_valide_mft.min(allouee);
    let nombre = (valide / taille_enreg) as usize;
    if nombre <= METADONNEES as usize || nombre > u32::MAX as usize {
        return Err(structure("la taille de la MFT"));
    }
    progression.a_lire.store(valide, Ordering::Relaxed);
    progression.decrire(&format!("{racine} (table des fichiers)"));

    // Lecture par gros blocs dans un fil, analyse dans un autre.
    const BLOC: u64 = 8 << 20;
    let (envoi, reception) = std::sync::mpsc::sync_channel::<(u64, Tampon)>(3);
    let (rendu, recyclage) = std::sync::mpsc::channel::<Tampon>();
    let construction = std::thread::scope(|s| {
        // Possédé par ce bloc : un retour anticipé ferme le canal, et le fil d'analyse s'arrête.
        let envoi = envoi;
        let analyse = s.spawn(move || {
            let mut c = Construction::nouvelle(nombre);
            let mut partiel: Vec<u8> = Vec::with_capacity(taille_enreg as usize);
            let mut attendu = 0u64;
            for (position, mut tampon) in reception {
                let bloc = tampon.utile_mut();
                let t = taille_enreg as usize;
                let mut i = 0usize;
                if position != attendu {
                    partiel.clear();
                }
                if !partiel.is_empty() {
                    let manque = (t - partiel.len()).min(bloc.len());
                    partiel.extend_from_slice(&bloc[..manque]);
                    i = manque;
                    if partiel.len() == t {
                        let numero = (position + i as u64) / taille_enreg - 1;
                        c.ajouter(numero as u32, &mut partiel);
                        partiel.clear();
                    }
                }
                // Le début du bloc peut tomber au milieu d'un enregistrement (petits clusters).
                let decalage = ((position + i as u64) % taille_enreg) as usize;
                if decalage != 0 && partiel.is_empty() {
                    i += (t - decalage).min(bloc.len() - i);
                }
                while i + t <= bloc.len() {
                    let numero = (position + i as u64) / taille_enreg;
                    if numero as usize >= nombre {
                        break;
                    }
                    c.ajouter(numero as u32, &mut bloc[i..i + t]);
                    i += t;
                }
                if i < bloc.len() {
                    partiel.extend_from_slice(&bloc[i..]);
                }
                attendu = position + bloc.len() as u64;
                progression.lus.store(attendu.min(valide), Ordering::Relaxed);
                progression.fichiers.store(c.fichiers, Ordering::Relaxed);
                let _ = rendu.send(tampon);
            }
            c
        });
        let mut vcn_octet = 0u64;
        'plages: for p in &plages {
            let longueur = p.longueur.saturating_mul(cluster);
            if let Some(lcn) = p.lcn {
                let mut fait = 0u64;
                while fait < longueur && vcn_octet + fait < valide {
                    if progression.annule() {
                        break 'plages;
                    }
                    let morceau = BLOC.min(longueur - fait);
                    let mut tampon = recyclage.try_recv().unwrap_or_default();
                    let octet = lcn.saturating_mul(cluster).saturating_add(fait);
                    if let Err(e) = lire_volume_tout(&vol, octet, tampon.preparer(morceau as usize), secteur) {
                        return Err(structure(&format!("la MFT (lecture refusée à l’octet {octet} : {e})")));
                    }
                    if envoi.send((vcn_octet + fait, tampon)).is_err() {
                        break 'plages;
                    }
                    fait += morceau;
                }
            }
            vcn_octet = vcn_octet.saturating_add(longueur);
            if vcn_octet >= valide {
                break;
            }
        }
        drop(envoi);
        analyse.join().map_err(|_| structure("la MFT (erreur interne de l’analyse)"))
    })?;
    if progression.annule() {
        return Err(ErreurDisque::Refuse("scan rapide annulé".into()));
    }
    let mut arbre = construction.finir(PathBuf::from(&racine), 0);
    arbre.duree_ms = debut.elapsed().as_millis() as u64;
    progression.fichiers.store(arbre.fichiers, Ordering::Relaxed);
    progression.taille.store(arbre.taille(), Ordering::Relaxed);
    progression.dossiers.store(arbre.dossiers, Ordering::Relaxed);
    Ok(arbre)
}

/// Cluster (LCN) et décalage qui portent l'octet `octet` d'un flux décrit par `plages`.
fn position(plages: &[Plage], octet: u64, cluster: u64) -> Option<(u64, u64)> {
    let mut vcn = octet / cluster;
    for p in plages {
        if vcn < p.longueur {
            return Some((p.lcn?.checked_add(vcn)?, octet % cluster));
        }
        vcn -= p.longueur;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const T: usize = 1024;

    /// Fabrique un enregistrement de 1 024 octets protégé par les corrections de secteur.
    fn enregistrement(drapeaux: u16, base: u64, attributs: &[Vec<u8>]) -> Vec<u8> {
        let mut e = vec![0u8; T];
        e[0..4].copy_from_slice(b"FILE");
        e[4..6].copy_from_slice(&0x30u16.to_le_bytes());
        e[6..8].copy_from_slice(&3u16.to_le_bytes());
        e[0x14..0x16].copy_from_slice(&0x38u16.to_le_bytes());
        e[0x16..0x18].copy_from_slice(&drapeaux.to_le_bytes());
        e[0x20..0x28].copy_from_slice(&base.to_le_bytes());
        let mut p = 0x38;
        for a in attributs {
            e[p..p + a.len()].copy_from_slice(a);
            p += a.len();
        }
        e[p..p + 4].copy_from_slice(&FIN_ATTRIBUTS.to_le_bytes());
        e[0x18..0x1C].copy_from_slice(&((p + 8) as u32).to_le_bytes());
        e[0x1C..0x20].copy_from_slice(&(T as u32).to_le_bytes());
        proteger(&mut e, 0x4242);
        e
    }

    fn proteger(e: &mut [u8], sequence: u16) {
        e[0x30..0x32].copy_from_slice(&sequence.to_le_bytes());
        for i in 1..3 {
            let fin = i * 512 - 2;
            let vraie = [e[fin], e[fin + 1]];
            e[0x30 + 2 * i..0x32 + 2 * i].copy_from_slice(&vraie);
            e[fin..fin + 2].copy_from_slice(&sequence.to_le_bytes());
        }
    }

    fn aligner(mut v: Vec<u8>) -> Vec<u8> {
        while !v.len().is_multiple_of(8) {
            v.push(0);
        }
        v
    }

    fn nom_utf16(nom: &str) -> Vec<u8> {
        nom.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    fn resident(genre: u32, nom: &str, valeur: &[u8]) -> Vec<u8> {
        let nom = nom_utf16(nom);
        let debut_valeur = (0x18 + nom.len()).div_ceil(8) * 8;
        let mut a = vec![0u8; debut_valeur];
        a[0..4].copy_from_slice(&genre.to_le_bytes());
        a[9] = (nom.len() / 2) as u8;
        a[0x0A..0x0C].copy_from_slice(&0x18u16.to_le_bytes());
        a[0x10..0x14].copy_from_slice(&(valeur.len() as u32).to_le_bytes());
        a[0x14..0x16].copy_from_slice(&(debut_valeur as u16).to_le_bytes());
        a[0x18..0x18 + nom.len()].copy_from_slice(&nom);
        a.extend_from_slice(valeur);
        let mut a = aligner(a);
        let l = a.len() as u32;
        a[4..8].copy_from_slice(&l.to_le_bytes());
        a
    }

    #[allow(clippy::too_many_arguments)]
    fn non_resident(
        nom: &str,
        vcn: u64,
        plages: &[u8],
        allouee: u64,
        reelle: u64,
        compressee: Option<u64>,
        drapeaux: u16,
    ) -> Vec<u8> {
        let nom = nom_utf16(nom);
        let tete = if compressee.is_some() { 0x48 } else { 0x40 };
        let debut_plages = (tete + nom.len()).div_ceil(8) * 8;
        let mut a = vec![0u8; debut_plages];
        a[0..4].copy_from_slice(&A_DONNEES.to_le_bytes());
        a[8] = 1;
        a[9] = (nom.len() / 2) as u8;
        a[0x0A..0x0C].copy_from_slice(&(tete as u16).to_le_bytes());
        a[0x0C..0x0E].copy_from_slice(&drapeaux.to_le_bytes());
        a[0x10..0x18].copy_from_slice(&vcn.to_le_bytes());
        a[0x20..0x22].copy_from_slice(&(debut_plages as u16).to_le_bytes());
        a[0x28..0x30].copy_from_slice(&allouee.to_le_bytes());
        a[0x30..0x38].copy_from_slice(&reelle.to_le_bytes());
        a[0x38..0x40].copy_from_slice(&reelle.to_le_bytes());
        if let Some(c) = compressee {
            a[0x40..0x48].copy_from_slice(&c.to_le_bytes());
        }
        a[tete..tete + nom.len()].copy_from_slice(&nom);
        a.extend_from_slice(plages);
        a.push(0);
        let mut a = aligner(a);
        let l = a.len() as u32;
        a[4..8].copy_from_slice(&l.to_le_bytes());
        a
    }

    fn information(attributs: u32, modifie_unix: u64) -> Vec<u8> {
        let mut v = vec![0u8; 0x48];
        v[0x08..0x10].copy_from_slice(&(modifie_unix * 10_000_000 + FILETIME_1970).to_le_bytes());
        v[0x20..0x24].copy_from_slice(&attributs.to_le_bytes());
        resident(A_INFORMATION, "", &v)
    }

    fn nom_fichier(parent: u64, nom: &str, espace: u8) -> Vec<u8> {
        let n = nom_utf16(nom);
        let mut v = vec![0u8; 0x42];
        v[0..8].copy_from_slice(&(parent | (1 << 48)).to_le_bytes());
        v[0x40] = (n.len() / 2) as u8;
        v[0x41] = espace;
        v.extend_from_slice(&n);
        resident(A_NOM, "", &v)
    }

    fn donnees(contenu: &[u8]) -> Vec<u8> {
        resident(A_DONNEES, "", contenu)
    }

    fn reparse(tag: u32) -> Vec<u8> {
        let mut v = tag.to_le_bytes().to_vec();
        v.extend_from_slice(&[0u8; 12]);
        resident(A_REPARSE, "", &v)
    }

    fn analyse_de(mut e: Vec<u8>) -> Analyse {
        corriger(&mut e).unwrap();
        let mut a = Analyse::default();
        analyser(&e, &mut a).unwrap();
        a
    }

    #[test]
    fn corrections_de_secteur() {
        let e = enregistrement(1, 0, &[information(0x20, 1_700_000_000), donnees(b"abc")]);
        let mut bon = e.clone();
        assert_eq!(&bon[510..512], &[0x42, 0x42]);
        corriger(&mut bon).unwrap();
        assert_eq!((&bon[510..512], &bon[1022..1024]), (&[0u8, 0][..], &[0u8, 0][..]), "vraies valeurs remises");
        // Écriture déchirée : la fin d'un secteur ne porte plus le numéro de séquence.
        let mut dechire = e.clone();
        dechire[1022] ^= 0xFF;
        assert_eq!(corriger(&mut dechire), Err(Rejet::Correction));
        let mut signature = e;
        signature[0] = b'B';
        assert_eq!(corriger(&mut signature), Err(Rejet::Signature));
    }

    #[test]
    fn fichier_resident_et_non_resident() {
        let a = analyse_de(enregistrement(
            1,
            0,
            &[information(0x20, 1_700_000_000), nom_fichier(5, "petit.txt", 1), donnees(b"abcde")],
        ));
        assert!(a.en_usage && !a.dossier && a.base.is_none());
        assert_eq!(a.taille, 8, "résident : arrondi à 8 comme la liste du dossier");
        assert_eq!(a.nom(0), "petit.txt");
        assert_eq!(a.modifie, Some(1_700_000_000 * 10_000_000 + FILETIME_1970));
        let a = analyse_de(enregistrement(
            1,
            0,
            &[nom_fichier(5, "gros.bin", 3), non_resident("", 0, &[0x11, 0x10, 0x20], 65536, 60000, None, 0)],
        ));
        assert_eq!(a.taille, 65536);
    }

    #[test]
    fn compresse_creux_et_flux_nommes() {
        let a =
            analyse_de(enregistrement(1, 0, &[non_resident("", 0, &[0x11, 0x10, 0x20], 65536, 65536, Some(8192), 1)]));
        assert_eq!(a.taille, 8192, "compressé : la taille réellement allouée");
        let a = analyse_de(enregistrement(
            1,
            0,
            &[non_resident("", 0, &[0x01, 0x10], 65536, 65536, Some(0), DRAPEAU_CREUX)],
        ));
        assert_eq!(a.taille, 0, "creux sans données");
        // $BadClus:$Bad : taille allouée du volume entier, une seule plage creuse, pas de drapeau.
        let a = analyse_de(enregistrement(
            1,
            0,
            &[non_resident("$Bad", 0, &[0x04, 0x00, 0x00, 0x00, 0x01], 1 << 40, 1 << 40, None, 0)],
        ));
        assert_eq!(a.taille, 0, "plages creuses sans drapeau : rien sur le disque");
        // Moitié creuse : moitié de la taille allouée.
        let a = analyse_de(enregistrement(
            1,
            0,
            &[non_resident("", 0, &[0x11, 0x08, 0x20, 0x01, 0x08], 65536, 65536, None, 0)],
        ));
        assert_eq!(a.taille, 32768);
        let a = analyse_de(enregistrement(
            1,
            0,
            &[donnees(b"x"), non_resident("Zone.Identifier", 0, &[0x11, 0x01, 0x20], 4096, 30, None, 0)],
        ));
        assert_eq!(a.taille, 8 + 4096, "tous les flux comptent");
        // Morceau suivant d'un attribut fragmenté : ses tailles ne comptent pas deux fois.
        let a =
            analyse_de(enregistrement(1, 7, &[non_resident("", 16, &[0x11, 0x10, 0x20], 999_999, 999_999, None, 0)]));
        assert_eq!((a.taille, a.base), (0, Some(7)));
    }

    #[test]
    fn noms_dos_ignores_liens_physiques_gardes() {
        let a = analyse_de(enregistrement(
            1,
            0,
            &[
                nom_fichier(5, "NOMLON~1.TXT", 2),
                nom_fichier(5, "nom long.txt", 1),
                nom_fichier(40, "autre lien.txt", 0),
            ],
        ));
        assert_eq!(a.noms.len(), 2);
        assert_eq!((a.noms[0].0, a.nom(0)), (5, "nom long.txt"));
        assert_eq!((a.noms[1].0, a.nom(1)), (40, "autre lien.txt"));
    }

    #[test]
    fn libre_et_structure_invalide() {
        let a = analyse_de(enregistrement(0, 0, &[nom_fichier(5, "supprimé", 1)]));
        assert!(!a.en_usage && a.noms.is_empty());
        let mut e = enregistrement(1, 0, &[donnees(b"abc")]);
        // Longueur d'attribut qui déborde de l'enregistrement.
        e[0x38 + 4..0x38 + 8].copy_from_slice(&5000u32.to_le_bytes());
        corriger(&mut e).unwrap();
        assert_eq!(analyser(&e, &mut Analyse::default()), Err(Rejet::Structure));
    }

    #[test]
    fn plages() {
        assert_eq!(
            decoder_plages(&[0x21, 0x18, 0x34, 0x56, 0x00]).unwrap(),
            vec![Plage { lcn: Some(0x5634), longueur: 0x18 }]
        );
        // Deuxième plage en arrière (décalage négatif), puis une plage creuse.
        let p = decoder_plages(&[0x11, 0x04, 0x40, 0x11, 0x02, 0xF0, 0x01, 0x08, 0x00]).unwrap();
        assert_eq!(
            p,
            vec![
                Plage { lcn: Some(0x40), longueur: 4 },
                Plage { lcn: Some(0x30), longueur: 2 },
                Plage { lcn: None, longueur: 8 }
            ]
        );
        assert_eq!(position(&p, 5 * 4096 + 10, 4096), Some((0x31, 10)));
        assert!(decoder_plages(&[0x90, 1, 2]).is_none());
        assert!(decoder_plages(&[0x11, 0x01, 0x80]).is_none(), "LCN négatif");
    }

    fn volume_factice() -> Construction {
        let mut c = Construction::nouvelle(64);
        let mut ajouter = |n: u32, e: Vec<u8>| {
            let mut e = e;
            c.ajouter(n, &mut e);
        };
        ajouter(
            0,
            enregistrement(
                1,
                0,
                &[
                    information(0x6, 0),
                    nom_fichier(5, "$MFT", 3),
                    non_resident("", 0, &[0x11, 0x40, 0x10], 262_144, 262_144, None, 0),
                ],
            ),
        );
        ajouter(
            2,
            enregistrement(
                1,
                0,
                &[
                    information(0x6, 0),
                    nom_fichier(5, "$LogFile", 3),
                    non_resident("", 0, &[0x11, 0x10, 0x20], 65536, 65536, None, 0),
                ],
            ),
        );
        ajouter(11, enregistrement(3, 0, &[information(0x6, 0), nom_fichier(5, "$Extend", 3)]));
        ajouter(
            24,
            enregistrement(
                1,
                0,
                &[
                    nom_fichier(11, "$UsnJrnl", 3),
                    non_resident("$J", 0, &[0x01, 0x10], 1 << 30, 1 << 30, Some(16384), DRAPEAU_CREUX),
                ],
            ),
        );
        ajouter(5, enregistrement(3, 0, &[information(0x16, 100), nom_fichier(5, ".", 3)]));
        ajouter(16, enregistrement(3, 0, &[information(0x10, 200), nom_fichier(5, "Users", 3)]));
        ajouter(
            17,
            enregistrement(
                1,
                0,
                &[
                    information(0x20, 300),
                    nom_fichier(16, "photo.jpg", 1),
                    nom_fichier(16, "PHOTO~1.JPG", 2),
                    non_resident("", 0, &[0x11, 0x02, 0x30], 8192, 5000, None, 0),
                ],
            ),
        );
        // Lien physique : deux noms, dans deux dossiers ; un seul compte.
        ajouter(
            18,
            enregistrement(
                1,
                0,
                &[
                    information(0x20, 400),
                    nom_fichier(16, "lien-a.bin", 0),
                    nom_fichier(5, "lien-b.bin", 0),
                    non_resident("", 0, &[0x11, 0x04, 0x30], 16384, 16384, None, 0),
                ],
            ),
        );
        // Jonction : dossier point d'analyse, jamais déplié même s'il a des enfants.
        ajouter(
            19,
            enregistrement(
                3,
                0,
                &[information(0x410, 500), nom_fichier(5, "Documents and Settings", 3), reparse(TAG_JONCTION)],
            ),
        );
        ajouter(
            20,
            enregistrement(1, 0, &[information(0x20, 0), nom_fichier(19, "dans-la-jonction.txt", 3), donnees(b"zzz")]),
        );
        // Lien symbolique de fichier.
        ajouter(
            21,
            enregistrement(
                1,
                0,
                &[information(0x420, 0), nom_fichier(16, "raccourci", 3), reparse(TAG_LIEN_SYMBOLIQUE)],
            ),
        );
        // En ligne seulement.
        ajouter(
            22,
            enregistrement(
                1,
                0,
                &[
                    information(0x40_0020, 0),
                    nom_fichier(16, "nuage.pdf", 3),
                    non_resident("", 0, &[0x11, 0x08, 0x30], 32768, 32768, None, 0),
                ],
            ),
        );
        // Supprimé.
        ajouter(23, enregistrement(0, 0, &[information(0x20, 0), nom_fichier(16, "supprimé.txt", 3), donnees(b"abc")]));
        // Fichier fragmenté : base sans flux, extension qui porte le flux et un second nom.
        ajouter(
            30,
            enregistrement(
                1,
                31,
                &[
                    nom_fichier(16, "second-nom.dat", 0),
                    non_resident("", 0, &[0x11, 0x08, 0x40], 32768, 32768, None, 0),
                ],
            ),
        );
        ajouter(
            31,
            enregistrement(
                1,
                0,
                &[information(0x20, 600), resident(A_LISTE, "", &[0u8; 0x20]), nom_fichier(16, "fragmenté.dat", 1)],
            ),
        );
        // Orphelin : son parent n'est pas un dossier en usage.
        ajouter(32, enregistrement(1, 0, &[nom_fichier(23, "orphelin.txt", 3), donnees(b"o")]));
        c
    }

    fn sommes_justes(a: &Arbre) {
        for i in 0..a.len() as u32 {
            let n = a.noeud(i).unwrap();
            if n.genre == Genre::Dossier {
                let somme: u64 = a.enfants(i).map(|e| a.noeud(e).unwrap().taille).sum();
                assert_eq!(n.taille, somme, "{}", a.chemin(i).display());
            }
            for e in a.enfants(i) {
                assert_eq!(a.noeud(e).unwrap().parent, i);
                assert!(e > i);
            }
        }
    }

    #[test]
    fn arbre_d_un_volume_factice() {
        let mut c = volume_factice();
        let mut corrompu = enregistrement(1, 0, &[donnees(b"x")]);
        corrompu[600] ^= 1;
        corrompu[510] ^= 1;
        c.ajouter(40, &mut corrompu);
        let a = c.finir(PathBuf::from("X:\\"), 1);
        sommes_justes(&a);
        assert!(a.rapide && a.complet);
        assert_eq!(a.rejetes, 1);
        let users = a.trouver(&PathBuf::from(r"X:\Users")).unwrap();
        let noms: Vec<String> = a.enfants(users).map(|e| a.nom(e)).collect();
        for attendu in ["photo.jpg", "lien-a.bin", "raccourci", "nuage.pdf", "fragmenté.dat", "second-nom.dat"] {
            assert!(noms.contains(&attendu.to_string()), "{attendu} dans {noms:?}");
        }
        assert!(!noms.iter().any(|n| n.contains('~') || n.contains("supprimé")));
        let taille = |chemin: &str| a.noeud(a.trouver(&PathBuf::from(chemin)).unwrap()).unwrap().taille;
        assert_eq!(taille(r"X:\Users\photo.jpg"), 8192);
        assert_eq!(taille(r"X:\Users\nuage.pdf"), 0);
        assert_eq!(taille(r"X:\Users\raccourci"), 0);
        // Le fichier fragmenté compte une fois, sous l'un de ses deux noms.
        assert_eq!(taille(r"X:\Users\fragmenté.dat") + taille(r"X:\Users\second-nom.dat"), 32768);
        // Le lien physique compte une fois.
        assert_eq!(taille(r"X:\Users\lien-a.bin") + taille(r"X:\lien-b.bin"), 16384);
        let jonction = a.trouver(&PathBuf::from(r"X:\Documents and Settings")).unwrap();
        assert_eq!(a.noeud(jonction).unwrap().genre, Genre::Lien);
        assert_eq!(a.enfants(jonction).count(), 0);
        let systeme = a.trouver(&PathBuf::from(format!(r"X:\{SYSTEME_DE_FICHIERS}"))).unwrap();
        assert_eq!(a.noeud(systeme).unwrap().taille, 262_144 + 65536 + 16384);
        assert!(
            a.trouver(&PathBuf::from(r"X:\$MFT")).is_none(),
            "les métadonnées ne sont que dans « Système de fichiers »"
        );
        assert!(a.trouver(&PathBuf::from(format!(r"X:\{SYSTEME_DE_FICHIERS}\$Extend\$UsnJrnl"))).is_some());
        // Spec 025 : les fichiers internes sont marqués, jamais parmi les plus gros fichiers.
        let usn = a.trouver(&PathBuf::from(format!(r"X:\{SYSTEME_DE_FICHIERS}\$Extend\$UsnJrnl"))).unwrap();
        assert!(a.noeud(usn).unwrap().drapeaux & disque::SYSTEME != 0);
        let photo = a.trouver(&PathBuf::from(r"X:\Users\photo.jpg")).unwrap();
        assert!(a.noeud(photo).unwrap().drapeaux & disque::SYSTEME == 0);
        assert!(
            crate::doublons::plus_gros(&a, 100).iter().all(|&i| a.noeud(i).unwrap().drapeaux & disque::SYSTEME == 0)
        );
        assert_eq!(a.taille(), 8192 + 16384 + 32768 + 262_144 + 65536 + 16384);
        assert_eq!(a.en_ligne, 1);
        assert_eq!(a.liens, 2);
        // Aller-retour par le tube de l'aide élevée.
        let mut octets = Vec::new();
        a.ecrire(&mut octets).unwrap();
        let b = Arbre::lire(&mut octets.as_slice()).unwrap();
        assert_eq!((b.len(), b.taille(), b.fichiers, b.rapide, b.rejetes), (a.len(), a.taille(), a.fichiers, true, 1));
        for i in 0..a.len() as u32 {
            assert_eq!(a.chemin(i), b.chemin(i));
        }
    }

    #[test]
    fn liste_d_attributs_non_residente() {
        let mut liste = non_resident("", 0, &[0x11, 0x01, 0x30], 4096, 0x60, None, 0);
        liste[0..4].copy_from_slice(&A_LISTE.to_le_bytes());
        let mut e = enregistrement(1, 0, &[information(0x20, 1), liste]);
        corriger(&mut e).unwrap();
        match liste_attributs(&e).unwrap() {
            Some(ListeAttributs::NonResidente { plages, taille }) => {
                assert_eq!(plages, vec![Plage { lcn: Some(0x30), longueur: 1 }]);
                assert_eq!(taille, 0x60);
            }
            _ => panic!("liste non résidente attendue"),
        }
        assert!(extensions_donnees(&e, 0).is_err(), "la forme résidente seule ne suffit pas");
        let mut r = enregistrement(1, 0, &[information(0x20, 1)]);
        corriger(&mut r).unwrap();
        assert!(liste_attributs(&r).unwrap().is_none());
    }

    #[test]
    fn extensions_lues_dans_une_liste() {
        let entree = |genre: u32, nom: u8, reference: u64| {
            let mut v = vec![0u8; 0x20];
            v[0..4].copy_from_slice(&genre.to_le_bytes());
            v[4..6].copy_from_slice(&0x20u16.to_le_bytes());
            v[6] = nom;
            v[0x10..0x18].copy_from_slice(&(reference | (3 << 48)).to_le_bytes());
            v
        };
        let mut liste = Vec::new();
        for (g, n, r) in [
            (A_INFORMATION, 0, 0),
            (A_DONNEES, 0, 31),
            (A_DONNEES, 0, 31),
            (A_DONNEES, 0, 0),
            (A_DONNEES, 4, 40),
            (A_DONNEES, 0, 77),
        ] {
            liste.extend(entree(g, n, r));
        }
        assert_eq!(extensions_depuis(&liste, 0).unwrap(), vec![31, 77]);
        let mut courte = entree(A_DONNEES, 0, 9);
        courte[4..6].copy_from_slice(&4u16.to_le_bytes());
        assert!(extensions_depuis(&courte, 0).is_err());
    }

    #[test]
    fn lecture_de_repli_et_poursuite() {
        let source: Vec<u8> = (0..(3 << 20) + 4096).map(|i| (i % 251) as u8).collect();
        // Refuse toute lecture de plus de 1 Mio et ne rend que 192 Kio à la fois.
        let mut appels = 0;
        let mut lire = |o: u64, t: &mut [u8]| -> std::io::Result<usize> {
            appels += 1;
            if t.len() > 1 << 20 {
                return Err(std::io::Error::from_raw_os_error(1450));
            }
            let n = t.len().min(192 << 10);
            t[..n].copy_from_slice(&source[o as usize..o as usize + n]);
            Ok(n)
        };
        let mut tampon = Tampon::default();
        let t = tampon.preparer(source.len() - 4096);
        lire_tout(&mut lire, 4096, t, 512).unwrap();
        assert_eq!(tampon.utile(), &source[4096..]);
        assert_eq!(tampon.utile().as_ptr() as usize % ALIGNEMENT, 0, "tampon aligné");
        assert!(appels > 16);
        // Toujours refusée : l'erreur remonte, après les trois tailles.
        let mut essais = Vec::new();
        let mut refus = |_: u64, t: &mut [u8]| -> std::io::Result<usize> {
            essais.push(t.len());
            Err(std::io::Error::from_raw_os_error(87))
        };
        assert!(lire_tout(&mut refus, 0, &mut vec![0u8; 8 << 20], 512).is_err());
        assert_eq!(essais, vec![8 << 20, 1 << 20, 64 << 10]);
        // Rien de lu, ou une lecture hors secteur : erreur, jamais de boucle sans fin.
        assert!(lire_tout(&mut |_, _| Ok(0), 0, &mut [0u8; 4096], 512).is_err());
        assert!(lire_tout(&mut |_, _| Ok(100), 0, &mut [0u8; 4096], 512).is_err());
    }

    #[test]
    fn arbre_recu_incoherent_refuse() {
        let a = volume_factice().finir(PathBuf::from("X:\\"), 1);
        let mut octets = Vec::new();
        a.ecrire(&mut octets).unwrap();
        for i in 8..octets.len() {
            let mut abime = octets.clone();
            abime[i] = abime[i].wrapping_add(0x41);
            // Jamais de panique : refusé, ou relu sans incohérence.
            if let Ok(b) = Arbre::lire(&mut abime.as_slice()) {
                for k in 0..b.len() as u32 {
                    let _ = b.chemin(k);
                    let _ = b.enfants_tries(k);
                }
            }
        }
        assert!(Arbre::lire(&mut &octets[..octets.len() - 3]).is_err(), "tronqué");
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(3000))]

        #[test]
        fn octets_au_hasard_jamais_de_panique(mut e in prop::collection::vec(any::<u8>(), 0..2048)) {
            if corriger(&mut e).is_ok() {
                let _ = analyser(&e, &mut Analyse::default());
                let _ = morceaux_donnees(&e);
                let _ = extensions_donnees(&e, 0);
                let _ = liste_attributs(&e);
                let _ = extensions_depuis(&e, 0);
            }
            let _ = decoder_plages(&e);
        }

        #[test]
        fn enregistrement_abime_jamais_de_panique(
            abimes in prop::collection::vec((0usize..T, any::<u8>()), 1..12),
        ) {
            let mut e = enregistrement(1, 0, &[information(0x20, 1), nom_fichier(5, "a.txt", 1), non_resident("", 0, &[0x11, 0x02, 0x30], 8192, 5000, None, 0), donnees(b"xy")]);
            corriger(&mut e).unwrap();
            for (i, v) in abimes {
                e[i] = v;
            }
            let mut a = Analyse::default();
            let _ = analyser(&e, &mut a);
            let _ = morceaux_donnees(&e);
            let _ = extensions_donnees(&e, 0);
        }

        #[test]
        fn volume_au_hasard_arbre_coherent(
            fichiers in prop::collection::vec((16u32..48, 0u32..48, 0u64..100_000, any::<bool>()), 1..60),
        ) {
            let mut c = volume_factice();
            for (n, parent, taille, dossier) in fichiers {
                let mut e = if dossier {
                    enregistrement(3, 0, &[information(0x10, 1), nom_fichier(u64::from(parent), &format!("d{n}"), 1)])
                } else {
                    enregistrement(1, 0, &[information(0x20, 1), nom_fichier(u64::from(parent), &format!("f{n}"), 1), non_resident("", 0, &[0x11, 0x01, 0x30], taille, taille, None, 0)])
                };
                c.ajouter(n, &mut e);
            }
            let a = c.finir(PathBuf::from("X:\\"), 1);
            sommes_justes(&a);
        }
    }
}
