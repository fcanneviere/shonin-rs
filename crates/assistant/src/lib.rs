//! Assistant : toute réponse chiffrée vient d'un calcul de `calculs`, jamais du modèle. Comme `assistant.py` de la maquette.
//!
//! 1. Rust lit la question (`comprehension`).
//! 2. Tout est compris et un seul outil convient : il est lancé.
//! 3. Tout est compris mais plusieurs outils conviennent : l'utilisateur choisit.
//! 4. Un doute subsiste : le modèle traduit la question, Rust contrôle sa traduction,
//!    et l'utilisateur la confirme avant tout calcul.

pub mod comprehension;
pub mod journal;
pub mod texte;
pub mod traduction;
pub mod reponse;
pub mod support;

pub use reponse::{Contexte, Erreur, Reponse, repondre};
