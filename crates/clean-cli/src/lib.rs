//! Ligne de commande de Clean : `clean caches`, `clean vider <cible>` (aperçu), `--oui` pour agir,
//! `clean disque C:`, `clean gros C:` et `clean doublons C:` (tout le disque, lecture seule).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use rayon::prelude::*;

use clean_core::apercu::{self, Apercu};
use clean_core::catalogue::{self, Catalogue, Environnement, Methode, Niveau, Regle};
use clean_core::chemins::Interdits;
use clean_core::corbeille::{self, Corbeille, Prevision, Rapport};
use clean_core::disque::{self, Arbre, ErreurDisque, Genre, Progression};
use clean_core::doublons::{self, Empreintes};
use clean_core::format::{self, nombre, taille};
use clean_core::journal::Journal;
use clean_core::mesure::{Mesure, mesurer_emplacement_rapide};
use clean_core::reglages::{DELAI_PAR_DEFAUT, Reglages};
use clean_core::{anciennes, demarrage, logiciels, pilotes, programmes, vitesse};

/// Tout ce dont la commande a besoin, injectable pour les tests.
pub struct Contexte<'a> {
    pub env: Environnement<'a>,
    pub interdits: Arc<Interdits>,
    pub catalogue: Catalogue,
    pub corbeille: &'a dyn Corbeille,
    pub journal: Option<Journal>,
}

pub const OK: i32 = 0;
pub const USAGE: i32 = 1;
pub const REFUS: i32 = 2;
pub const ALERTE: i32 = 3;
/// L'outil de Windows dont dépend la commande manque (winget).
pub const OUTIL_ABSENT: i32 = 4;

/// Numéro du format des sorties `--json` de `gros` et `doublons` : il change seulement si un champ
/// change de sens ou disparaît.
pub const FORMAT_JSON: u32 = 1;

const AIDE: &str = "Clean : analyse et nettoyage du disque, entretien du PC.

Utilisation :
  clean caches [--json]          Mesure les emplacements connus du catalogue (lecture seule)
  clean vider <cible>            Aperçu : la liste exacte des fichiers retirés (rien ne bouge) ; les projets
                                 en cours sont laissés, sauf si vous donnez leur clé
  clean vider <cible>/<clé>      Un seul emplacement de la cible (clé donnée par caches --json)
  clean vider <cible> --oui      Met à la corbeille ce que l’aperçu liste
  clean disque C: [--json] [--profondeur N] [--rapide]
                                 Espace disque (ou un dossier) : les plus gros, niveau par niveau ;
                                 --rapide lit la table des fichiers de NTFS (terminal administrateur)
  clean gros C: [--nombre N] [--json]
                                 Les N plus gros fichiers du disque ou d’un dossier (100 par défaut,
                                 1 000 au plus), lecture seule
  clean doublons C: [--seuil Mo] [--json]
                                 Les fichiers en double de plus de 100 Mo (ou du seuil donné), comparés
                                 par leur empreinte SHA-256 complète ; lecture seule, rien n’est retiré
  clean programmes [--json]      Les programmes installés (registre et applis du Store), lecture seule
  clean programmes --stats       Statistiques : place par catégorie, dernière utilisation, antivirus orphelins
  clean demarrage [--json]       Programmes lancés à l’ouverture de session, avec un conseil, lecture seule
  clean depots [dossier] [--json]
                                 Copies de travail et branches git de vos dossiers de projets (ou du
                                 dossier donné), avec leur état ; lecture seule, sans réseau
  clean secrets [--json]         Clés, jetons et mots de passe laissés en clair (emplacements connus et
                                 dossiers de projets) : le type, le fichier et la ligne, jamais la valeur
  clean logiciels [--json]       Les mises à jour proposées par winget, qui interroge les serveurs de
                                 Microsoft et des éditeurs (Clean n’envoie rien) ; lecture seule
  clean pilotes [--json]         Les pilotes que Windows Update propose, lecture seule (l’installation
                                 se fait dans Windows Update)
  clean vitesse [--json]         Les points mesurés qui ralentissent ce PC (mémoire, processeur, disque,
                                 redémarrage, alimentation…), lecture seule : rien n’est réglé
  clean aide | --version

Codes de sortie :
  0  fait
  1  commande mal écrite (rien n’a été fait)
  2  refusé : cible interdite ou introuvable, programme ouvert, droits manquants
  3  alerte : Windows a supprimé un fichier sans passer par la corbeille
  4  outil de Windows absent ou trop ancien (winget)
  5  secrets : au moins une trouvaille « À protéger »

Les sorties --json de gros, doublons, programmes, demarrage, logiciels, pilotes et vitesse portent un numéro
de format (\"format\": 1), comme depots.
Rien n’est supprimé : tout passe par la corbeille de Windows.";

/// Lance une commande ; rend le code de sortie.
pub fn lancer(args: &[String], ctx: &Contexte<'_>, sortie: &mut dyn Write) -> i32 {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let resultat = match args.as_slice() {
        ["caches"] => caches(ctx, false, sortie),
        ["caches", "--json"] => caches(ctx, true, sortie),
        ["vider", cible] => vider(ctx, cible, false, sortie),
        ["vider", cible, "--oui"] | ["vider", "--oui", cible] => vider(ctx, cible, true, sortie),
        ["disque", reste @ ..] => disque_cmd(reste, sortie),
        ["gros", reste @ ..] => gros_cmd(reste, ctx, sortie),
        ["doublons", reste @ ..] => doublons_cmd(reste, ctx, sortie),
        ["programmes"] => programmes_cmd(false, sortie),
        ["programmes", "--json"] => programmes_cmd(true, sortie),
        ["programmes", "--stats"] => programmes_stats(sortie),
        ["demarrage"] => demarrage_cmd(false, sortie),
        ["demarrage", "--json"] => demarrage_cmd(true, sortie),
        ["depots", reste @ ..] => depots_cmd(reste, ctx, sortie),
        ["secrets"] => secrets_cmd(false, ctx, sortie),
        ["secrets", "--json"] => secrets_cmd(true, ctx, sortie),
        ["vitesse"] => vitesse_cmd(false, sortie),
        ["vitesse", "--json"] => vitesse_cmd(true, sortie),
        ["pilotes"] => pilotes_cmd(false, sortie),
        ["pilotes", "--json"] => pilotes_cmd(true, sortie),
        ["logiciels"] => logiciels_cmd(false, sortie),
        ["logiciels", "--json"] => logiciels_cmd(true, sortie),
        ["--version"] => writeln!(sortie, "clean {}", env!("CARGO_PKG_VERSION")).map(|_| OK),
        [] | ["aide"] | ["--help"] | ["-h"] => writeln!(sortie, "{AIDE}").map(|_| OK),
        _ => writeln!(sortie, "Commande inconnue.\n\n{AIDE}").map(|_| USAGE),
    };
    resultat.unwrap_or(USAGE)
}

fn libelle(niveau: Niveau) -> &'static str {
    match niveau {
        Niveau::SeRecree => "Se recrée seul",
        Niveau::AVerifier => "À vérifier",
        Niveau::Information => "Information",
    }
}

