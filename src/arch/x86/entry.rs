//! Premier code Rust exécuté, appelé par `_start` dans `boot.asm`.
//!
//! Son seul rôle : transformer les registres bruts de GRUB en une structure
//! Rust sûre ([`BootInfo`]), puis passer la main à `crate::kmain::kmain`,
//! qui ne contient plus aucun `unsafe`.

#![allow(unsafe_code)]

use super::multiboot::BootInfo;

/// Point d'entrée Rust du kernel.
///
/// `#[unsafe(no_mangle)]` garde le nom `kernel_entry` tel quel dans le binaire
/// pour que l'assembleur puisse l'appeler ; `extern "C"` impose la convention
/// d'appel C (arguments sur la pile), celle utilisée par `boot.asm`.
#[unsafe(no_mangle)]
pub extern "C" fn kernel_entry(magic: u32, info_addr: u32) -> ! {
    // SAFETY: boot.asm transmet EAX et EBX exactement tels que GRUB les a
    // laissés, et rien n'a encore touché à la mémoire de GRUB.
    let boot_info = unsafe { BootInfo::from_raw(magic, info_addr) };
    crate::kmain::kmain(boot_info)
}
