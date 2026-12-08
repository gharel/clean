//! Cœur de Clean : catalogue, mesure, aperçu, mise à la corbeille et journal.
//!
//! Règle d'or : rien ne quitte un dossier sans aperçu, tout passe par la corbeille, et chaque
//! élément est revérifié (liens, interdits, identité) juste avant d'être déplacé.

#![deny(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod anciennes;
pub mod apercu;
pub mod catalogue;
pub mod categories;
pub mod chemins;
pub mod commande;
pub mod conseils;
pub mod corbeille;
pub mod defender;
pub mod demarrage;
pub mod diagnostic;
pub mod disque;
pub mod doublons;
pub mod eleve;
pub mod fermeture;
pub mod format;
pub mod gestes;
pub mod git;
pub mod icones;
pub mod journal;
pub mod logiciels;
pub mod mesure;
pub mod mft;
pub mod montrees;
pub mod outils;
pub mod pilotes;
pub mod ports;
pub mod powershell;
pub mod programmes;
pub mod rappel;
pub mod reglage_demarrage;
pub mod reglages;
pub mod sante;
pub mod secrets;
pub mod securite;
mod sources;
pub mod usage;
pub mod virtuels;
pub mod vitesse;

#[allow(unsafe_code)]
mod win;

pub use win::IdFichier;