#[derive(serde::Serialize)]
struct LigneCaches<'a> {
    id: &'a str,
    nom: &'a str,
    famille: catalogue::Famille,
    niveau: Niveau,
    consequence: &'a str,
    emplacements: Vec<EmplacementCaches>,
    taille: u64,
}

#[derive(serde::Serialize)]
struct EmplacementCaches {
    cle: String,
    chemin: String,
    libelle: Option<String>,
    information: bool,
    projet_modifie: Option<u64>,
    mesure: Mesure,
}

fn mesurer_regle<'a>(regle: &'a Regle, catalogue: &Catalogue, env: Environnement<'_>) -> LigneCaches<'a> {
    let emplacements: Vec<EmplacementCaches> = catalogue
        .emplacements(regle, env)
        .into_iter()
        .map(|e| EmplacementCaches {
            cle: e.cle(),
            chemin: e.chemin.display().to_string(),
            libelle: e.libelle.clone(),
            information: e.information,
            projet_modifie: e.projet_modifie,
            mesure: mesurer_emplacement_rapide(&e, &regle.exclure),
        })
        .collect();
    let taille = emplacements.iter().map(|e| e.mesure.taille).sum();
    LigneCaches {
        id: &regle.id,
        nom: &regle.nom,
        famille: regle.famille,
        niveau: regle.niveau,
        consequence: &regle.consequence,
        emplacements,
        taille,
    }
}

fn ecrire_ligne(ligne: &LigneCaches<'_>, sortie: &mut dyn Write) -> std::io::Result<()> {
    let fichiers: u64 = ligne.emplacements.iter().map(|e| e.mesure.fichiers).sum();
    writeln!(
        sortie,
        "{:>10}  {:<16} {:<20} {} ({} fichiers, {} emplacement{})",
        taille(ligne.taille),
        libelle(ligne.niveau),
        ligne.id,
        ligne.nom,
        nombre(fichiers),
        ligne.emplacements.len(),
        if ligne.emplacements.len() > 1 { "s" } else { "" }
    )?;
    sortie.flush()
}

fn caches(ctx: &Contexte<'_>, json: bool, sortie: &mut dyn Write) -> std::io::Result<i32> {
    let debut = Instant::now();
    if json {
        let (catalogue, env) = (&ctx.catalogue, ctx.env);
        let mut lignes: Vec<LigneCaches<'_>> =
            catalogue.regles.par_iter().map(|regle| mesurer_regle(regle, catalogue, env)).collect();
        lignes.sort_by_key(|l| std::cmp::Reverse(l.taille));
        let texte = serde_json::to_string_pretty(&lignes).map_err(std::io::Error::other)?;
        writeln!(sortie, "{texte}")?;
        return Ok(OK);
    }
    // Au fil de l'eau : chaque règle s'affiche dès qu'elle est mesurée, les plus rapides d'abord.
    let (envoi, reception) = std::sync::mpsc::channel();
    let mut total: u64 = 0;
    let (catalogue, env) = (&ctx.catalogue, ctx.env);
    let resultat = std::thread::scope(|portee| {
        portee.spawn(move || {
            catalogue.regles.par_iter().for_each_with(envoi, |envoi, regle| {
                let _ = envoi.send(mesurer_regle(regle, catalogue, env));
            });
        });
        for ligne in reception {
            total += ligne.taille;
            ecrire_ligne(&ligne, sortie)?;
        }
        Ok::<(), std::io::Error>(())
    });
    resultat?;
    let duree = debut.elapsed();
    writeln!(sortie, "\nTotal : {}, mesuré en {}.", taille(total), format::duree(duree.as_secs_f64()))?;
    Ok(OK)
}

fn vider(ctx: &Contexte<'_>, cible: &str, oui: bool, sortie: &mut dyn Write) -> std::io::Result<i32> {
    let (id, cle) = match cible.split_once('/') {
        Some((id, cle)) => (id, Some(cle)),
        None => (cible, None),
    };
    let Some(regle) = ctx.catalogue.regle(id) else {
        writeln!(sortie, "Cible inconnue : {cible}. Liste des cibles : clean caches.")?;
        return Ok(USAGE);
    };
    if regle.niveau == Niveau::Information {
        writeln!(sortie, "{} est en information seulement : Clean n’y touche pas.", regle.nom)?;
        return Ok(REFUS);
    }
    if regle.methode == Methode::Compacter {
        writeln!(
            sortie,
            "{} ne passe jamais par la corbeille : il se compacte depuis la fenêtre de Clean (« Compacter… »), sans retirer aucune donnée.",
            regle.nom
        )?;
        return Ok(REFUS);
    }
    let Some(apercus) = preparer_tout(ctx, regle, cle, sortie)? else {
        writeln!(
            sortie,
            "Emplacement inconnu pour {} : {}. Clés : clean caches --json.",
            regle.nom,
            cle.unwrap_or("")
        )?;
        return Ok(USAGE);
    };
    let taille_totale: u64 = apercus.iter().map(|a| a.taille).sum();
    let nombre_elements: usize = apercus.iter().map(|a| a.elements.len()).sum();
    writeln!(
        sortie,
        "\n{} : {} dans {} élément{}.",
        regle.nom,
        taille(taille_totale),
        nombre_elements,
        if nombre_elements > 1 { "s" } else { "" }
    )?;
    writeln!(sortie, "{} ({})", regle.consequence, libelle(regle.niveau))?;
    afficher_corbeilles(&apercus, ctx, sortie)?;

    let mut ouverts = apercu::programmes_ouverts(&regle.programmes);
    // Ceux de la règle, et tout programme lancé depuis ce qui partirait.
    for lance in apercu::programmes_dans(&apercus) {
        if !ouverts.iter().any(|o| lance.starts_with(o.as_str())) {
            ouverts.push(lance);
        }
    }
    if !ouverts.is_empty() {
        writeln!(sortie, "Programmes à fermer d’abord : {}.", ouverts.join(", "))?;
    }
    if !oui {
        writeln!(sortie, "\nRien n’a été déplacé. Relancez avec --oui pour mettre ces éléments à la corbeille.")?;
        return Ok(OK);
    }
    if !ouverts.is_empty() {
        writeln!(sortie, "\nRien n’a été déplacé : fermez {} puis relancez.", ouverts.join(", "))?;
        return Ok(REFUS);
    }
    if nombre_elements == 0 {
        writeln!(sortie, "\nRien à mettre à la corbeille.")?;
        return Ok(OK);
    }

    let mut code = OK;
    for apercu in &apercus {
        match corbeille::executer(apercu, &ctx.interdits, ctx.corbeille) {
            Ok(rapport) => {
                afficher_rapport(&rapport, sortie)?;
                if let Some(journal) = &ctx.journal
                    && let Err(e) = journal.ecrire(&regle.id, &apercu.emplacement, &rapport)
                {
                    writeln!(sortie, "Journal non écrit : {e}")?;
                }
                if !rapport.definitifs.is_empty() {
                    return Ok(ALERTE);
                }
            }
            Err(e) => {
                writeln!(sortie, "\n{}", premiere_majuscule(&e.to_string()))?;
                code = REFUS;
            }
        }
    }
    Ok(code)
}

