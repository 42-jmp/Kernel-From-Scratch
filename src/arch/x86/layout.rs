//! Emplacement du kernel en mémoire, d'après les symboles du linker.
//!
//! `linker.ld` définit des symboles comme `__kernel_start` ou `__bss_end`.
//! Ce ne sont pas des variables : seule leur **adresse** a un sens. On ne lit
//! donc jamais leur contenu, on prend juste `&raw const SYMBOLE`.
//!
//! Utile dès KFS-2 (bornes de la pile) et surtout KFS-3 : la mémoire libre
//! commence après `__kernel_end`.

// Déclarer des symboles externes demande un bloc `unsafe extern`.
#![allow(unsafe_code)]

unsafe extern "C" {
    static __kernel_start: u8;
    static __kernel_end: u8;
    static __text_start: u8;
    static __text_end: u8;
    static __rodata_start: u8;
    static __rodata_end: u8;
    static __data_start: u8;
    static __data_end: u8;
    static __bss_start: u8;
    static __bss_end: u8;
    // Déclarés dans boot.asm.
    static stack_bottom: u8;
    static stack_top: u8;
}

/// Une zone mémoire `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    /// Première adresse de la zone.
    pub start: usize,
    /// Première adresse **après** la zone.
    pub end: usize,
}

impl Region {
    /// Taille de la zone en octets.
    pub const fn size(&self) -> usize {
        self.end - self.start
    }

    /// Indique si `address` appartient à la zone.
    pub const fn contains(&self, address: usize) -> bool {
        self.start <= address && address < self.end
    }
}

/// Plan mémoire complet du kernel chargé.
#[derive(Debug, Clone, Copy)]
pub struct KernelLayout {
    /// Tout le kernel, du premier au dernier octet (aligné sur 4 Kio).
    pub kernel: Region,
    /// Code exécutable.
    pub text: Region,
    /// Données en lecture seule (chaînes, constantes).
    pub rodata: Region,
    /// Données initialisées modifiables.
    pub data: Region,
    /// Données initialisées à zéro (dont la pile).
    pub bss: Region,
    /// Pile du kernel (déclarée dans `boot.asm`).
    pub stack: Region,
}

/// Renvoie le plan mémoire du kernel.
pub fn kernel_layout() -> KernelLayout {
    // Prendre l'adresse (`&raw const`) d'un symbole externe est sûr : on
    // ne lit jamais la mémoire qu'il désigne.
    KernelLayout {
        kernel: region(&raw const __kernel_start, &raw const __kernel_end),
        text: region(&raw const __text_start, &raw const __text_end),
        rodata: region(&raw const __rodata_start, &raw const __rodata_end),
        data: region(&raw const __data_start, &raw const __data_end),
        bss: region(&raw const __bss_start, &raw const __bss_end),
        stack: region(&raw const stack_bottom, &raw const stack_top),
    }
}

fn region(start: *const u8, end: *const u8) -> Region {
    Region { start: start as usize, end: end as usize }
}
