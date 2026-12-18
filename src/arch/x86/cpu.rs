//! Instructions spéciales du processeur, enveloppées dans des fonctions sûres.

#![allow(unsafe_code)]

use core::arch::asm;

/// Bit « Interrupt Flag » du registre EFLAGS.
const EFLAGS_IF: u32 = 1 << 9;

/// Met le processeur en pause jusqu'à la prochaine interruption (`hlt`).
///
/// Attention : tant qu'il n'y a pas d'IDT (KFS-4), les interruptions sont
/// désactivées et `halt` ne se réveille **jamais**.
pub fn halt() {
    // SAFETY: `hlt` n'accède pas à la mémoire ; au pire il bloque le CPU.
    unsafe { asm!("hlt", options(nomem, nostack, preserves_flags)) }
}

/// Arrête définitivement le processeur.
pub fn halt_forever() -> ! {
    loop {
        disable_interrupts();
        halt();
    }
}

/// Désactive les interruptions matérielles (`cli`).
pub fn disable_interrupts() {
    // SAFETY: masquer les interruptions ne peut pas casser la sécurité mémoire.
    unsafe { asm!("cli", options(nomem, nostack)) }
}

/// Indique si les interruptions sont actuellement activées (flag IF).
pub fn interrupts_enabled() -> bool {
    let eflags: u32;
    // SAFETY: on empile EFLAGS puis on le dépile dans un registre : la pile
    // retrouve exactement son état initial.
    unsafe { asm!("pushfd", "pop {}", out(reg) eflags, options(nomem, preserves_flags)) };
    eflags & EFLAGS_IF != 0
}

/// Exécute `f` avec les interruptions désactivées, puis restaure l'état initial.
///
/// Sera indispensable en KFS-4 : un gestionnaire d'interruption qui essaie de
/// prendre un verrou déjà tenu par le code interrompu bloquerait le kernel.
pub fn without_interrupts<R>(f: impl FnOnce() -> R) -> R {
    let were_enabled = interrupts_enabled();
    if were_enabled {
        disable_interrupts();
    }
    let result = f();
    if were_enabled {
        // SAFETY: les interruptions étaient actives avant l'appel ; on ne fait
        // que restaurer l'état précédent.
        unsafe { asm!("sti", options(nomem, nostack)) }
    }
    result
}
