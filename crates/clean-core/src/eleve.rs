//! Scan rapide par une aide élevée (spec 006, ADR 0005).
//!
//! Clean ne tourne jamais tout entier en administrateur. Au clic sur « Scan rapide », le
//! processus principal crée un tube nommé au nom tiré au hasard, réservé à l'utilisateur courant,
//! puis relance son propre exécutable par l'invite UAC avec deux arguments : `--mft C:` et
//! `--canal <nom>`. Cette aide lit la MFT (en lecture seule), envoie l'avancée puis l'arbre par le
//! tube, et s'arrête. Le principal vérifie que le client du tube est bien le processus lancé.
//!
//! L'aide s'arrête d'elle-même dès que le tube se ferme (annulation), et au bout de deux minutes
//! sans pouvoir écrire. Ce module ne contient aucun appel qui écrive ou déplace un fichier ; un
//! test lit ce fichier pour le vérifier.

use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::disque::{self, Arbre, ErreurDisque, Progression};
use crate::{mft, win};

pub const ARG_MFT: &str = "--mft";
pub const ARG_CANAL: &str = "--canal";
const PREFIXE_CANAL: &str = "clean-mft-";
const TUBES: &str = r"\\.\pipe\";

const MSG_AVANCEE: u8 = 1;
const MSG_ARBRE: u8 = 2;
const MSG_ERREUR: u8 = 3;

/// L'aide s'arrête après ce délai sans pouvoir écrire dans le tube.
const SANS_LECTEUR: Duration = Duration::from_secs(120);
/// Le principal abandonne après ce délai sans nouvelles de l'aide.
const SANS_NOUVELLES_MS: u32 = 30_000;

/// Ce que l'aide élevée accepte : une lettre de volume NTFS vérifiée, et un nom de canal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Demande {
    pub volume: String,
    pub canal: String,
}

pub(crate) fn canal_valide(canal: &str) -> bool {
    canal
        .strip_prefix(PREFIXE_CANAL)
        .is_some_and(|h| h.len() == 32 && h.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))
}

/// Analyse les arguments de l'aide (sans le nom de l'exécutable). Exactement
/// `--mft X: --canal clean-mft-<32 chiffres hexadécimaux>` ; tout le reste est refusé **avant**
/// toute ouverture : chemins, `\\?\`, volumes réseau, `subst`, lettres absentes, autres systèmes
/// de fichiers que NTFS.
pub fn analyser_arguments(arguments: &[String]) -> Result<Demande, String> {
    let [mft, volume, canal_arg, canal] = arguments else {
        return Err("arguments attendus : --mft X: --canal <nom>".into());
    };
    if mft != ARG_MFT || canal_arg != ARG_CANAL {
        return Err("arguments attendus : --mft X: --canal <nom>".into());
    }
    if !canal_valide(canal) {
        return Err("nom de canal invalide".into());
    }
    let mut lettres = volume.chars();
    let (Some(l), Some(':'), None) = (lettres.next(), lettres.next(), lettres.next()) else {
        return Err(format!("« {volume} » n’est pas une lettre de volume"));
    };
    if !l.is_ascii_alphabetic() {
        return Err(format!("« {volume} » n’est pas une lettre de volume"));
    }
    let racine = disque::verifier_volume(volume).map_err(|e| e.to_string())?;
    if !win::systeme_ntfs(&racine) {
        return Err(format!("{racine} n’est pas en NTFS"));
    }
    Ok(Demande { volume: format!("{}:", l.to_ascii_uppercase()), canal: canal.clone() })
}

/// Ouvre le tube du principal en écriture : seul fichier que l'aide ouvre, et ce n'est pas un
/// fichier du disque.
pub(crate) fn ouvrir_tube_client(canal: &str) -> io::Result<std::fs::File> {
    std::fs::OpenOptions::new().write(true).open(format!("{TUBES}{canal}"))
}

/// Un nom de canal tiré au hasard.
pub fn nom_de_canal() -> io::Result<String> {
    let mut octets = [0u8; 16];
    win::eleve::hasard(&mut octets)?;
    Ok(format!("{PREFIXE_CANAL}{}", octets.iter().map(|o| format!("{o:02x}")).collect::<String>()))
}

/// Vrai si ce processus peut ouvrir le volume (« C: ») pour lire sa table des fichiers : il a
/// les droits administrateur, ou leur équivalent (machines d'intégration continue sans contrôle
/// UAC, où le jeton ne se dit pas « élevé »). Ouvre le volume en lecture et le referme aussitôt.
pub fn peut_lire_la_mft(volume: &str) -> bool {
    volume.chars().next().is_some_and(|lettre| win::volume::ouvrir(lettre).is_ok())
}

/// Un message de l'aide.
pub enum Message {
    Avancee { lus: u64, a_lire: u64, fichiers: u64 },
    Arbre(Box<Arbre>),
    Erreur(String),
}

