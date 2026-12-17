section .multiboot progbits alloc noexec nowrite align=4
    dd 0x1BADB002
    dd 0x00000003
    dd -(0x1BADB002 + 0x00000003)

section .bss
align 16
stack_bottom:
    resb 16384
stack_top:

section .text
global _start
extern kernel_main

_start:
    cli
    cld
    mov esp, stack_top

    ; Le `core` précompilé de Rust utilise SSE2 : on l'active (CR0.EM=0,
    ; CR0.MP=1, CR4.OSFXSR=1, CR4.OSXMMEXCPT=1).
    mov eax, cr0
    and eax, ~(1 << 2)
    or eax, 1 << 1
    mov cr0, eax
    mov eax, cr4
    or eax, (3 << 9)
    mov cr4, eax

    call kernel_main

.halt:
    hlt
    jmp .halt

section .note.GNU-stack noalloc noexec nowrite progbits