/// Avant cette date (secondes depuis 1970), un projet dort : le délai des Réglages de Clean.
fn limite_dormant(ctx: &Contexte<'_>) -> u64 {
    let jours = (ctx.env)("LOCALAPPDATA").map_or(DELAI_PAR_DEFAUT, |l| {
        Reglages::lire(&std::path::PathBuf::from(l).join("Clean").join("reglages.json")).dormant_jours
    });
    let maintenant = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    maintenant.saturating_sub(u64::from(jours) * 86_400)
}

/// Les aperçus de la règle (ou du seul emplacement `cle`) ; `None` si la clé n'existe pas.
fn preparer_tout(
    ctx: &Contexte<'_>,
    regle: &Regle,
    cle: Option<&str>,
    sortie: &mut dyn Write,
) -> std::io::Result<Option<Vec<Apercu>>> {
    let mut apercus = Vec::new();
    let mut laisses = 0;
    let emplacements: Vec<_> = ctx
        .catalogue
        .emplacements(regle, ctx.env)
        .into_iter()
        .filter(|e| !e.information && cle.is_none_or(|c| e.cle() == c))
        .collect();
    if cle.is_some() && emplacements.is_empty() {
        return Ok(None);
    }
    let limite = limite_dormant(ctx);
    for emplacement in emplacements {
        // Une cible entière est un choix de groupe : un projet en cours se vide par sa clé (spec 042).
        if cle.is_none() && emplacement.projet_modifie.is_some_and(|d| d >= limite) {
            writeln!(
                sortie,
                "\n{} : projet en cours, laissé en place. Pour le vider quand même : clean vider {}/{}",
                affichable(&emplacement.chemin),
                regle.id,
                emplacement.cle()
            )?;
            laisses += 1;
            continue;
        }
        match apercu::preparer(&emplacement, &regle.exclure, &ctx.interdits) {
            Ok(apercu) => {
                afficher_apercu(&apercu, sortie)?;
                apercus.push(apercu);
            }
            Err(refus) => writeln!(sortie, "\n{} : refusé ({refus}).", emplacement.chemin.display())?,
        }
    }
    if apercus.is_empty() && laisses == 0 {
        writeln!(sortie, "Aucun emplacement trouvé pour {} sur ce PC.", regle.nom)?;
    }
    Ok(Some(apercus))
}

fn afficher_apercu(apercu: &Apercu, sortie: &mut dyn Write) -> std::io::Result<()> {
    let quoi = match apercu.methode {
        Methode::Contenu => "contenu de",
        Methode::Dossier => "dossier",
        Methode::Fichiers => "fichiers de",
        Methode::Compacter => "disque virtuel",
    };
    writeln!(sortie, "\nAperçu, {quoi} {}", affichable(&apercu.emplacement))?;
    for element in &apercu.elements {
        writeln!(sortie, "  {:>10}  {}", taille(element.mesure.taille), affichable(&element.chemin))?;
    }
    for laisse in &apercu.laisses {
        writeln!(sortie, "  {:>10}  {} : laissé en place, {}", "", affichable(&laisse.chemin), laisse.raison)?;
    }
    writeln!(sortie, "  Total : {} ({} fichiers).", taille(apercu.taille), nombre(apercu.fichiers))?;
    Ok(())
}

/// La corbeille de chaque disque concerné, et ce que tout le lot y ferait (spec 042) : dit avant
/// tout envoi, y compris quand sa taille est illisible ou estimée.
fn afficher_corbeilles(apercus: &[Apercu], ctx: &Contexte<'_>, sortie: &mut dyn Write) -> std::io::Result<()> {
    let mut lots: BTreeMap<String, u64> = BTreeMap::new();
    for apercu in apercus.iter().filter(|a| !a.elements.is_empty()) {
        *lots.entry(corbeille::volume_de(&apercu.emplacement).unwrap_or_default()).or_default() += apercu.place;
    }
    for (volume, lot) in lots {
        let Ok(etat) = ctx.corbeille.etat(&volume) else {
            writeln!(
                sortie,
                "La corbeille de {} n’a pas pu être lue : rien ne dit que Windows y garderait ces fichiers.",
                if volume.is_empty() { "ce disque" } else { volume.trim_end_matches('\\') }
            )?;
            continue;
        };
        let defaut = if etat.max_par_defaut { " (estimation : Windows n’indique pas sa taille)" } else { "" };
        writeln!(
            sortie,
            "Corbeille de {} : {} au plus{defaut}, {} déjà dedans.",
            etat.volume,
            taille(etat.max),
            taille(etat.occupee)
        )?;
        match etat.prevoir(lot) {
            Prevision::Desactivee => writeln!(sortie, "Cette corbeille est désactivée : Clean refusera d’agir.")?,
            Prevision::TropPetite => writeln!(
                sortie,
                "Tout ne tient pas dans la corbeille : Clean refusera d’agir. Agrandissez-la ou videz moins à la fois."
            )?,
            Prevision::Deborde(_) => {
                writeln!(sortie, "ATTENTION : {}", etat.alerte_debordement(lot).unwrap_or_default())?;
            }
            Prevision::Tient => {}
        }
    }
    Ok(())
}

