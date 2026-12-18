//! Accès à la mémoire vidéo (`0xB8000`) : le **seul** endroit du kernel qui
//! y touche.
//!
//! Les fonctions sont sûres car elles vérifient les coordonnées : il est
//! impossible d'écrire en dehors des 80×25 cases.

#![allow(unsafe_code)]

use super::{ColorCode, HEIGHT, WIDTH};

/// Une case de l'écran : un caractère et sa couleur (format matériel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct Cell {
    /// Caractère, encodé en code page 437 (voir [`super::cp437`]).
    pub glyph: u8,
    /// Couleur du caractère et du fond.
    pub color: ColorCode,
}

impl Cell {
    /// Crée une case.
    pub const fn new(glyph: u8, color: ColorCode) -> Self {
        Self { glyph, color }
    }

    /// Case vide (un espace) de la couleur donnée.
    pub const fn blank(color: ColorCode) -> Self {
        Self::new(b' ', color)
    }
}

/// Adresse de la mémoire vidéo en mode texte couleur.
const VGA_MEMORY: *mut Cell = 0xB8000 as *mut Cell;

fn offset(row: usize, column: usize) -> usize {
    assert!(row < HEIGHT && column < WIDTH, "case VGA hors de l'écran ({row}, {column})");
    row * WIDTH + column
}

/// Écrit une case à l'écran.
///
/// # Panics
/// Si `row >= HEIGHT` ou `column >= WIDTH`.
pub fn write(row: usize, column: usize, cell: Cell) {
    let index = offset(row, column);
    // SAFETY: la mémoire vidéo est toujours présente à 0xB8000 en mode texte
    // (pas de pagination pour l'instant) et `index` est dans les 80×25 cases.
    // L'accès est *volatil* : le compilateur ne doit ni le supprimer ni le
    // réordonner, car c'est le matériel qui lit cette mémoire.
    unsafe { VGA_MEMORY.add(index).write_volatile(cell) }
}

/// Lit une case de l'écran.
///
/// # Panics
/// Si `row >= HEIGHT` ou `column >= WIDTH`.
pub fn read(row: usize, column: usize) -> Cell {
    let index = offset(row, column);
    // SAFETY: mêmes garanties que pour `write`.
    unsafe { VGA_MEMORY.add(index).read_volatile() }
}

/// Remplit tout l'écran avec la même case.
pub fn fill(cell: Cell) {
    for row in 0..HEIGHT {
        for column in 0..WIDTH {
            write(row, column, cell);
        }
    }
}
