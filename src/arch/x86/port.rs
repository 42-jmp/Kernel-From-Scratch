//! Ports d'entrée/sortie x86 (instructions `in` et `out`).
//!
//! Sur x86, beaucoup de périphériques (clavier, port série, registres VGA…)
//! se pilotent via un espace d'adresses séparé de la RAM : les *ports*,
//! numérotés de `0x0000` à `0xFFFF`.
//!
//! # Modèle de sécurité
//!
//! Écrire n'importe quoi sur n'importe quel port peut avoir des effets
//! graves (ex. : reprogrammer un contrôleur DMA qui écraserait la mémoire).
//! La partie *dangereuse* est donc le **choix du port** : [`Port::new`] est
//! `unsafe` et doit être justifié par un commentaire `// SAFETY:`.
//! Une fois le port créé, [`Port::read`] et [`Port::write`] sont sûrs.
//!
//! ```ignore
//! // SAFETY: 0x60 est le port de données du contrôleur clavier PS/2.
//! const DATA: Port<u8> = unsafe { Port::new(0x60) };
//! let scancode = DATA.read();
//! ```

#![allow(unsafe_code)]

use core::arch::asm;
use core::marker::PhantomData;

/// Type pouvant être lu/écrit sur un port : `u8`, `u16` ou `u32`.
///
/// Implémenté uniquement dans ce fichier (il n'existe que ces trois tailles
/// d'accès sur x86).
pub trait PortValue: Copy {
    /// Lit une valeur sur le port `port`.
    ///
    /// # Safety
    /// La lecture du port ne doit pas violer la sécurité mémoire.
    unsafe fn read_from(port: u16) -> Self;

    /// Écrit `value` sur le port `port`.
    ///
    /// # Safety
    /// L'écriture du port ne doit pas violer la sécurité mémoire.
    unsafe fn write_to(port: u16, value: Self);
}

impl PortValue for u8 {
    unsafe fn read_from(port: u16) -> u8 {
        let value: u8;
        // SAFETY: garanti par l'appelant (voir le contrat du trait).
        unsafe {
            asm!("in al, dx", out("al") value, in("dx") port,
                 options(nomem, nostack, preserves_flags));
        }
        value
    }

    unsafe fn write_to(port: u16, value: u8) {
        // SAFETY: garanti par l'appelant (voir le contrat du trait).
        unsafe {
            asm!("out dx, al", in("dx") port, in("al") value,
                 options(nomem, nostack, preserves_flags));
        }
    }
}

impl PortValue for u16 {
    unsafe fn read_from(port: u16) -> u16 {
        let value: u16;
        // SAFETY: garanti par l'appelant (voir le contrat du trait).
        unsafe {
            asm!("in ax, dx", out("ax") value, in("dx") port,
                 options(nomem, nostack, preserves_flags));
        }
        value
    }

    unsafe fn write_to(port: u16, value: u16) {
        // SAFETY: garanti par l'appelant (voir le contrat du trait).
        unsafe {
            asm!("out dx, ax", in("dx") port, in("ax") value,
                 options(nomem, nostack, preserves_flags));
        }
    }
}

impl PortValue for u32 {
    unsafe fn read_from(port: u16) -> u32 {
        let value: u32;
        // SAFETY: garanti par l'appelant (voir le contrat du trait).
        unsafe {
            asm!("in eax, dx", out("eax") value, in("dx") port,
                 options(nomem, nostack, preserves_flags));
        }
        value
    }

    unsafe fn write_to(port: u16, value: u32) {
        // SAFETY: garanti par l'appelant (voir le contrat du trait).
        unsafe {
            asm!("out dx, eax", in("dx") port, in("eax") value,
                 options(nomem, nostack, preserves_flags));
        }
    }
}

/// Un port d'E/S dont les accès ont la taille de `T` (`u8`, `u16` ou `u32`).
#[derive(Debug, Clone, Copy)]
pub struct Port<T: PortValue> {
    number: u16,
    _size: PhantomData<T>,
}

impl<T: PortValue> Port<T> {
    /// Crée un accès au port `number`.
    ///
    /// # Safety
    /// L'appelant garantit que `number` correspond au périphérique visé et que
    /// les lectures/écritures de type `T` que fera le code sur ce port ne
    /// peuvent pas corrompre la mémoire.
    pub const unsafe fn new(number: u16) -> Self {
        Self { number, _size: PhantomData }
    }

    /// Numéro du port.
    pub const fn number(&self) -> u16 {
        self.number
    }

    /// Lit une valeur sur le port.
    pub fn read(&self) -> T {
        // SAFETY: le contrat a été vérifié à la création du port (`new`).
        unsafe { T::read_from(self.number) }
    }

    /// Écrit une valeur sur le port.
    pub fn write(&self, value: T) {
        // SAFETY: le contrat a été vérifié à la création du port (`new`).
        unsafe { T::write_to(self.number, value) }
    }
}

/// Attend environ 1 µs en écrivant sur le port 0x80 (inutilisé après le boot).
///
/// Certains vieux contrôleurs (PIC 8259, utilisé en KFS-4) ont besoin d'une
/// petite pause entre deux commandes.
pub fn io_wait() {
    // SAFETY: le port 0x80 (« POST code ») n'est relié à aucun périphérique
    // utile une fois le BIOS terminé ; y écrire est sans effet.
    const POST: Port<u8> = unsafe { Port::new(0x80) };
    POST.write(0);
}
