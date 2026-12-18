//! # KFS — Kernel From Scratch
//!
//! Racine du kernel. Ce fichier ne contient que des réglages et la liste des
//! modules ; le code commence dans `src/arch/x86/boot.asm`, puis
//! [`arch::x86::entry`], puis `kmain`.
//!
//! ## Organisation (des couches basses vers les couches hautes)
//!
//! | Module         | Rôle                                                   | `unsafe` ? |
//! |----------------|--------------------------------------------------------|------------|
//! | [`arch`]       | Tout ce qui dépend du processeur x86                   | oui, isolé |
//! | [`klib`]       | Bibliothèque de base : chaînes, verrou, `memcpy`…      | `mem`, `sync` |
//! | [`drivers`]    | Pilotes : écran VGA, clavier PS/2, port série          | accès matériel seulement |
//! | [`console`]    | Terminaux virtuels, historique, ligne de saisie        | **non**    |
//! | [`printk`](mod@printk)     | Macros `kprintln!`, `kinfo!`…                          | **non**    |
//! | `kmain`        | Démarrage et boucle principale                         | **non**    |
//! | `shortcuts`    | Raccourcis clavier                                     | **non**    |
//! | `panic`        | Écran de panique                                       | **non**    |
//!
//! ## Politique `unsafe`
//!
//! `#![deny(unsafe_code)]` interdit `unsafe` **partout** par défaut. Les
//! seuls fichiers autorisés commencent par `#![allow(unsafe_code)]` et
//! justifient chaque bloc par un commentaire `// SAFETY:`. Pour les lister :
//!
//! ```text
//! grep -rl "allow(unsafe_code)" src/
//! ```
//!
//! Tout nouveau code (shell, allocateur…) s'écrit donc en Rust sûr, en
//! s'appuyant sur les API sûres de ces fichiers.

#![no_std]
// --- Sécurité -----------------------------------------------------------------
#![deny(unsafe_code)]
#![deny(unsafe_op_in_unsafe_fn)]
// --- Qualité ------------------------------------------------------------------
#![warn(missing_docs)]
#![warn(missing_debug_implementations)]
#![warn(rust_2018_idioms)]
#![warn(clippy::undocumented_unsafe_blocks)]
// La version de test (`make test`) ne lance pas la boucle principale : une
// partie du code y est donc normalement inutilisée.
#![cfg_attr(kernel_test, allow(dead_code, unused_imports))]

// `#[macro_use]` : les macros de `printk` et `testing` deviennent utilisables
// dans tous les modules déclarés après.
#[macro_use]
pub mod printk;
#[cfg(kernel_test)]
#[macro_use]
pub mod testing;

pub mod arch;
pub mod console;
pub mod drivers;
pub mod klib;

mod kmain;
mod panic;
mod shortcuts;