fn afficher_rapport(rapport: &Rapport, sortie: &mut dyn Write) -> std::io::Result<()> {
    writeln!(
        sortie,
        "\nMis à la corbeille : {} ({} éléments).",
        taille(rapport.total_deplace),
        rapport.deplaces.len()
    )?;
    if !rapport.sautes.is_empty() {
        writeln!(sortie, "{} non retirés :", taille(rapport.total_saute))?;
        for saute in &rapport.sautes {
            writeln!(sortie, "  {} : {}", affichable(&saute.chemin), saute.raison)?;
        }
    }
    if !rapport.definitifs.is_empty() {
        writeln!(sortie, "\nALERTE : Windows a supprimé sans passer par la corbeille. Clean s’est arrêté aussitôt.")?;
        for chemin in &rapport.definitifs {
            writeln!(sortie, "  {}", affichable(chemin))?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// clean disque
// ---------------------------------------------------------------------------------------------

#[derive(serde::Serialize)]
struct NoeudJson {
    nom: String,
    genre: Genre,
    taille: u64,
    modifie: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    illisible: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    enfants: Vec<NoeudJson>,
}

fn noeud_json(arbre: &Arbre, i: u32, profondeur: u32) -> NoeudJson {
    let n = arbre.noeud(i).copied();
    NoeudJson {
        nom: arbre.nom(i),
        genre: n.map_or(Genre::Dossier, |n| n.genre),
        taille: n.map_or(0, |n| n.taille),
        modifie: n.map_or(0, |n| n.modifie),
        illisible: n.is_some_and(|n| n.drapeaux & disque::ILLISIBLE != 0),
        enfants: if profondeur == 0 {
            Vec::new()
        } else {
            arbre.enfants_tries(i).into_iter().map(|e| noeud_json(arbre, e, profondeur - 1)).collect()
        },
    }
}

fn ecrire_niveau(
    arbre: &Arbre,
    i: u32,
    profondeur: u32,
    retrait: usize,
    sortie: &mut dyn Write,
) -> std::io::Result<()> {
    const MONTRES: usize = 20;
    let enfants = arbre.enfants_tries(i);
    for &e in enfants.iter().take(MONTRES) {
        let Some(n) = arbre.noeud(e) else { continue };
        let marque = match n.genre {
            Genre::Dossier if n.drapeaux & disque::ILLISIBLE != 0 => "  (illisible)",
            Genre::Dossier => "\\",
            Genre::Lien => "  (lien, non suivi)",
            Genre::Fichier => "",
        };
        writeln!(sortie, "{:>10}  {}{}{}", taille(n.taille), "  ".repeat(retrait), arbre.nom(e), marque)?;
        if profondeur > 1 && n.genre == Genre::Dossier {
            ecrire_niveau(arbre, e, profondeur - 1, retrait + 1, sortie)?;
        }
    }
    if enfants.len() > MONTRES {
        let reste: u64 = enfants[MONTRES..].iter().filter_map(|&e| arbre.noeud(e)).map(|n| n.taille).sum();
        let n = enfants.len() - MONTRES;
        writeln!(
            sortie,
            "{:>10}  {}… et {} {}",
            taille(reste),
            "  ".repeat(retrait),
            nombre(n as u64),
            if n > 1 { "autres" } else { "autre" }
        )?;
    }
    Ok(())
}

fn disque_cmd(args: &[&str], sortie: &mut dyn Write) -> std::io::Result<i32> {
    let mut json = false;
    let mut rapide = false;
    let mut profondeur = 1u32;
    let mut cible = None;
    let mut morceaux = args.iter();
    while let Some(&a) = morceaux.next() {
        match a {
            "--json" => json = true,
            "--rapide" => rapide = true,
            "--profondeur" => match morceaux.next().and_then(|p| p.parse::<u32>().ok()) {
                Some(p) if (1..=20).contains(&p) => profondeur = p,
                _ => {
                    writeln!(sortie, "--profondeur attend un nombre de 1 à 20.")?;
                    return Ok(USAGE);
                }
            },
            _ if cible.is_none() => cible = Some(a),
            _ => {
                writeln!(sortie, "Commande inconnue.\n\n{AIDE}")?;
                return Ok(USAGE);
            }
        }
    }
    let Some(cible) = cible else {
        writeln!(sortie, "Quel volume ? Exemple : clean disque C:")?;
        return Ok(USAGE);
    };
    let progression = Progression::default();
    let resultat = if rapide {
        if !clean_core::eleve::peut_lire_la_mft(cible) {
            writeln!(
                sortie,
                "Le scan rapide lit la table des fichiers de NTFS : il demande un terminal administrateur.\nSans droits : clean disque {cible}"
            )?;
            return Ok(REFUS);
        }
        clean_core::mft::scanner_volume(cible, &progression)
    } else {
        parcourir_cible(cible, &progression)
    };
    let arbre = match resultat {
        Ok(a) => a,
        Err(e) => {
            writeln!(sortie, "Refusé : {e}.")?;
            return Ok(REFUS);
        }
    };
    if json {
        serde_json::to_writer_pretty(&mut *sortie, &noeud_json(&arbre, 0, profondeur))?;
        writeln!(sortie)?;
        return Ok(OK);
    }
    writeln!(
        sortie,
        "{} : {} sur le disque, {} {} et {} {}, mesurés en {}.",
        affichable(&arbre.racine),
        taille(arbre.taille()),
        nombre(arbre.fichiers),
        if arbre.fichiers > 1 { "fichiers" } else { "fichier" },
        nombre(arbre.dossiers),
        if arbre.dossiers > 1 { "dossiers" } else { "dossier" },
        format::duree(arbre.duree_ms as f64 / 1000.0),
    )?;
    if arbre.illisibles > 0 || arbre.liens > 0 {
        writeln!(
            sortie,
            "{} {} illisibles sans droits (comptés zéro), {} {} non suivis.",
            nombre(arbre.illisibles),
            if arbre.illisibles > 1 { "dossiers" } else { "dossier" },
            nombre(arbre.liens),
            if arbre.liens > 1 { "liens" } else { "lien" },
        )?;
    }
    writeln!(sortie)?;
    ecrire_niveau(&arbre, 0, profondeur, 0, sortie)?;
    Ok(OK)
}

/// « C: » : un volume entier, vérifié ; sinon un dossier existant.
fn parcourir_cible(cible: &str, progression: &Progression) -> Result<Arbre, ErreurDisque> {
    if cible.len() <= 3 && cible.chars().nth(1) == Some(':') {
        disque::parcourir_volume(cible, progression)
    } else {
        disque::parcourir(std::path::Path::new(cible), progression)
    }
}

/// Le volume du système (« C: ») quand la commande n'en donne pas.
fn cible_par_defaut(ctx: &Contexte<'_>) -> String {
    (ctx.env)("SystemDrive").unwrap_or_else(|| "C:".into())
}

/// Lit les options `--json` et `--<nom> N` (borné), et la cible. `None` : commande mal écrite.
fn options<'a>(
    args: &[&'a str],
    nom: &str,
    bornes: std::ops::RangeInclusive<u64>,
) -> Option<(bool, Option<u64>, Option<&'a str>)> {
    let (mut json, mut valeur, mut cible) = (false, None, None);
    let mut morceaux = args.iter();
    while let Some(&a) = morceaux.next() {
        match a {
            "--json" => json = true,
            _ if a == nom => valeur = Some(morceaux.next()?.parse::<u64>().ok().filter(|n| bornes.contains(n))?),
            _ if !a.starts_with("--") && cible.is_none() => cible = Some(a),
            _ => return None,
        }
    }
    Some((json, valeur, cible))
}

#[derive(serde::Serialize)]
struct GrosJson {
    format: u32,
    racine: String,
    fichiers: Vec<GrosFichierJson>,
}

#[derive(serde::Serialize)]
struct GrosFichierJson {
    chemin: String,
    /// Taille sur le disque, en octets.
    taille: u64,
    /// Dernière écriture, en secondes depuis 1970.
    modifie: u32,
}

fn gros_cmd(args: &[&str], ctx: &Contexte<'_>, sortie: &mut dyn Write) -> std::io::Result<i32> {
    let Some((json, nombre_voulu, cible)) = options(args, "--nombre", 1..=1000) else {
        writeln!(sortie, "Commande mal écrite. Exemple : clean gros C: --nombre 50 (1 000 au plus).")?;
        return Ok(USAGE);
    };
    let cible = cible.map_or_else(|| cible_par_defaut(ctx), str::to_string);
    let arbre = match parcourir_cible(&cible, &Progression::default()) {
        Ok(a) => a,
        Err(e) => {
            writeln!(sortie, "Refusé : {e}.")?;
            return Ok(REFUS);
        }
    };
    let liste = doublons::plus_gros(&arbre, nombre_voulu.unwrap_or(100) as usize);
    if json {
        let valeur = GrosJson {
            format: FORMAT_JSON,
            racine: affichable(&arbre.racine),
            fichiers: liste
                .iter()
                .filter_map(|&i| {
                    let n = arbre.noeud(i)?;
                    Some(GrosFichierJson { chemin: affichable(&arbre.chemin(i)), taille: n.taille, modifie: n.modifie })
                })
                .collect(),
        };
        serde_json::to_writer_pretty(&mut *sortie, &valeur)?;
        writeln!(sortie)?;
        return Ok(OK);
    }
    writeln!(
        sortie,
        "{} : les {} plus gros fichiers, sur {} ({} au total).\n",
        affichable(&arbre.racine),
        nombre(liste.len() as u64),
        nombre(arbre.fichiers),
        taille(arbre.taille()),
    )?;
    for i in liste {
        let Some(n) = arbre.noeud(i) else { continue };
        writeln!(
            sortie,
            "{:>10}  {}  {}",
            taille(n.taille),
            format::jour(u64::from(n.modifie)),
            affichable(&arbre.chemin(i))
        )?;
    }
    Ok(OK)
}

#[derive(serde::Serialize)]
struct DoublonsJson {
    format: u32,
    racine: String,
    /// Taille minimale d'un fichier examiné, en octets.
    seuil: u64,
    candidats: u64,
    lus: u64,
    ignores: u64,
    duree_ms: u64,
    recuperable: u64,
    groupes: Vec<GroupeJson>,
}

#[derive(serde::Serialize)]
struct GroupeJson {
    /// SHA-256 du contenu, en hexadécimal.
    empreinte: String,
    longueur: u64,
    recuperable: u64,
    copies: Vec<CopieJson>,
}

#[derive(serde::Serialize)]
struct CopieJson {
    chemin: String,
    taille: u64,
}

fn doublons_cmd(args: &[&str], ctx: &Contexte<'_>, sortie: &mut dyn Write) -> std::io::Result<i32> {
    let Some((json, seuil_mo, cible)) = options(args, "--seuil", 1..=1_000_000) else {
        writeln!(sortie, "Commande mal écrite. Exemple : clean doublons C: --seuil 500 (en Mo).")?;
        return Ok(USAGE);
    };
    let seuil = seuil_mo.map_or(doublons::SEUIL, |mo| mo << 20);
    let cible = cible.map_or_else(|| cible_par_defaut(ctx), str::to_string);
    if !json {
        writeln!(sortie, "Recherche des fichiers en double de plus de {} dans {cible}…", taille(seuil))?;
        sortie.flush()?;
    }
    let arbre = match parcourir_cible(&cible, &Progression::default()) {
        Ok(a) => a,
        Err(e) => {
            writeln!(sortie, "Refusé : {e}.")?;
            return Ok(REFUS);
        }
    };
    // Les empreintes déjà calculées sont gardées à côté du journal, pour la recherche suivante.
    let mut cache = match &ctx.journal {
        Some(j) => Empreintes::lire(&j.chemin.with_file_name("empreintes.json")),
        None => Empreintes::default(),
    };
    let r = doublons::chercher(&arbre.racine, doublons::candidats(&arbre, seuil), &mut cache, &Progression::default());
    let _ = cache.ecrire();
    let recuperable: u64 = r.groupes.iter().map(|g| g.recuperable()).sum();
    if json {
        let valeur = DoublonsJson {
            format: FORMAT_JSON,
            racine: affichable(&arbre.racine),
            seuil,
            candidats: r.candidats,
            lus: r.lus,
            ignores: r.ignores,
            duree_ms: r.duree_ms,
            recuperable,
            groupes: r
                .groupes
                .iter()
                .map(|g| GroupeJson {
                    empreinte: g.empreinte.clone(),
                    longueur: g.longueur,
                    recuperable: g.recuperable(),
                    copies: g
                        .copies
                        .iter()
                        .map(|c| CopieJson { chemin: affichable(&c.chemin), taille: c.taille })
                        .collect(),
                })
                .collect(),
        };
        serde_json::to_writer_pretty(&mut *sortie, &valeur)?;
        writeln!(sortie)?;
        return Ok(OK);
    }
    writeln!(
        sortie,
        "{} {} de doublons, {} récupérables. {} {} examinés, {} lus en {}.",
        nombre(r.groupes.len() as u64),
        if r.groupes.len() > 1 { "groupes" } else { "groupe" },
        taille(recuperable),
        nombre(r.candidats),
        if r.candidats > 1 { "fichiers" } else { "fichier" },
        taille(r.lus),
        format::duree(r.duree_ms as f64 / 1000.0),
    )?;
    if r.ignores > 0 {
        writeln!(sortie, "{} illisibles (en cours d’utilisation ou protégés), laissés de côté.", nombre(r.ignores))?;
    }
    for g in &r.groupes {
        writeln!(
            sortie,
            "\n{} × {} copies : {} récupérables",
            taille(g.copies.first().map_or(0, |c| c.taille)),
            g.copies.len(),
            taille(g.recuperable())
        )?;
        for c in &g.copies {
            writeln!(sortie, "  {}", affichable(&c.chemin))?;
        }
    }
    if !r.groupes.is_empty() {
        writeln!(
            sortie,
            "\nPour retirer une copie : l’écran « Espace disque » de Clean, avec un aperçu et la corbeille."
        )?;
    }
    Ok(OK)
}

fn affichable(chemin: &std::path::Path) -> String {
    let texte = chemin.display().to_string();
    texte.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(texte)
}

fn premiere_majuscule(texte: &str) -> String {
    let mut lettres = texte.chars();
    lettres.next().map(|p| p.to_uppercase().chain(lettres).collect()).unwrap_or_default()
}

#[derive(serde::Serialize)]
struct ProgrammesJson<'a> {
    format: u32,
    programmes: &'a [programmes::Programme],
    /// Les anciennes versions installées à côté d'une plus récente (spec 021).
    anciennes: &'a [anciennes::Ancienne],
    /// Les applis du Store n'ont pas pu être lues (la liste du registre reste valable).
    erreur_store: Option<String>,
}

fn programmes_cmd(json: bool, sortie: &mut dyn Write) -> std::io::Result<i32> {
    let (liste, erreur_store) = programmes::lire();
    let vieilles = anciennes::reperer(&liste);
    if json {
        let j = ProgrammesJson { format: FORMAT_JSON, programmes: &liste, anciennes: &vieilles, erreur_store };
        serde_json::to_writer_pretty(&mut *sortie, &j)?;
        writeln!(sortie)?;
        return Ok(OK);
    }
    writeln!(sortie, "{} programme(s) installé(s).\n", nombre(liste.len() as u64))?;
    for p in &liste {
        let version = p.version.as_deref().map(|v| format!(" {v}")).unwrap_or_default();
        let editeur = p.editeur.as_deref().map(|e| format!(", {e}")).unwrap_or_default();
        let portee = match p.origine {
            programmes::Origine::Store => "Store",
            o if o.pour_tous() => "tous les utilisateurs",
            _ => "pour vous",
        };
        let note = match p.protection {
            Some(programmes::Protection::NecessaireAClean) => "  [nécessaire à Clean]",
            Some(programmes::Protection::BloqueeParLEditeur) => "  [bloqué par l’éditeur]",
            Some(programmes::Protection::PartieDeWindows) => "  [fait partie de Windows]",
            Some(programmes::Protection::Partage) => "  [partagé par d’autres programmes]",
            None => "",
        };
        let ancienne = vieilles
            .iter()
            .find(|a| a.id == p.id)
            .and_then(|a| liste.iter().find(|r| r.id == a.recente))
            .map(|r| {
                let version =
                    r.version.as_deref().filter(|v| !r.nom.contains(v)).map(|v| format!(" {v}")).unwrap_or_default();
                format!("  [ancienne version : {}{version} est installée]", r.nom)
            })
            .unwrap_or_default();
        writeln!(sortie, "  {}{version}  ({portee}{editeur}){note}{ancienne}", p.nom)?;
    }
    if !vieilles.is_empty() {
        writeln!(
            sortie,
            "
{} ancienne(s) version(s) installée(s) à côté d’une plus récente : désinstallez-les par l’écran Programmes ou les Paramètres de Windows.",
            nombre(vieilles.len() as u64)
        )?;
    }
    if let Some(e) = erreur_store {
        writeln!(sortie, "\nApplis du Store non lues : {e}.")?;
    }
    Ok(OK)
}

/// Statistiques des programmes (spec 029) : nombre, place déclarée par catégorie, dernière
/// utilisation connue de Windows (UserAssist) et inscriptions orphelines de Sécurité Windows.
fn programmes_stats(sortie: &mut dyn Write) -> std::io::Result<i32> {
    use clean_core::{categories, conseils, securite, usage};
    let (liste, _) = programmes::lire();
    let lancements = usage::lire();
    let maintenant =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let store = liste.iter().filter(|p| p.origine == programmes::Origine::Store).count();
    let declaree: u64 = liste.iter().filter_map(|p| p.taille_declaree).sum();
    writeln!(
        sortie,
        "{} programme(s), dont {} appli(s) du Store ; {} déclarés par les éditeurs.\n",
        nombre(liste.len() as u64),
        nombre(store as u64),
        format::taille(declaree)
    )?;
    let mut parts: Vec<(categories::Categorie, u64, usize)> = Vec::new();
    for p in &liste {
        let c = categories::du_programme(p);
        match parts.iter_mut().find(|(x, _, _)| *x == c) {
            Some(e) => {
                e.1 += p.taille_declaree.unwrap_or(0);
                e.2 += 1;
            }
            None => parts.push((c, p.taille_declaree.unwrap_or(0), 1)),
        }
    }
    parts.sort_by_key(|p| std::cmp::Reverse(p.1));
    writeln!(sortie, "Place déclarée par catégorie :")?;
    for (c, t, n) in &parts {
        writeln!(sortie, "  {:<22} {:>10}  ({} programme(s))", c.nom(), format::taille(*t), n)?;
    }
    let mut connus = 0;
    let mut vieux = Vec::new();
    for p in &liste {
        let d = match (&p.origine, &p.dossier_donnees, &p.emplacement) {
            (programmes::Origine::Store, Some(dd), _) => {
                dd.file_name().and_then(|f| usage::de_famille(&f.to_string_lossy(), &lancements))
            }
            (_, _, Some(e)) => usage::dans_dossier(e, &lancements),
            _ => None,
        };
        if let Some((dernier, _)) = d {
            connus += 1;
            if maintenant.saturating_sub(dernier) > conseils::INUTILISE_APRES {
                vieux.push((p.nom.as_str(), maintenant.saturating_sub(dernier) / (30 * 24 * 3600)));
            }
        }
    }
    writeln!(
        sortie,
        "\nDernière utilisation connue de Windows pour {} programme(s) ; les autres : inconnue (lancés autrement que par le menu Démarrer).",
        nombre(connus)
    )?;
    vieux.sort_by_key(|v| std::cmp::Reverse(v.1));
    if !vieux.is_empty() {
        writeln!(sortie, "Pas lancés depuis plus de 6 mois :")?;
        for (nom, mois) in vieux {
            writeln!(sortie, "  {nom}  ({mois} mois)")?;
        }
    }
    let inscriptions = securite::lire(&std::sync::atomic::AtomicBool::new(false));
    let noms: Vec<String> = liste.iter().map(|p| p.nom.to_lowercase()).collect();
    let installe = |n: &str| noms.iter().any(|p| p.contains(&n.to_lowercase()));
    let orphelines = securite::orphelines(&inscriptions, &securite::executable_present, &installe);
    if !orphelines.is_empty() {
        writeln!(sortie, "\nInscriptions orphelines dans Sécurité Windows (fichiers disparus) :")?;
        for i in &orphelines {
            writeln!(
                sortie,
                "  {} ({}) : à retirer en administrateur avec\n    {}",
                i.nom,
                i.genre_lisible(),
                i.commande_retrait()
            )?;
        }
    }
    Ok(OK)
}

#[derive(serde::Serialize)]
struct DemarrageJson<'a> {
    format: u32,
    entrees: &'a [demarrage::Entree],
    /// Les tâches planifiées n'ont pas pu être lues (le reste de la liste reste valable).
    erreur_taches: Option<String>,
}

fn demarrage_cmd(json: bool, sortie: &mut dyn Write) -> std::io::Result<i32> {
    let annule = std::sync::atomic::AtomicBool::new(false);
    let (entrees, erreur_taches) = match demarrage::lire(&annule) {
        Ok(r) => r,
        Err(e) => {
            writeln!(sortie, "Refusé : {e}.")?;
            return Ok(REFUS);
        }
    };
    if json {
        let j = DemarrageJson { format: FORMAT_JSON, entrees: &entrees, erreur_taches };
        serde_json::to_writer_pretty(&mut *sortie, &j)?;
        writeln!(sortie)?;
        return Ok(OK);
    }
    let actives = entrees.iter().filter(|e| e.etat == demarrage::Etat::Activee).count();
    writeln!(sortie, "{} entrée(s) au démarrage, dont {actives} active(s).\n", entrees.len())?;
    for e in &entrees {
        let etat = match e.etat {
            demarrage::Etat::Activee => "activée",
            demarrage::Etat::Desactivee => "désactivée",
            demarrage::Etat::Inconnu => "état inconnu",
        };
        let niveau = match e.niveau {
            demarrage::Niveau::Desactivable => "désactivable",
            demarrage::Niveau::AGarder => "à laisser actif",
            demarrage::Niveau::AVousDeVoir => "à vous de voir",
        };
        let introuvable = if e.introuvable { ", programme introuvable" } else { "" };
        writeln!(sortie, "  {}  ({}, {etat}, {niveau}{introuvable})", e.nom_affiche, e.source.libelle())?;
        if !e.conseil.is_empty() {
            writeln!(sortie, "      {}", e.conseil)?;
        }
    }
    if let Some(e) = erreur_taches {
        writeln!(sortie, "\nTâches planifiées non lues : {e}.")?;
    }
    writeln!(sortie, "\nPour régler une entrée : l’application Clean (les vôtres) ou le Gestionnaire des tâches.")?;
    Ok(OK)
}

/// Les dossiers de projets des Réglages (spec 007), lus dans `%LOCALAPPDATA%\Clean`.
fn dossiers_de_projets(ctx: &Contexte<'_>) -> Vec<std::path::PathBuf> {
    let reglages = (ctx.env)("LOCALAPPDATA")
        .map(|l| clean_core::reglages::Reglages::lire(&std::path::PathBuf::from(l).join("Clean").join("reglages.json")))
        .unwrap_or_default();
    reglages.projets.iter().map(std::path::PathBuf::from).filter(|p| p.is_absolute()).collect()
}

/// Au moins une trouvaille « À protéger » (spec 034).
pub const SECRETS_A_PROTEGER: i32 = 5;

#[derive(serde::Serialize)]
struct SecretsJson<'a> {
    format: u32,
    recherche: &'a clean_core::secrets::Recherche,
}

