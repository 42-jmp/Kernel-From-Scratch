# Compilation, image et débogage

## 1. Les étapes

```text
 src/arch/x86/boot.asm ──nasm -f elf32──► build/boot.o ──────┐
                                                             ├─ ld -T linker.ld ─► build/kfs.elf
 src/lib.rs (+ modules) ──rustc──► build/libkernel.a ────────┘          │
                                                            objcopy --strip-all
                                                                        ▼
                         iso/grub.cfg ──► grub-mkrescue ◄────── build/kfs.bin
                                               │
                                               ▼
                                         build/kfs.iso
```

- `kfs.elf` garde les symboles et les infos de débogage → pour GDB.
- `kfs.bin` est la même chose sans symboles → c'est lui qui va dans l'ISO.
- `make` ne recompile que ce qui a changé : rustc écrit la liste des fichiers
  `.rs` utilisés dans `build/libkernel.d`, que le Makefile inclut.

## 2. Rust sans système d'exploitation

On appelle `rustc` directement (pas Cargo), avec la cible
`i686-unknown-linux-gnu` : c'est une cible 32 bits x86 dont la bibliothèque
`core` existe précompilée. Le kernel n'utilise **rien** de Linux : seulement
`core` (pas `std`, pas `alloc`), et l'édition des liens est faite par nous.

| Option rustc                  | Rôle                                                         |
|-------------------------------|--------------------------------------------------------------|
| `--crate-type staticlib`      | Produit une archive `.a` que `ld` liera avec `boot.o`        |
| `-C panic=abort`              | Pas de déroulement de pile (≈ `-fno-exceptions`)             |
| `-C relocation-model=static`  | Code à adresse fixe (le kernel est chargé à 1 Mio)           |
| `-C no-redzone=yes`           | Pas de « zone rouge » sous la pile (indispensable dès qu'il y aura des interruptions) |
| `-C force-frame-pointers=yes` | Chaque fonction sauvegarde EBP : permet de remonter la pile (KFS-2) |
| `-C overflow-checks=yes`      | Un dépassement d'entier provoque une panique au lieu d'un bug silencieux |
| `-C debug-assertions=yes`     | Active les `debug_assert!`                                   |
| `-C debuginfo=2`              | Infos de débogage pour GDB (retirées de `kfs.bin`)           |
| `-C opt-level=2`              | Optimisations (le code non optimisé est très lent)           |

Équivalents des options C du sujet :

| Sujet (C/C++)           | Ici                                                            |
|-------------------------|----------------------------------------------------------------|
| `-nostdlib`, `-nodefaultlibs` | `#![no_std]` + `ld -nostdlib` : aucune bibliothèque de l'hôte |
| `-fno-builtin`          | `memcpy`, `memset`… sont **nos** fonctions (`src/klib/mem.rs`) |
| `-fno-exceptions`       | `-C panic=abort`                                               |
| `-fno-rtti`             | Rust n'a pas de RTTI                                           |
| `-fno-stack-protector`  | rustc n'ajoute pas de stack protector                          |

### Deux détails du `core` précompilé

- Il contient des instructions **SSE2** : `boot.asm` active SSE (CR0/CR4)
  avant d'appeler Rust, sinon : exception « invalid opcode » → reboot.
- Il est prévu pour dérouler la pile et référence `rust_eh_personality` :
  `panic.rs` en fournit une version vide (jamais appelée avec `panic=abort`).

## 3. Toolchain Rust 32 bits

`rustc --print sysroot` indique où rustc cherche `core`. Si
`<sysroot>/lib/rustlib/i686-unknown-linux-gnu/lib/libcore-*.rlib` existe
(rustup), il est utilisé. Sinon, la cible `toolchain` du Makefile :

1. installe `rustup` avec son installateur officiel s'il est absent (`curl`
   ou `wget` est alors requis) ;
2. ajoute la cible avec `rustup target add i686-unknown-linux-gnu`.

Le profil est défini par `RUSTUP_PROFILE` (`minimal` par défaut), ce qui omet
`rust-docs` sans retirer `rustdoc`.

Le Makefile redétecte ensuite la cible et passe le sysroot correspondant à
rustc avec `--sysroot`.

Après une mise à jour de rustc sur la machine : `make fclean && make`.

## 4. Le linker script (`src/arch/x86/linker.ld`)

- `ENTRY(_start)` : point d'entrée lu par GRUB.
- `. = 1M` : le kernel commence à 1 Mio.
- `.multiboot` en premier : GRUB cherche l'en-tête dans les 8 premiers Kio.
- Sections alignées sur 4 Kio (une page) : utile pour la pagination (KFS-3).
- Symboles `__kernel_start`, `__text_start`, …, `__kernel_end` : lus depuis
  Rust (`arch::layout`).

## 5. L'image ISO

`grub-mkrescue` fabrique un CD bootable contenant GRUB, `boot/kfs.bin` et
`boot/grub/grub.cfg`. Les options `--compress=xz --fonts= --locales=
--themes=` retirent le superflu : l'image fait ~2 Mo. Le Makefile **refuse**
une image de plus de 10 Mo (limite du sujet).

## 6. Débogage

### Port série

`make run` lance QEMU avec `-serial stdio` : tout ce que le kernel affiche
(et les `kdebug!`) apparaît aussi dans le terminal. En cas de panique, le
message y reste même si la machine redémarre.

### GDB

```bash
make debug        # terminal 1 : QEMU démarre en pause
make gdb          # terminal 2 : GDB s'attache et s'arrête sur kernel_entry
```

Commandes utiles : `continue`, `next`, `step`, `bt` (pile d'appels),
`info registers`, `x/16xw $esp` (16 mots de la pile),
`break kernel::kmain::kmain`, `print variable`.

### Moniteur QEMU

Dans la fenêtre QEMU, Ctrl+Alt+2 ouvre le moniteur : `info registers`,
`xp /16xw 0xb8000`, `sendkey ctrl-alt-delete`… (Ctrl+Alt+1 pour revenir).
