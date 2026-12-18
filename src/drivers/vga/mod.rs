//! Pilote de l'écran VGA en mode texte (80 colonnes × 25 lignes).
//!
//! GRUB laisse l'écran en mode texte. Chaque case est un [`Cell`] de 2 octets
//! en mémoire à l'adresse `0xB8000` :
//!
//! ```text
//!   octet 0 : le caractère (code page 437)
//!   octet 1 : la couleur   bits 0-3 = texte, bits 4-7 = fond
//! ```
//!
//! | Module          | Rôle                                                   |
//! |-----------------|--------------------------------------------------------|
//! | [`color`]       | Les 16 couleurs et l'octet de couleur                  |
//! | [`buffer`]      | Lecture/écriture des cases (seul accès à `0xB8000`)    |
//! | [`registers`]   | Curseur matériel, désactivation du clignotement        |
//! | [`cp437`]       | Conversion Unicode → police de la carte VGA            |
//!
//! Ce pilote ne gère **pas** le défilement ni les écrans virtuels : c'est le
//! rôle de [`crate::console`], qui dessine ici le contenu de l'écran actif.
//! Seul [`DirectWriter`] écrit directement, pour l'écran de panique.

pub mod buffer;
pub mod color;
pub mod cp437;
pub mod registers;

use core::fmt;

pub use buffer::Cell;
pub use color::{Color, ColorCode};

/// Nombre de colonnes de l'écran.
pub const WIDTH: usize = 80;
/// Nombre de lignes de l'écran.
pub const HEIGHT: usize = 25;

/// Écrivain minimal qui dessine directement sur l'écran, sans défilement.
///
/// Utilisé par le gestionnaire de panique : il ne dépend d'aucun verrou ni
/// d'aucun état global, il fonctionne donc même si la console est cassée.
#[derive(Debug)]
pub struct DirectWriter {
    row: usize,
    column: usize,
    margin: usize,
    color: ColorCode,
}

impl DirectWriter {
    /// Commence à écrire à la ligne `row`, avec une marge gauche `margin`.
    pub const fn new(row: usize, margin: usize, color: ColorCode) -> Self {
        Self { row, column: margin, margin, color }
    }

    /// Change la couleur des prochains caractères.
    pub fn set_color(&mut self, color: ColorCode) {
        self.color = color;
    }

    fn new_line(&mut self) {
        self.row += 1;
        self.column = self.margin;
    }
}

impl fmt::Write for DirectWriter {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for c in text.chars() {
            if c == '\n' {
                self.new_line();
                continue;
            }
            if self.column >= WIDTH - self.margin {
                self.new_line();
            }
            if self.row >= HEIGHT {
                break; // plus de place : on tronque plutôt que de défiler
            }
            buffer::write(self.row, self.column, Cell::new(cp437::encode(c), self.color));
            self.column += 1;
        }
        Ok(())
    }
}
