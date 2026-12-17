#![no_std]
#![no_main]

mod io;
mod mem;
mod string;
mod sync;
mod vga;

use core::panic::PanicInfo;

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
    vga::init();
    kprintln!("42");

    io::halt_loop()
}

#[cfg(not(test))]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // Le verrou peut être détenu par le code qui vient de paniquer.
    unsafe { vga::WRITER.force_unlock() };
    vga::WRITER
        .lock()
        .set_color(vga::Color::White, vga::Color::Red);
    kprintln!("KERNEL PANIC: {}", info);

    io::halt_loop()
}
