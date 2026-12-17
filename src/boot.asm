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
    call kernel_main

.halt:
    hlt
    jmp .halt

section .note.GNU-stack noalloc noexec nowrite progbits