fn ecrire_avancee(w: &mut impl Write, p: &Progression) -> io::Result<()> {
    let mut m = [0u8; 25];
    m[0] = MSG_AVANCEE;
    m[1..9].copy_from_slice(&p.lus.load(Ordering::Relaxed).to_le_bytes());
    m[9..17].copy_from_slice(&p.a_lire.load(Ordering::Relaxed).to_le_bytes());
    m[17..25].copy_from_slice(&p.fichiers.load(Ordering::Relaxed).to_le_bytes());
    w.write_all(&m)?;
    w.flush()
}

pub(crate) fn ecrire_erreur(w: &mut impl Write, texte: &str) -> io::Result<()> {
    let texte = &texte.as_bytes()[..texte.len().min(4096)];
    w.write_all(&[MSG_ERREUR])?;
    w.write_all(&(texte.len() as u32).to_le_bytes())?;
    w.write_all(texte)?;
    w.flush()
}

/// Lit le message suivant de l'aide.
pub fn lire_message(r: &mut impl Read) -> io::Result<Message> {
    let mut genre = [0u8; 1];
    r.read_exact(&mut genre)?;
    lire_message_apres(genre[0], r)
}

/// Lit la suite d'un message dont le genre vient d'être lu.
pub(crate) fn lire_message_apres(genre: u8, r: &mut impl Read) -> io::Result<Message> {
    match genre {
        MSG_AVANCEE => {
            let mut m = [0u8; 24];
            r.read_exact(&mut m)?;
            let u = |o: usize| {
                let mut b = [0u8; 8];
                b.copy_from_slice(&m[o..o + 8]);
                u64::from_le_bytes(b)
            };
            Ok(Message::Avancee { lus: u(0), a_lire: u(8), fichiers: u(16) })
        }
        MSG_ARBRE => Ok(Message::Arbre(Box::new(Arbre::lire(r)?))),
        MSG_ERREUR => {
            let mut l = [0u8; 4];
            r.read_exact(&mut l)?;
            let l = u32::from_le_bytes(l).min(4096) as usize;
            let mut texte = vec![0u8; l];
            r.read_exact(&mut texte)?;
            Ok(Message::Erreur(String::from_utf8_lossy(&texte).into_owned()))
        }
        _ => Err(io::Error::new(io::ErrorKind::InvalidData, "message inconnu de l’aide")),
    }
}

/// Écrivain qui note l'heure de chaque écriture réussie (pour le chien de garde).
struct Surveille<W> {
    w: W,
    depart: Instant,
    derniere: Arc<AtomicU64>,
}

impl<W: Write> Write for Surveille<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.w.write(b)?;
        self.derniere.store(self.depart.elapsed().as_secs(), Ordering::Relaxed);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.w.flush()
    }
}

/// Point d'entrée de l'aide élevée (`clean-app.exe --mft C: --canal …`) : rend le code de sortie.
/// Un seul scan, puis l'aide s'arrête.
pub fn servir(arguments: &[String]) -> i32 {
    // Le canal est vérifié avant tout ; sans canal valide, personne à qui répondre.
    let Some(canal) = arguments.get(3).filter(|c| canal_valide(c)) else { return 2 };
    let demande = analyser_arguments(arguments);
    let Ok(tube) = ouvrir_tube_client(canal) else { return 3 };
    let depart = Instant::now();
    let derniere = Arc::new(AtomicU64::new(0));
    let ecrivain = Arc::new(Mutex::new(Surveille {
        w: BufWriter::with_capacity(1 << 20, tube),
        depart,
        derniere: Arc::clone(&derniere),
    }));
    // Chien de garde : deux minutes sans lecteur au bout du tube, et l'aide s'arrête.
    {
        let derniere = Arc::clone(&derniere);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(1));
                if depart.elapsed().as_secs().saturating_sub(derniere.load(Ordering::Relaxed)) > SANS_LECTEUR.as_secs()
                {
                    std::process::exit(4);
                }
            }
        });
    }
    let demande = match demande {
        Ok(d) => d,
        Err(e) => {
            let mut w = ecrivain.lock().unwrap_or_else(|e| e.into_inner());
            let _ = ecrire_erreur(&mut *w, &e);
            return 2;
        }
    };
    let progression = Arc::new(Progression::default());
    let fini = Arc::new(AtomicBool::new(false));
    let avancee = {
        let (ecrivain, progression, fini) = (Arc::clone(&ecrivain), Arc::clone(&progression), Arc::clone(&fini));
        std::thread::spawn(move || {
            while !fini.load(Ordering::SeqCst) {
                let ecrit = {
                    let mut w = ecrivain.lock().unwrap_or_else(|e| e.into_inner());
                    ecrire_avancee(&mut *w, &progression)
                };
                if ecrit.is_err() {
                    // Le principal a fermé le tube : annulation, l'aide s'arrête aussitôt.
                    std::process::exit(0);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        })
    };
    let resultat = mft::scanner_volume(&demande.volume, &progression);
    fini.store(true, Ordering::SeqCst);
    let _ = avancee.join();
    let mut w = ecrivain.lock().unwrap_or_else(|e| e.into_inner());
    let envoi = match resultat {
        Ok(arbre) => w.write_all(&[MSG_ARBRE]).and_then(|()| arbre.ecrire(&mut *w)),
        Err(e) => ecrire_erreur(&mut *w, &e.to_string()),
    };
    if envoi.is_ok() { 0 } else { 5 }
}

/// Pourquoi un scan rapide n'a pas abouti.
#[derive(Debug, thiserror::Error)]
pub enum ErreurRapide {
    /// L'utilisateur a refusé l'invite UAC : rien à dire.
    #[error("invite refusée")]
    Refusee,
    #[error("analyse arrêtée")]
    Annulee,
    #[error("{0}")]
    Aide(String),
    #[error("{0}")]
    Io(#[from] io::Error),
}

/// Lecteur du tube côté principal, qui vérifie l'annulation entre deux lectures.
struct Lecteur<'a> {
    tube: win::eleve::Tube,
    progression: &'a Progression,
}

impl Read for Lecteur<'_> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if self.progression.annule() {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "annulé"));
        }
        self.tube.lire(b, SANS_NOUVELLES_MS)
    }
}

