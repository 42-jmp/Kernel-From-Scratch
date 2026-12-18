//! Registres de la carte VGA : curseur matériel et mode des couleurs.
//!
//! La carte VGA possède des centaines de registres internes. On y accède en
//! deux temps : on écrit le **numéro** du registre sur un port d'index, puis
//! sa **valeur** sur un port de données.

#![allow(unsafe_code)]

use super::{HEIGHT, WIDTH};
use crate::arch::port::Port;

// SAFETY (pour toutes les constantes ci-dessous) : ce sont les ports standard
// de la carte VGA couleur. On n'écrit que dans les registres du curseur et
// le registre de mode du contrôleur d'attributs, sans effet sur la mémoire.
const CRTC_INDEX: Port<u8> = unsafe { Port::new(0x3D4) };
const CRTC_DATA: Port<u8> = unsafe { Port::new(0x3D5) };
const ATTRIBUTE_WRITE: Port<u8> = unsafe { Port::new(0x3C0) };
const ATTRIBUTE_READ: Port<u8> = unsafe { Port::new(0x3C1) };
const INPUT_STATUS: Port<u8> = unsafe { Port::new(0x3DA) };

// Registres du contrôleur CRT (CRTC).
const CURSOR_START: u8 = 0x0A;
const CURSOR_END: u8 = 0x0B;
const CURSOR_LOCATION_HIGH: u8 = 0x0E;
const CURSOR_LOCATION_LOW: u8 = 0x0F;
/// Bit 5 du registre CURSOR_START : curseur masqué.
const CURSOR_DISABLE: u8 = 1 << 5;

fn read_crtc(register: u8) -> u8 {
    CRTC_INDEX.write(register);
    CRTC_DATA.read()
}

fn write_crtc(register: u8, value: u8) {
    CRTC_INDEX.write(register);
    CRTC_DATA.write(value);
}

/// Affiche le curseur matériel, sous forme de trait bas (lignes 14 à 15 de la case).
pub fn enable_cursor() {
    write_crtc(CURSOR_START, (read_crtc(CURSOR_START) & 0xC0) | 14);
    write_crtc(CURSOR_END, (read_crtc(CURSOR_END) & 0xE0) | 15);
}

/// Masque le curseur matériel.
pub fn disable_cursor() {
    write_crtc(CURSOR_START, CURSOR_DISABLE);
}

/// Place le curseur matériel sur une case (coordonnées hors écran ramenées au bord).
pub fn move_cursor(row: usize, column: usize) {
    let position = (row.min(HEIGHT - 1) * WIDTH + column.min(WIDTH - 1)) as u16;
    write_crtc(CURSOR_LOCATION_LOW, (position & 0xFF) as u8);
    write_crtc(CURSOR_LOCATION_HIGH, (position >> 8) as u8);
}

/// Désactive le clignotement pour avoir 16 couleurs de fond au lieu de 8.
///
/// Par défaut, le bit 7 de l'octet de couleur fait *clignoter* le texte au
/// lieu de rendre le fond plus clair : `Color::Yellow` en fond donnerait un
/// fond marron clignotant.
pub fn disable_blinking() {
    /// Registre « Attribute Mode Control » (index 0x10), en gardant l'affichage
    /// actif (bit 5 = 0x20, sinon l'écran devient noir).
    const MODE_CONTROL: u8 = 0x10 | 0x20;
    /// Bit 3 : « Blink Enable ».
    const BLINK_ENABLE: u8 = 1 << 3;

    INPUT_STATUS.read(); // remet le contrôleur en attente d'un index
    ATTRIBUTE_WRITE.write(MODE_CONTROL);
    let mode = ATTRIBUTE_READ.read();
    ATTRIBUTE_WRITE.write(mode & !BLINK_ENABLE);
}
