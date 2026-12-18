//! Démarrage du kernel et boucle principale.
//!
//! Ce fichier ne contient **aucun** `unsafe` : tout le travail délicat a été
//! fait avant (`boot.asm` puis [`crate::arch::x86::entry`]).
//!
//! ```text
//!   GRUB ─► _start (boot.asm) ─► kernel_entry (entry.rs) ─► kmain (ici)
//! ```

use crate::arch::layout::kernel_layout;
use crate::arch::multiboot::{BootError, BootInfo};
use crate::console::{self, SCREEN_COUNT};
use crate::drivers::keyboard;
use crate::drivers::serial;
use crate::drivers::vga::Color;
use crate::shortcuts;

/// Fonction principale du kernel, appelée une fois au démarrage.
pub(crate) fn kmain(boot: Result<BootInfo, BootError>) -> ! {
    // 1. Initialisation des périphériques, du plus simple au plus complexe.
    let serial_ready = serial::init();
    console::init();
    keyboard::init();

    start(boot, serial_ready)
}

/// Version de test du kernel (`make test`) : lance les tests, puis quitte QEMU.
#[cfg(kernel_test)]
fn start(_boot: Result<BootInfo, BootError>, _serial_ready: bool) -> ! {
    crate::testing::run()
}

/// Version normale du kernel.
#[cfg(not(kernel_test))]
fn start(boot: Result<BootInfo, BootError>, serial_ready: bool) -> ! {
    // 2. Affichage du démarrage.
    print_banner();
    report_devices(serial_ready);
    match &boot {
        Ok(info) => report_boot_info(info),
        Err(error) => kerror!("Multiboot: {error}"),
    }
    print_help();
    print_screen_headers();

    // 3. Attente des touches.
    console::start_input_everywhere();
    main_loop()
}

/// Boucle infinie : lit le clavier et réagit aux touches.
///
/// Sans interruptions (KFS-4), on interroge le clavier en permanence
/// (*polling*). Le CPU tourne donc à 100 % ; ce sera corrigé quand l'IRQ du
/// clavier permettra d'utiliser `hlt` pour dormir entre deux touches.
fn main_loop() -> ! {
    loop {
        match keyboard::poll() {
            Some(event) => shortcuts::handle(event),
            None => core::hint::spin_loop(),
        }
    }
}

/// Le « 42 » demandé par le sujet, en grand.
///
/// Tout l'écran d'accueil (bannière + messages + aide + invite) tient dans
/// les 24 lignes : le « 42 » reste visible sans défiler.
fn print_banner() {
    const BANNER: [&str; 6] = [
        "  ██╗  ██╗██████╗ ",
        "  ██║  ██║╚════██╗",
        "  ███████║ █████╔╝",
        "  ╚════██║██╔═══╝ ",
        "       ██║███████╗",
        "       ╚═╝╚══════╝",
    ];
    for line in BANNER {
        kprint_color!(Color::LightCyan, "{line}\n");
    }
    kprintln!();
    kprint_color!(Color::White, "  Kernel From Scratch @ 42");
    kprintln!("  -  KFS-1 · i386 · Rust\n");
}

fn report_devices(serial_ready: bool) {
    kok!("VGA text mode 80x25, {} virtual screens, colors, scrollback", SCREEN_COUNT);
    if serial_ready {
        kok!("Serial port COM1: kernel logs mirrored to the host terminal");
    } else {
        kwarn!("Serial port COM1 not found: logs only on screen");
    }
}

fn report_boot_info(info: &BootInfo) {
    if let Some(name) = info.bootloader() {
        kinfo!("Booted by {name}");
    }
    if !info.cmdline().is_empty() {
        kinfo!("Command line: {}", info.cmdline());
    }

    kok!("PS/2 keyboard, layout {}", keyboard::layout().name);

    if let Some(memory) = info.basic_memory() {
        kinfo!(
            "Memory: {} KiB low, {} KiB high ({} MiB usable in {} regions)",
            memory.lower_kib,
            memory.upper_kib,
            info.available_memory() / (1024 * 1024),
            info.memory_map().len()
        );
    }
    for region in info.memory_map() {
        kdebug!("  mmap {:#012x} - {:#012x}  {}", region.base, region.end(), region.kind.name());
    }

    let kernel = kernel_layout();
    kinfo!(
        "Kernel at {:#010x} - {:#010x} ({} KiB), stack {} KiB",
        kernel.kernel.start,
        kernel.kernel.end,
        kernel.kernel.size() / 1024,
        kernel.stack.size() / 1024
    );
    kdebug!("  .text   {:#010x} - {:#010x}", kernel.text.start, kernel.text.end);
    kdebug!("  .rodata {:#010x} - {:#010x}", kernel.rodata.start, kernel.rodata.end);
    kdebug!("  .data   {:#010x} - {:#010x}", kernel.data.start, kernel.data.end);
    kdebug!("  .bss    {:#010x} - {:#010x}", kernel.bss.start, kernel.bss.end);
}

fn print_help() {
    kprintln!();
    kprint_color!(Color::Yellow, "  Shortcuts\n");
    kprintln!("    F1-F4, Alt+Left/Right    switch virtual screen");
    kprintln!("    PgUp/PgDn, Shift+Up/Down scroll the history");
    kprintln!("    Ctrl+L                   clear the screen");
    kprintln!("    Ctrl+Alt+Del             reboot");
    kprintln!("    Left/Right, Home/End, Backspace/Del, Ctrl+A/E/U/K  edit the line");
}

/// Un petit en-tête sur chaque terminal secondaire.
fn print_screen_headers() {
    for index in 1..SCREEN_COUNT {
        console::print_on(
            index,
            format_args!(
                "Virtual screen {} - its own history, cursor and colors.\n\
                 Press F1 to go back to the boot messages.\n\n",
                index + 1
            ),
        );
    }
}
