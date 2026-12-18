; =============================================================================
;  boot.asm — Point d'entrée du kernel (premier code exécuté après GRUB)
; =============================================================================
;
;  GRUB charge le binaire ELF en mémoire, passe le processeur en mode protégé
;  32 bits (segments « à plat », pagination désactivée, interruptions coupées)
;  puis saute sur `_start` avec :
;
;      EAX = 0x2BADB002          (magic : « c'est bien un chargeur Multiboot »)
;      EBX = adresse physique de la structure `multiboot_info`
;
;  Notre travail ici est minimal :
;      1. fournir l'en-tête Multiboot (sinon GRUB refuse de charger le kernel) ;
;      2. installer une pile (Rust en a besoin pour appeler des fonctions) ;
;      3. activer SSE (le `core` précompilé de Rust contient des instructions SSE2) ;
;      4. appeler `kernel_entry(magic, info)` écrit en Rust (src/arch/x86/entry.rs).
;
;  Tout le reste est fait en Rust.
; =============================================================================

; --- En-tête Multiboot 1 ------------------------------------------------------
; Spécification : https://www.gnu.org/software/grub/manual/multiboot/multiboot.html

MB_MAGIC     equ 0x1BADB002          ; valeur magique attendue par GRUB
MB_ALIGN     equ 1 << 0              ; aligner les modules sur 4 Kio
MB_MEMINFO   equ 1 << 1              ; demander les infos mémoire (mem_*, mmap)
MB_FLAGS     equ MB_ALIGN | MB_MEMINFO
MB_CHECKSUM  equ -(MB_MAGIC + MB_FLAGS) ; magic + flags + checksum doit valoir 0

; Taille de la pile du kernel. 32 Kio est largement suffisant pour KFS-1 ;
; KFS-2 (GDT) pourra la redéclarer dans son propre segment.
KERNEL_STACK_SIZE equ 32 * 1024

; L'en-tête doit se trouver dans les 8 premiers Kio du fichier : le linker
; script (linker.ld) place la section `.multiboot` tout au début.
section .multiboot progbits alloc noexec nowrite align=4
    dd MB_MAGIC
    dd MB_FLAGS
    dd MB_CHECKSUM

; --- Pile ---------------------------------------------------------------------
; `.bss` est une zone remplie de zéros qui ne prend pas de place dans le binaire.
; Les symboles sont globaux pour que Rust (et plus tard l'outil d'affichage de
; la pile demandé par KFS-2) puissent connaître ses bornes.
section .bss
align 16
global stack_bottom
global stack_top
stack_bottom:
    resb KERNEL_STACK_SIZE
stack_top:                            ; la pile x86 descend : on part du haut

; --- Code ---------------------------------------------------------------------
section .text
global _start
extern kernel_entry                   ; défini en Rust

_start:
    cli                               ; pas d'IDT pour l'instant : aucune interruption
    cld                               ; convention C/Rust : direction flag à 0

    mov esp, stack_top                ; installe la pile
    xor ebp, ebp                      ; EBP = 0 marque la fin de la chaîne des
                                      ; frames (utile pour remonter la pile, KFS-2)

    ; On sauvegarde les registres de GRUB avant d'utiliser EAX/EBX.
    mov edi, eax                      ; EDI = magic
    mov esi, ebx                      ; ESI = adresse multiboot_info

    ; --- Activation de SSE --------------------------------------------------
    ; Le `core` de Rust livré pour i686 est compilé avec SSE2. Sans ces lignes,
    ; la première instruction SSE (ex. dans le formatage) provoque une
    ; exception « invalid opcode », donc un triple fault et un reboot.
    mov eax, cr0
    and eax, ~(1 << 2)                ; CR0.EM = 0 : pas d'émulation FPU
    or  eax, 1 << 1                   ; CR0.MP = 1 : coprocesseur présent
    mov cr0, eax
    mov eax, cr4
    or  eax, (1 << 9) | (1 << 10)     ; CR4.OSFXSR + CR4.OSXMMEXCPT
    mov cr4, eax
    fninit                            ; état FPU propre

    ; --- Appel de Rust : kernel_entry(magic, info) ----------------------------
    ; Convention cdecl : arguments empilés de droite à gauche.
    ; L'ABI i386 System V exige ESP aligné sur 16 octets au moment du `call`
    ; (certaines instructions SSE plantent sinon). ESP vaut stack_top (aligné),
    ; on retire 8 octets puis on empile 2 × 4 octets => aligné.
    sub esp, 8
    push esi                          ; 2e argument : info
    push edi                          ; 1er argument : magic
    call kernel_entry                 ; ne doit jamais revenir (type `!` en Rust)

    ; Filet de sécurité si jamais kernel_entry revenait.
.hang:
    cli
    hlt
    jmp .hang

; Indique au linker que la pile n'a pas besoin d'être exécutable.
section .note.GNU-stack noalloc noexec nowrite progbits
