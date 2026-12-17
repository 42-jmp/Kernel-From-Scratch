#![no_std]
#![no_main]

use core::panic::PanicInfo;

const VGA_TEXT_BUFFER: *mut u16 = 0xb8000 as *mut u16;
const WHITE_ON_BLACK: u16 = 0x0f00;

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main() -> ! {
    unsafe {
        VGA_TEXT_BUFFER.write_volatile(WHITE_ON_BLACK | b'4' as u16);
        VGA_TEXT_BUFFER.add(1).write_volatile(WHITE_ON_BLACK | b'2' as u16);
    }

    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)) }
    }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}