/// Les secrets en clair (spec 034), en lecture seule : jamais la valeur.
fn secrets_cmd(json: bool, ctx: &Contexte<'_>, sortie: &mut dyn Write) -> std::io::Result<i32> {
    use clean_core::secrets::{Gravite, Regles, chercher};
    let regles = match Regles::charger() {
        Ok(r) => r,
        Err(e) => {
            writeln!(sortie, "Catalogue illisible : {e}")?;
            return Ok(REFUS);
        }
    };
    let git = clean_core::git::Git::trouver();
    let annule = std::sync::atomic::AtomicBool::new(false);
    let r = chercher(&regles, &dossiers_de_projets(ctx), ctx.env, git.as_ref(), &annule, &mut |_, _| {});
    let code = if r.trouvailles.iter().any(|t| t.gravite == Gravite::AProteger) { SECRETS_A_PROTEGER } else { OK };
    if json {
        serde_json::to_writer_pretty(&mut *sortie, &SecretsJson { format: FORMAT_JSON, recherche: &r })?;
        writeln!(sortie)?;
        return Ok(code);
    }
    writeln!(
        sortie,
        "{} fichier(s) lu(s), {} trouvaille(s). Pas lus : {} de plus de 20 Mo, {} binaire(s), {} en ligne seulement, {} refusé(s) par Windows.\n",
        r.fichiers_lus,
        r.trouvailles.len(),
        r.trop_gros,
        r.binaires,
        r.en_ligne,
        r.illisibles
    )?;
    for (gravite, titre) in
        [(Gravite::AProteger, "À protéger"), (Gravite::ASurveiller, "À surveiller"), (Gravite::Attendu, "Attendu")]
    {
        let liste: Vec<_> = r.trouvailles.iter().filter(|t| t.gravite == gravite).collect();
        if liste.is_empty() {
            continue;
        }
        writeln!(sortie, "{titre} :")?;
        for t in liste {
            writeln!(sortie, "  {}  {}, ligne {}", t.nom, t.fichier.display(), t.ligne)?;
            for raison in &t.raisons {
                writeln!(sortie, "    {raison}")?;
            }
            for c in &t.commandes {
                writeln!(sortie, "    > {c}")?;
            }
            if let Some(c) = &t.conseil {
                writeln!(sortie, "    {c}")?;
            }
        }
        writeln!(sortie)?;
    }
    writeln!(sortie, "Clean ne lance aucune de ces commandes et ne modifie aucun fichier.")?;
    Ok(code)
}

