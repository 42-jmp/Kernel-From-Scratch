# Architecture du kernel

## 1. Du bouton « power » à `kprintln!`

```text
 BIOS ─► GRUB ─► _start ─► kernel_entry ─► kmain ─► main_loop
                 (asm)     (Rust, unsafe)  (Rust sûr)
```

1. **BIOS** : initialise la machine et lance GRUB depuis l'ISO.
2. **GRUB** cherche l'en-tête *Multiboot* (3 mots de 32 bits : magic, flags,
   checksum) dans les 8 premiers Kio de `kfs.bin`, charge le fichier ELF à
   1 Mio, passe en **mode protégé 32 bits** (segments à plat, pas de
   pagination, interruptions coupées) puis saute sur `_start` avec
   `EAX = 0x2BADB002` et `EBX = adresse de multiboot_info`.
3. **`_start`** (`src/arch/x86/boot.asm`) :
   - installe une pile de 32 Kio (`stack_bottom` → `stack_top`, dans `.bss`) ;
   - met `EBP = 0`, pour marquer la fin de la chaîne des frames (affichage
     de la pile en KFS-2) ;
   - active SSE (le `core` précompilé de Rust en contient) ;
   - aligne la pile sur 16 octets (ABI i386) et appelle
     `kernel_entry(magic, info)`.
4. **`kernel_entry`** (`src/arch/x86/entry.rs`) : seul code qui lit la
   mémoire de GRUB. Il copie tout dans une structure Rust (`BootInfo`) et
   appelle `kmain`.
5. **`kmain`** (`src/kmain.rs`, sans `unsafe`) : initialise le port série,
   la console et le clavier, affiche « 42 » et les infos de démarrage, puis
   entre dans la boucle principale.
6. **`main_loop`** : lit le clavier en boucle (*polling*, faute
   d'interruptions avant KFS-4) et transmet chaque touche à
   `shortcuts::handle`.

## 2. Les couches

```text
 ┌───────────────────────────────────────────────────────────┐
 │ kmain · shortcuts · panic · printk          (Rust sûr)    │  logique du kernel
 ├───────────────────────────────────────────────────────────┤
 │ console : terminaux, historique, saisie     (Rust sûr)    │  « tty »
 ├───────────────────────────────────────────────────────────┤
 │ drivers : vga · keyboard · serial    (unsafe aux bords)   │  matériel
 ├───────────────────────────────────────────────────────────┤
 │ arch/x86 : port · cpu · multiboot · boot.asm  (unsafe)    │  processeur
 │ klib : string · fixed_str · sync · mem                    │  bibliothèque
 └───────────────────────────────────────────────────────────┘
```

Règle : une couche n'utilise que les couches **en dessous** d'elle.
- Un pilote ne fait jamais `kprintln!` : il renvoie des valeurs ou des
  erreurs, c'est l'appelant qui décide quoi afficher.
- La console ne connaît pas les ports d'E/S : elle appelle
  `vga::buffer::write` et `vga::registers::move_cursor`.

## 3. Le chemin d'un `kprintln!("RAM : {} Mio", n)`

```text
 kprintln!  ──► printk::_print(format_args!(...))
                   ├──► serial::write_fmt  ──► port 0x3F8 ──► terminal de l'hôte
                   └──► console::print
                          ├─ CONSOLE.lock()                  (Mutex global)
                          ├─ terminal.suspend_input()        (retire l'invite)
                          ├─ screen.write_fmt(args)          (écrit en RAM, défile)
                          ├─ terminal.resume_input()         (redessine l'invite)
                          └─ console.render()                (copie les cases modifiées
                                                              vers 0xB8000 + curseur)
```

Points importants :
- **Le formatage ne demande aucune allocation** : `format_args!` et
  `core::fmt` fonctionnent sans tas.
- Chaque écran est gardé **en RAM** (24 lignes visibles + 200 d'historique).
  L'écran VGA n'est qu'une *copie* de l'écran actif. Changer d'écran = recopier
  un autre tableau.
- `render` compare avec la dernière image affichée (`frame`) et n'écrit que
  les cases qui ont changé : sous QEMU/KVM, chaque écriture dans la mémoire
  vidéo coûte cher.
- Les écrans (~150 Kio en tout) sont **tous à zéro** à la compilation, donc
  dans `.bss` : ils ne prennent aucune place dans le binaire (49 Kio).

## 4. Le chemin d'une touche

```text
 touche « → »
   │  le clavier envoie 0xE0 0x4D
   ▼
 drivers/keyboard/ps2.rs        read_byte() : lit le port 0x60 si le bit 0 de 0x64 est à 1
   ▼
 drivers/keyboard/scancode.rs   Decoder::feed : 0xE0 puis 0x4D ⇒ Extended(0x4D), pressée
   ▼
 drivers/keyboard/mod.rs        Keyboard::process : modificateurs + disposition
                                ⇒ KeyEvent { key: Key::Right, mods: {alt: false, …} }
   ▼
 shortcuts.rs                   raccourci ? (Alt+→ = écran suivant) sinon ↓
   ▼
 console/terminal.rs            handle_key : déplace le curseur dans la ligne
   ▼
 console/mod.rs                 render
```

Quand Entrée est pressée, `Terminal::handle_key` renvoie la ligne (`Line`) ;
`shortcuts::execute` la reçoit. **C'est là que se branchera le shell de KFS-2.**

## 5. Mémoire au démarrage

| Adresse               | Contenu                                         |
|-----------------------|-------------------------------------------------|
| `0x00000` – `0x9FFFF` | RAM basse (640 Kio), dont structures de GRUB    |
| `0xB8000`             | Mémoire vidéo du mode texte (80 × 25 × 2 octets)|
| `0xF0000` – `0xFFFFF` | BIOS                                            |
| `0x100000` (1 Mio)    | Le kernel : `.multiboot`, `.text`, `.rodata`, `.data`, `.bss` (pile + écrans) |
| `__kernel_end` → …    | RAM libre (à gérer en KFS-3)                    |

Les adresses exactes sont affichées au démarrage (`kdebug!` sur le port
série) et accessibles via `arch::layout::kernel_layout()`. La carte complète
de la RAM est dans `BootInfo::memory_map()`.

## 6. Tests

`make test` compile le kernel avec `--cfg kernel_test`. Dans cette version,
`kmain` appelle `testing::run()` au lieu d'afficher l'écran d'accueil :

1. chaque test est une fonction qui panique en cas d'échec ;
2. les résultats sont écrits sur le port série ;
3. le kernel quitte QEMU via le périphérique `isa-debug-exit` (port `0xF4`)
   avec le code 33 (succès) ou 35 (échec) ; une panique = échec.

Les tests sont **à côté du code testé** (`mod tests` en bas de chaque fichier)
et enregistrés dans `src/testing.rs` (`SUITES`). Tout ce qui ne touche pas au
matériel (décodage clavier, historique, édition de ligne, chaînes…) est testé.
