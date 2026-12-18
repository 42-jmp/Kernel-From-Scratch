//! Pilote du port série COM1 (UART 16550).
//!
//! Le port série est le meilleur ami du développeur de kernel : QEMU le relie
//! au terminal (`-serial stdio`), donc **tout ce que le kernel écrit ici
//! s'affiche dans le terminal de l'hôte**, où on peut le copier, le garder
//! après un crash, le rediriger dans un fichier… C'est aussi par là que
//! `make test` récupère les résultats des tests.
//!
//! On l'utilise via les macros `serial_print!` / `serial_println!`, ou
//! indirectement via `kprintln!` et les logs (`kinfo!`…), qui écrivent sur
//! l'écran **et** sur le port série.
//!
//! Le pilote n'a pas de verrou : il n'a pas d'état modifiable (juste un
//! booléen atomique), il reste donc utilisable même pendant une panique.

#![allow(unsafe_code)]

use core::fmt;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::arch::port::Port;

/// Adresse de base de COM1.
const COM1: u16 = 0x3F8;

// SAFETY (pour toutes les constantes ci-dessous) : registres standard de
// l'UART de COM1 ; ils ne permettent pas d'accéder à la mémoire.
const DATA: Port<u8> = unsafe { Port::new(COM1) };
const INTERRUPT_ENABLE: Port<u8> = unsafe { Port::new(COM1 + 1) };
const FIFO_CONTROL: Port<u8> = unsafe { Port::new(COM1 + 2) };
const LINE_CONTROL: Port<u8> = unsafe { Port::new(COM1 + 3) };
const MODEM_CONTROL: Port<u8> = unsafe { Port::new(COM1 + 4) };
const LINE_STATUS: Port<u8> = unsafe { Port::new(COM1 + 5) };
/// Quand DLAB = 1, `DATA` et `INTERRUPT_ENABLE` deviennent le diviseur de vitesse.
const DIVISOR_LOW: Port<u8> = DATA;
const DIVISOR_HIGH: Port<u8> = INTERRUPT_ENABLE;

/// Bit 5 de LINE_STATUS : le registre d'émission est vide.
const TRANSMIT_EMPTY: u8 = 1 << 5;

static READY: AtomicBool = AtomicBool::new(false);

/// Initialise COM1 (38400 bauds, 8 bits, pas de parité, 1 bit de stop).
///
/// Renvoie `false` si aucun port série ne répond (ex. vrai PC sans COM1) :
/// les écritures seront alors simplement ignorées.
pub fn init() -> bool {
    INTERRUPT_ENABLE.write(0x00); // pas d'interruptions (pas d'IDT)
    LINE_CONTROL.write(0x80); // DLAB = 1 : accès au diviseur
    DIVISOR_LOW.write(3); // 115200 / 3 = 38400 bauds
    DIVISOR_HIGH.write(0);
    LINE_CONTROL.write(0x03); // DLAB = 0, 8 bits, sans parité, 1 stop (« 8N1 »)
    FIFO_CONTROL.write(0xC7); // FIFO activée et vidée, seuil 14 octets

    // Test de bouclage : on envoie un octet à soi-même pour vérifier que la
    // puce existe et fonctionne.
    MODEM_CONTROL.write(0x1E);
    DATA.write(0xAE);
    if DATA.read() != 0xAE {
        return false;
    }

    MODEM_CONTROL.write(0x0F); // mode normal
    READY.store(true, Ordering::Relaxed);
    true
}

/// Indique si le port série est utilisable.
pub fn is_ready() -> bool {
    READY.load(Ordering::Relaxed)
}

/// Envoie un octet brut.
pub fn write_byte(byte: u8) {
    if !is_ready() {
        return;
    }
    // Attente bornée : on ne bloque jamais le kernel pour un log.
    for _ in 0..100_000 {
        if LINE_STATUS.read() & TRANSMIT_EMPTY != 0 {
            break;
        }
        core::hint::spin_loop();
    }
    DATA.write(byte);
}

/// Envoie un texte (UTF-8 tel quel ; `\n` devient `\r\n` pour les terminaux).
pub fn write_str(text: &str) {
    for byte in text.bytes() {
        if byte == b'\n' {
            write_byte(b'\r');
        }
        write_byte(byte);
    }
}

/// Envoie du texte formaté (utilisé par les macros).
pub fn write_fmt(args: fmt::Arguments<'_>) {
    let _ = fmt::Write::write_fmt(&mut SerialWriter, args);
}

/// Adaptateur [`fmt::Write`] pour le port série.
#[derive(Debug, Clone, Copy)]
pub struct SerialWriter;

impl fmt::Write for SerialWriter {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        write_str(text);
        Ok(())
    }
}