#[derive(serde::Serialize)]
struct DepotsJson<'a> {
    format: u32,
    depots: &'a [clean_core::git::Depot],
}

/// Les copies de travail et les branches (spec 033), en lecture seule : sans réseau, rien retiré.
fn depots_cmd(args: &[&str], ctx: &Contexte<'_>, sortie: &mut dyn Write) -> std::io::Result<i32> {
    use clean_core::git::{EtatBranche, Git, chercher_depots};
    let json = args.contains(&"--json");
    let dossiers: Vec<&str> = args.iter().copied().filter(|a| *a != "--json").collect();
    if dossiers.len() > 1 || dossiers.iter().any(|d| d.starts_with('-')) {
        writeln!(
            sortie,
            "Commande mal écrite.

{AIDE}"
        )?;
        return Ok(USAGE);
    }
    let racines: Vec<std::path::PathBuf> = match dossiers.first() {
        Some(d) => vec![std::path::PathBuf::from(d)],
        None => {
            let reglages = (ctx.env)("LOCALAPPDATA")
                .map(|l| {
                    clean_core::reglages::Reglages::lire(
                        &std::path::PathBuf::from(l).join("Clean").join("reglages.json"),
                    )
                })
                .unwrap_or_default();
            let projets: Vec<std::path::PathBuf> =
                reglages.projets.iter().map(std::path::PathBuf::from).filter(|p| p.is_absolute()).collect();
            if projets.is_empty() {
                (ctx.env)("USERPROFILE").map(std::path::PathBuf::from).into_iter().collect()
            } else {
                projets
            }
        }
    };
    let Some(git) = Git::trouver() else {
        writeln!(sortie, "git est introuvable : installez Git for Windows.")?;
        return Ok(OUTIL_ABSENT);
    };
    let maintenant =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let depots: Vec<_> = chercher_depots(&racines, 4).iter().map(|d| git.lire_depot(d, maintenant)).collect();
    if json {
        serde_json::to_writer_pretty(&mut *sortie, &DepotsJson { format: FORMAT_JSON, depots: &depots })?;
        writeln!(sortie)?;
        return Ok(OK);
    }
    writeln!(
        sortie,
        "{} dépôt(s).
",
        depots.len()
    )?;
    for d in &depots {
        writeln!(sortie, "{}  (branche par défaut : {})", d.racine.display(), d.defaut.as_deref().unwrap_or("aucune"))?;
        for c in &d.copies {
            writeln!(
                sortie,
                "  copie {}  {}  {}{}",
                c.chemin.display(),
                format::taille(c.taille),
                serde_json::to_value(c.etat).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
                if c.etat.proposee() { "  (proposée)" } else { "" }
            )?;
        }
        for b in &d.branches {
            let etat = match b.etat {
                EtatBranche::Fusionnee => "fusionnée (proposée)",
                EtatBranche::DistanteDisparue => "branche distante disparue",
                EtatBranche::NonFusionnee => "non fusionnée",
            };
            writeln!(sortie, "  branche {}  {etat}", b.nom)?;
        }
        if let Some(e) = &d.erreur {
            writeln!(sortie, "  lecture incomplète : {e}")?;
        }
    }
    writeln!(
        sortie,
        "
Pour retirer : l’écran « Dépôts git » de l’application (aperçu, corbeille, journal)."
    )?;
    Ok(OK)
}

