//! Accès aux ports d'entrée/sortie x86.

use core::arch::asm;

/// Écrit un octet sur un port d'E/S.
///
/// # Safety
/// L'appelant doit garantir que l'écriture sur ce port est valide pour le
/// périphérique visé.
#[inline]
pub unsafe fn outb(port: u16, value: u8) {
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags));
    }
}

/// Arrête le processeur jusqu'à la prochaine interruption, indéfiniment.
pub fn halt_loop() -> ! {
    loop {
        unsafe { asm!("hlt", options(nomem, nostack, preserves_flags)) }
    }
}
