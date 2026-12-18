//! Bibliothèque de base du kernel (« klib »).
//!
//! Sans `std`, il n'y a ni `String`, ni `Vec`, ni `Mutex`, ni libc. Ce module
//! fournit l'essentiel, sans allocation dynamique :
//!
//! | Module        | Contenu                                                     |
//! |---------------|-------------------------------------------------------------|
//! | [`string`]    | `strlen`, `strcmp`, `strncmp`, `strchr`, `strlcpy`, `atoi`… |
//! | [`fixed_str`] | [`FixedStr`] : chaîne de taille fixe, compatible `write!`   |
//! | [`sync`]      | [`Mutex`] : verrou actif pour les variables globales        |
//! | [`mem`]       | `memcpy`, `memmove`, `memset`, `memcmp` exigés par rustc    |
//!
//! Tout est **sûr** sauf [`mem`] et [`sync`], qui contiennent le minimum
//! d'`unsafe` nécessaire, documenté ligne par ligne.

pub mod fixed_str;
pub mod mem;
pub mod string;
pub mod sync;

pub use fixed_str::FixedStr;
pub use sync::{Mutex, MutexGuard};