#[derive(serde::Serialize)]
struct VitesseJson<'a> {
    format: u32,
    a_regler: usize,
    constats: &'a [vitesse::Constat],
}

/// Les points de l'écran « Vitesse » (spec 015), en lecture seule. Le démarrage et la mesure des
/// processus se lisent en parallèle.
fn vitesse_cmd(json: bool, sortie: &mut dyn Write) -> std::io::Result<i32> {
    if !json {
        writeln!(sortie, "Mesure de la mémoire, du processeur et des disques (quelques secondes)…")?;
        sortie.flush()?;
    }
    let annule = std::sync::atomic::AtomicBool::new(false);
    let (releve, desactivables) = std::thread::scope(|s| {
        let d = s.spawn(|| {
            demarrage::lire(&annule).ok().map(|(entrees, _)| {
                entrees
                    .iter()
                    .filter(|e| e.etat == demarrage::Etat::Activee && e.niveau == demarrage::Niveau::Desactivable)
                    .count()
            })
        });
        (vitesse::lire(true, &annule), d.join().ok().flatten())
    });
    let releve = match releve {
        Ok(r) => r,
        Err(e) => {
            writeln!(sortie, "Refusé : {e}.")?;
            return Ok(REFUS);
        }
    };
    let volume = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let place = clean_core::corbeille::espace_volume(&format!("{volume}\\")).ok().map(|(l, t)| (volume.clone(), l, t));
    let externes = vitesse::Externes {
        place,
        desactivables,
        maintenant: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        decalage: clean_core::rappel::decalage_local(),
    };
    let constats = vitesse::constats(&releve, &externes);
    let a_regler = constats.iter().filter(|c| c.verdict == vitesse::Verdict::ARegler).count();
    if json {
        serde_json::to_writer_pretty(
            &mut *sortie,
            &VitesseJson { format: FORMAT_JSON, a_regler, constats: &constats },
        )?;
        writeln!(sortie)?;
        return Ok(OK);
    }
    writeln!(sortie, "{a_regler} point(s) à régler. Clean ne change aucun réglage : il dit quoi régler, et où.\n")?;
    for c in &constats {
        let verdict = match c.verdict {
            vitesse::Verdict::ARegler => "À régler",
            vitesse::Verdict::AVousDeVoir => "À vous de voir",
            vitesse::Verdict::NonLu => "Non lu",
            vitesse::Verdict::EnOrdre => "En ordre",
        };
        writeln!(sortie, "  {}  [{verdict}]", c.nom)?;
        writeln!(sortie, "      {}", c.valeur)?;
        if !c.phrase.is_empty() {
            writeln!(sortie, "      {}", c.phrase)?;
        }
        for p in &c.programmes {
            let detail = if c.id == "processeur" {
                format!("{:.0} %", p.processeur)
            } else {
                clean_core::format::taille(p.memoire)
            };
            writeln!(sortie, "        {}  {detail}  ({} processus)", p.nom, p.processus)?;
        }
    }
    Ok(OK)
}

