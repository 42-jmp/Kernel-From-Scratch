# Préparer la suite (KFS-2 et après)

Rien de KFS-2 n'est implémenté, mais la base a été pensée pour que chaque
projet s'ajoute à un endroit précis, sans réécrire l'existant.

## KFS-2 — GDT & pile

| À faire                                  | Où / avec quoi                                              |
|------------------------------------------|-------------------------------------------------------------|
| GDT à l'adresse `0x00000800`             | nouveau `src/arch/x86/gdt.rs` (+ `lgdt` / rechargement des segments, en asm inline) ; l'appeler au début de `kmain` |
| Segments kernel/user code, data, stack   | idem ; décrire chaque entrée avec une `struct` `#[repr(C, packed)]` |
| Afficher la pile « human-friendly »      | les **frame pointers** sont activés (`-C force-frame-pointers=yes`) et `EBP = 0` marque la fin de la chaîne (`boot.asm`). Bornes de la pile : `arch::layout::kernel_layout().stack`. Pour lire EBP : `asm!("mov {}, ebp", out(reg) ebp)` |
| `printk`                                 | déjà fait : `kprintln!`, `printk!`, `kinfo!`…               |
| Bonus : shell (`help`, `reboot`, `halt`, `stack`…) | brancher le code dans `shortcuts::execute(line)` : la ligne validée est déjà disponible (`line.as_str()`). `power::reboot()` et `power::power_off()` existent. `klib::string::parse_number("0x800")` aide pour les arguments. Penser à rappeler `console::start_input()` à la fin |

Suggestion pour le shell : nouveau module `src/shell/` (100 % sûr) avec une
table `&[(&str, fn(&[&str]))]` de commandes.

## KFS-3 — Mémoire

| Besoin                                   | Déjà disponible                                             |
|------------------------------------------|-------------------------------------------------------------|
| Quelle RAM est utilisable ?              | `BootInfo::memory_map()` (copie de la carte de GRUB), `available_memory()` |
| Où finit le kernel ?                     | `arch::layout::kernel_layout().kernel.end` (aligné sur 4 Kio) |
| Sections alignées sur des pages          | `linker.ld`                                                 |
| Kernel panic                             | `panic.rs` (écran + port série)                             |
| Tester l'allocateur                      | `make test` : ajouter un `mod tests` et l'inscrire dans `testing.rs` |

Attention : `BootInfo` est passée à `kmain` ; si l'allocateur en a besoin,
la passer en argument à son `init(&boot_info)`. Une fois la pagination
activée, garder `0xB8000` (écran) et le kernel mappés.

Après `kmalloc`, on pourra activer la crate `alloc` de Rust
(`#[global_allocator]`) et utiliser `Vec`, `String`, `Box`.

## KFS-4 — Interruptions

| Besoin                                   | Déjà disponible                                             |
|------------------------------------------|-------------------------------------------------------------|
| Pas d'accès concurrent aux globales      | tout passe par `Mutex` ; utiliser `cpu::without_interrupts` autour des verrous partagés avec un gestionnaire |
| Clavier par IRQ1                         | `Keyboard::process(byte)` est indépendant du *polling* : l'appeler depuis le gestionnaire avec `ps2::read_byte()`, et pousser les `KeyEvent` dans une file |
| Dormir entre deux touches                | remplacer `spin_loop()` par `cpu::halt()` dans `kmain::main_loop` |
| `io_wait` pour le PIC 8259               | `arch::port::io_wait()`                                     |
| `-C no-redzone`                          | déjà activé                                                 |

Nouveaux fichiers prévus : `src/arch/x86/idt.rs`, `src/arch/x86/pic.rs`,
`src/arch/x86/interrupts.asm` (points d'entrée qui sauvegardent les registres).

## Conventions à garder

- Un pilote = un dossier/fichier dans `drivers/`, sans `kprintln!` dedans.
- Tout ce qui dépend du processeur dans `arch/x86/`.
- `unsafe` uniquement dans des fichiers marqués `#![allow(unsafe_code)]`,
  chaque bloc avec `// SAFETY:` (voir [SAFE_RUST.md](SAFE_RUST.md)).
- Chaque élément public documenté (`///`) : le compilateur le vérifie
  (`#![warn(missing_docs)]`).
- Tester la logique pure dans `make test` ; garder les tests verts.
