//! Cœur de Clean : catalogue, mesure, aperçu, mise à la corbeille et journal.
//!
//! Règle d'or : rien ne quitte un dossier sans aperçu, tout passe par la corbeille, et chaque
//! élément est revérifié (liens, interdits, identité) juste avant d'être déplacé.

#![deny(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod apercu;
pub mod catalogue;
pub mod chemins;
pub mod corbeille;
pub mod disque;
pub mod doublons;
pub mod eleve;
pub mod format;
pub mod journal;
pub mod mesure;
pub mod mft;
pub mod rappel;
pub mod reglages;
mod sources;
pub mod virtuels;

#[allow(unsafe_code)]
mod win;

pub use win::IdFichier;