#[derive(serde::Serialize)]
struct PilotesJson<'a> {
    format: u32,
    #[serde(flatten)]
    analyse: &'a pilotes::Recherche,
}

fn pilotes_cmd(json: bool, sortie: &mut dyn Write) -> std::io::Result<i32> {
    if !json {
        writeln!(sortie, "Windows Update cherche les pilotes (il interroge les serveurs de Microsoft)…")?;
        sortie.flush()?;
    }
    let annule = std::sync::atomic::AtomicBool::new(false);
    let recherche = match pilotes::chercher(&annule) {
        Ok(r) => r,
        Err(e) => {
            writeln!(sortie, "Refusé : {e}.")?;
            return Ok(REFUS);
        }
    };
    if json {
        serde_json::to_writer_pretty(&mut *sortie, &PilotesJson { format: FORMAT_JSON, analyse: &recherche })?;
        writeln!(sortie)?;
        return Ok(OK);
    }
    writeln!(sortie, "{} pilote(s) proposé(s) par Windows Update.\n", recherche.pilotes.len())?;
    for p in &recherche.pilotes {
        let installe =
            p.installe_le.as_deref().map(|d| format!("installé du {d}")).unwrap_or("installé : inconnu".into());
        let propose = p.date.as_deref().map(|d| format!("proposé du {d}")).unwrap_or_default();
        let verdict = match p.comparaison {
            pilotes::Comparaison::PlusRecent => "  [plus récent]",
            pilotes::Comparaison::MemeDate => "  [même date]",
            pilotes::Comparaison::PlusAncien | pilotes::Comparaison::Inconnue => "",
        };
        writeln!(sortie, "  {} : {}  ({installe} → {propose}){verdict}", p.classe, p.titre)?;
        if let Some(a) = &p.avertissement {
            writeln!(sortie, "      {a}")?;
        }
    }
    if let Some(n) = &recherche.note {
        writeln!(sortie, "\n{n}")?;
    }
    writeln!(
        sortie,
        "\nL’installation se fait dans Windows Update (Paramètres > Windows Update > Options avancées > Mises à jour facultatives)."
    )?;
    Ok(OK)
}

#[derive(serde::Serialize)]
struct LogicielsJson<'a> {
    format: u32,
    #[serde(flatten)]
    analyse: &'a logiciels::Analyse,
}

fn logiciels_cmd(json: bool, sortie: &mut dyn Write) -> std::io::Result<i32> {
    use logiciels::ErreurLogiciels as E;
    if !json {
        writeln!(sortie, "winget cherche les mises à jour (il interroge les serveurs de Microsoft et des éditeurs)…")?;
        sortie.flush()?;
    }
    let annule = std::sync::atomic::AtomicBool::new(false);
    let analyse = match logiciels::chercher(false, &annule) {
        Ok(a) => a,
        Err(e @ (E::WingetAbsent | E::WingetTropAncien(_))) => {
            writeln!(
                sortie,
                "{} Installez App Installer depuis le Microsoft Store.",
                premiere_majuscule(&e.to_string())
            )?;
            return Ok(OUTIL_ABSENT);
        }
        Err(E::ConditionsSources) => {
            writeln!(
                sortie,
                "Les sources de winget demandent d’accepter leurs conditions : lancez « winget list » une fois dans un terminal."
            )?;
            return Ok(REFUS);
        }
        Err(e) => {
            writeln!(sortie, "Refusé : {e}.")?;
            return Ok(REFUS);
        }
    };
    if json {
        serde_json::to_writer_pretty(&mut *sortie, &LogicielsJson { format: FORMAT_JSON, analyse: &analyse })?;
        writeln!(sortie)?;
        return Ok(OK);
    }
    if analyse.illisible {
        writeln!(sortie, "Résultat illisible : Clean n'a pas su lire le tableau de winget ; rien n'est proposé.")?;
        return Ok(REFUS);
    }
    writeln!(sortie, "{} mise(s) à jour proposée(s).\n", nombre(analyse.mises_a_jour.len() as u64))?;
    for m in &analyse.mises_a_jour {
        let tronque = if m.nom_tronque { "…" } else { "" };
        writeln!(sortie, "  {}{tronque}  {} → {}  ({}, {})", m.nom, m.version, m.disponible, m.id, m.source)?;
    }
    if analyse.illisibles > 0 {
        writeln!(sortie, "\n{} ligne(s) du tableau de winget illisible(s), écartée(s).", analyse.illisibles)?;
    }
    if let Some(n) = analyse.versions_inconnues {
        writeln!(sortie, "{n} programme(s) dont winget ne connaît pas la version installée (non proposés).")?;
    }
    Ok(OK)
}
