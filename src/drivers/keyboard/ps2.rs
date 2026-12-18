//! Contrôleur PS/2 (puce « 8042 ») : lecture des octets envoyés par le clavier.
//!
//! Sans interruptions (elles arrivent en KFS-4), on fait du *polling* : on
//! regarde régulièrement le registre de statut pour savoir si un octet attend.

#![allow(unsafe_code)]

use crate::arch::port::Port;

// SAFETY: ports standard du contrôleur PS/2. On ne fait que lire le statut et
// les données ; la lecture ne peut pas corrompre la mémoire.
const DATA: Port<u8> = unsafe { Port::new(0x60) };
// SAFETY: voir ci-dessus.
const STATUS: Port<u8> = unsafe { Port::new(0x64) };

/// Bit 0 du statut : un octet attend dans le tampon de sortie.
const OUTPUT_FULL: u8 = 1 << 0;
/// Bit 5 du statut : cet octet vient de la souris, pas du clavier.
const FROM_MOUSE: u8 = 1 << 5;

/// Renvoie le prochain octet envoyé par le clavier, s'il y en a un.
pub fn read_byte() -> Option<u8> {
    loop {
        let status = STATUS.read();
        if status & OUTPUT_FULL == 0 {
            return None;
        }
        let byte = DATA.read(); // la lecture libère le tampon
        if status & FROM_MOUSE == 0 {
            return Some(byte);
        }
        // Octet de souris : ignoré, on regarde le suivant.
    }
}

/// Vide les octets en attente (touches pressées pendant le démarrage…).
pub fn flush() {
    for _ in 0..64 {
        if read_byte().is_none() {
            break;
        }
    }
}
