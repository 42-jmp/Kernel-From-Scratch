//! Redémarrage et extinction de la machine.

#![allow(unsafe_code)]

use core::arch::asm;

use super::cpu;
use super::port::Port;

// SAFETY: 0x64 est le registre de statut (lecture) / commande (écriture) du
// contrôleur PS/2 ; la seule commande envoyée est le reset du CPU.
const PS2_STATUS: Port<u8> = unsafe { Port::new(0x64) };
// SAFETY: voir ci-dessus.
const PS2_COMMAND: Port<u8> = unsafe { Port::new(0x64) };
/// Commande « pulse reset line » du contrôleur PS/2 : redémarre le CPU.
const PS2_CMD_RESET: u8 = 0xFE;
/// Bit 1 du statut : le tampon d'entrée du contrôleur est plein.
const PS2_INPUT_FULL: u8 = 1 << 1;

/// Redémarre la machine.
///
/// Méthode classique : demander au contrôleur clavier de tirer la ligne RESET
/// du processeur. Si cela échoue, on provoque volontairement un *triple
/// fault*, que le matériel traite aussi comme un reset.
pub fn reboot() -> ! {
    cpu::disable_interrupts();

    // Attendre que le contrôleur soit prêt à recevoir une commande.
    for _ in 0..100_000 {
        if PS2_STATUS.read() & PS2_INPUT_FULL == 0 {
            break;
        }
        core::hint::spin_loop();
    }
    PS2_COMMAND.write(PS2_CMD_RESET);

    triple_fault()
}

/// Éteint la machine si elle tourne dans QEMU/Bochs, sinon l'arrête.
///
/// Une vraie extinction demande ACPI (hors sujet pour l'instant).
pub fn power_off() -> ! {
    // SAFETY: ports d'extinction « magiques » de QEMU (>= 2.0) et de Bochs /
    // anciens QEMU. Sur du vrai matériel ils sont sans effet.
    unsafe {
        Port::<u16>::new(0x604).write(0x2000);
        Port::<u16>::new(0xB004).write(0x2000);
    }
    cpu::halt_forever()
}

/// Charge une IDT vide puis déclenche une interruption : le CPU ne trouve
/// aucun gestionnaire, ni pour l'erreur, ni pour la double faute → reset.
fn triple_fault() -> ! {
    #[repr(C, packed)]
    struct EmptyIdt {
        limit: u16,
        base: u32,
    }
    let idt = EmptyIdt { limit: 0, base: 0 };
    // SAFETY: le but est précisément de faire redémarrer la machine ;
    // aucune instruction ne s'exécute après `int3`.
    unsafe { asm!("lidt [{}]", "int3", in(reg) &idt, options(noreturn)) }
}