/// Côté principal : lance l'aide (par l'invite UAC si `eleve`), attend qu'elle se connecte,
/// relaie l'avancée dans `progression`, rend l'arbre. Annulable par `progression.annuler()` :
/// le tube est fermé et l'aide s'arrête d'elle-même.
pub fn scan_rapide(exe: &Path, volume: &str, eleve: bool, progression: &Progression) -> Result<Arbre, ErreurRapide> {
    let racine = disque::verifier_volume(volume).map_err(|e| ErreurRapide::Aide(e.to_string()))?;
    if !win::systeme_ntfs(&racine) {
        return Err(ErreurRapide::Aide(format!("{racine} n’est pas en NTFS : le scan rapide ne lit que NTFS")));
    }
    let lettre = &racine[..2];
    let canal = nom_de_canal()?;
    let tube = win::eleve::Tube::creer(&canal)?;
    let processus = match win::eleve::lancer(exe, &format!("{ARG_MFT} {lettre} {ARG_CANAL} {canal}"), eleve) {
        Ok(p) => p,
        Err(e) if e.raw_os_error() == Some(win::eleve::ERREUR_ANNULEE) => return Err(ErreurRapide::Refusee),
        Err(e) => return Err(e.into()),
    };
    tube.attendre_client(processus.pid, Some(&processus), 60_000)?;
    progression.decrire(&format!("{racine} (table des fichiers)"));
    let mut lecteur = io::BufReader::with_capacity(1 << 20, Lecteur { tube, progression });
    loop {
        match lire_message(&mut lecteur) {
            Ok(Message::Avancee { lus, a_lire, fichiers }) => {
                progression.lus.store(lus, Ordering::Relaxed);
                progression.a_lire.store(a_lire, Ordering::Relaxed);
                progression.fichiers.store(fichiers, Ordering::Relaxed);
            }
            Ok(Message::Arbre(arbre)) => {
                processus.attendre_fin(5_000);
                progression.taille.store(arbre.taille(), Ordering::Relaxed);
                progression.dossiers.store(arbre.dossiers, Ordering::Relaxed);
                return Ok(*arbre);
            }
            Ok(Message::Erreur(texte)) => return Err(ErreurRapide::Aide(texte)),
            Err(_) if progression.annule() => return Err(ErreurRapide::Annulee),
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
                return Err(ErreurRapide::Aide("l’aide s’est arrêtée sans répondre".into()));
            }
            Err(e) => return Err(e.into()),
        }
    }
}

/// Lance l'aide sans invite (tests) et vérifie qu'un client autre que le processus attendu est
/// rejeté par le tube.
#[doc(hidden)]
pub fn essai_client_inattendu() -> io::Result<bool> {
    let canal = nom_de_canal()?;
    let tube = win::eleve::Tube::creer(&canal)?;
    let client = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        ouvrir_tube_client(&canal)
    });
    // Ce processus se connecte lui-même, alors qu'on attend un autre identifiant.
    let issue = tube.attendre_client(std::process::id().wrapping_add(4), None, 5_000);
    let _ = client.join();
    Ok(matches!(issue, Err(e) if e.kind() == io::ErrorKind::PermissionDenied))
}

/// Le mot d'erreur de [`mft::scanner_volume`] quand les droits manquent.
pub fn droits_manquants(e: &ErreurDisque) -> bool {
    matches!(e, ErreurDisque::Refuse(m) if m.contains("administrateur"))
}
