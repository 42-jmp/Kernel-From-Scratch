/*
 * linker.ld — Plan mémoire du kernel (utilisé par GNU ld, jamais celui de l'hôte)
 *
 * Le kernel est chargé à 1 Mio (0x00100000) : en dessous se trouvent la
 * mémoire conventionnelle, le BIOS et la mémoire vidéo (0xB8000).
 *
 * Chaque section est alignée sur 4 Kio (taille d'une page) : KFS-3 pourra
 * ainsi protéger le code en lecture seule, les données en non-exécutable…
 *
 * Les symboles `__*_start` / `__*_end` sont lus depuis Rust
 * (src/arch/x86/layout.rs) pour connaître l'emplacement du kernel en mémoire.
 * `__kernel_end` sera le point de départ de l'allocateur physique (KFS-3).
 */

OUTPUT_FORMAT(elf32-i386)
OUTPUT_ARCH(i386)
ENTRY(_start)

SECTIONS
{
    . = 1M;
    __kernel_start = .;

    /* En-tête Multiboot en premier : GRUB le cherche dans les 8 premiers Kio. */
    .multiboot ALIGN(4K) : { KEEP(*(.multiboot)) }

    .text ALIGN(4K) : {
        __text_start = .;
        *(.text .text.*)
        __text_end = .;
    }

    .rodata ALIGN(4K) : {
        __rodata_start = .;
        *(.rodata .rodata.*)
        __rodata_end = .;
    }

    .data ALIGN(4K) : {
        __data_start = .;
        *(.data .data.*)
        __data_end = .;
    }

    .bss ALIGN(4K) : {
        __bss_start = .;
        *(COMMON)
        *(.bss .bss.*)
        __bss_end = .;
    }

    . = ALIGN(4K);
    __kernel_end = .;

    /* Sections inutiles pour un kernel (commentaires du compilateur…). */
    /DISCARD/ : {
        *(.comment)
        *(.note .note.*)
    }
}
