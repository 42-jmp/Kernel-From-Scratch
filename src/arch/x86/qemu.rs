//! Sortie de QEMU avec un code de retour (utilisé par `make test`).
//!
//! QEMU est lancé avec `-device isa-debug-exit,iobase=0xf4,iosize=0x04`.
//! Écrire une valeur `v` sur le port `0xF4` ferme QEMU avec le code
//! `(v << 1) | 1`. Ainsi [`ExitCode::Success`] (0x10) donne le code 33,
//! que le Makefile interprète comme « tous les tests sont passés ».

#![allow(unsafe_code)]

use super::cpu;
use super::port::Port;

/// Code transmis à QEMU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ExitCode {
    /// Tous les tests sont passés (QEMU quitte avec le code 33).
    Success = 0x10,
    /// Au moins un test a échoué (QEMU quitte avec le code 35).
    Failure = 0x11,
}

/// Quitte QEMU. Sans le périphérique `isa-debug-exit`, arrête simplement le CPU.
pub fn exit(code: ExitCode) -> ! {
    // SAFETY: 0xF4 est le port du périphérique de débogage de QEMU ; sur une
    // machine sans ce périphérique, l'écriture est ignorée.
    const DEBUG_EXIT: Port<u32> = unsafe { Port::new(0xF4) };
    DEBUG_EXIT.write(code as u32);
    cpu::halt_forever()
}
