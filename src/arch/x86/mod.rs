//! Support de l'architecture x86 32 bits (i386).
//!
//! | Fichier        | Rôle                                                          |
//! |----------------|---------------------------------------------------------------|
//! | `boot.asm`     | En-tête Multiboot, pile, activation SSE, appel de Rust        |
//! | `linker.ld`    | Plan mémoire du binaire (chargé à 1 Mio)                      |
//! | [`entry`]      | Premier code Rust : reçoit les infos de GRUB                  |
//! | [`cpu`]        | Instructions spéciales (`hlt`, `cli`, EFLAGS…)                |
//! | [`port`]       | Ports d'entrée/sortie (`in` / `out`)                          |
//! | [`multiboot`]  | Lecture des informations transmises par GRUB                  |
//! | [`layout`]     | Adresses des sections du kernel (symboles du linker)          |
//! | [`power`]      | Redémarrage / extinction                                      |
//! | [`qemu`]       | Sortie de QEMU avec un code de retour (tests automatiques)    |
//!
//! Prochaines étapes prévues ici : `gdt.rs` (KFS-2), `paging.rs` (KFS-3),
//! `idt.rs` + `pic.rs` (KFS-4).

pub mod cpu;
pub mod entry;
pub mod layout;
pub mod multiboot;
pub mod port;
pub mod power;
pub mod qemu;
