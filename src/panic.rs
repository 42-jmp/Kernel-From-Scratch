//! Gestionnaire de panique : ce qui se passe quand le kernel rencontre une
//! erreur irrécupérable (`panic!`, `assert!`, `unwrap()` sur `None`, indice
//! hors limites, dépassement d'entier…).
//!
//! Sans `std`, c'est à nous de fournir cette fonction (`#[panic_handler]`).
//! Elle :
//!   1. coupe les interruptions ;
//!   2. envoie le message sur le port série (lisible même si l'écran est cassé) ;
//!   3. affiche un écran rouge avec le message et l'emplacement dans le code ;
//!   4. arrête le processeur.
//!
//! Elle n'utilise **ni** la console **ni** aucun verrou : la panique a peut-être
//! eu lieu pendant que la console était verrouillée ou dans un état incohérent.
//! L'écran est donc dessiné directement avec [`vga::DirectWriter`].

use core::fmt::Write;
use core::panic::PanicInfo;

use crate::arch::cpu;
use crate::drivers::vga::{self, Cell, Color, ColorCode, DirectWriter};

#[panic_handler]
fn panic(info: &PanicInfo<'_>) -> ! {
    cpu::disable_interrupts();
    serial_println!("\n\x1b[91m!!! KERNEL PANIC !!!\x1b[0m {}", info);

    stop(info)
}

/// En mode test, une panique = un test raté : on quitte QEMU en échec.
#[cfg(kernel_test)]
fn stop(_info: &PanicInfo<'_>) -> ! {
    crate::testing::on_panic()
}

/// En mode normal : écran rouge, puis arrêt du processeur.
#[cfg(not(kernel_test))]
fn stop(info: &PanicInfo<'_>) -> ! {
    draw_panic_screen(info);
    cpu::halt_forever()
}

#[cfg(not(kernel_test))]
fn draw_panic_screen(info: &PanicInfo<'_>) {
    const BACKGROUND: ColorCode = ColorCode::new(Color::White, Color::Red);
    const TITLE: ColorCode = ColorCode::new(Color::Red, Color::White);
    const DIM: ColorCode = ColorCode::new(Color::LightGray, Color::Red);

    vga::registers::disable_cursor();
    vga::buffer::fill(Cell::blank(BACKGROUND));

    let mut out = DirectWriter::new(2, 4, TITLE);
    let _ = write!(out, " KERNEL PANIC ");

    out.set_color(BACKGROUND);
    let _ = write!(out, "\n\n{}\n", info.message());

    out.set_color(DIM);
    if let Some(location) = info.location() {
        let _ = write!(out, "\nat {}:{}:{}\n", location.file(), location.line(), location.column());
    }
    let _ = write!(out, "\nThe system has been halted. Details were sent to the serial port.");
}

/// Fonction de « personnalité » du déroulement de pile (*unwinding*).
///
/// Le `core` précompilé pour i686 est prévu pour dérouler la pile lors d'une
/// panique et référence donc ce symbole. Notre kernel utilise
/// `-C panic=abort` : il n'y a jamais de déroulement et cette fonction n'est
/// jamais appelée, mais l'éditeur de liens exige qu'elle existe.
#[allow(unsafe_code)] // `no_mangle` est considéré comme unsafe
#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}
