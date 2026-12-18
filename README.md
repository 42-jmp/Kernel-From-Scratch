# KFS — Kernel From Scratch

Un noyau de système d'exploitation pour **i386 (x86 32 bits)**, écrit en
**Rust** et en **assembleur NASM**, démarré par **GRUB**. Projet du cursus 42.

Ce dépôt contient **KFS-1** (mandatory + tous les bonus) et une base pensée pour
accueillir les projets suivants (GDT, mémoire, interruptions…).

```text
  ██╗  ██╗██████╗
  ██║  ██║╚════██╗      [  OK  ] VGA text mode 80x25, 4 virtual screens, colors, scrollback
  ███████║ █████╔╝      [  OK  ] Serial port COM1: kernel logs mirrored to the host terminal
  ╚════██║██╔═══╝       [ INFO ] Booted by GRUB 2.12
       ██║███████╗      [ INFO ] Memory: 639 KiB low, 129920 KiB high (127 MiB usable)
       ╚═╝╚══════╝      kfs-1> _
```

---

## Démarrage rapide

```bash
make          # compile le kernel et l'image bootable build/kfs.iso
make run      # lance le kernel dans QEMU (logs série dans le terminal)
make test     # lance les tests du kernel dans QEMU, sans fenêtre
make help     # toutes les commandes
```

`make` compile localement. Les outils `nasm`, `ld`, `objcopy`, `grub-mkrescue`
et `xorriso` doivent être installés. Rust est installé avec `rustup` si
nécessaire, puis la cible i686 est ajoutée (voir
[Toolchain](#toolchain-rust-32-bits)).

`make run` utilise toujours le QEMU de la machine hôte.

## Ce que fait le kernel

### Partie obligatoire

| Exigence du sujet                                   | Où                                   |
|-----------------------------------------------------|--------------------------------------|
| Bootable par GRUB, image virtuelle < 10 Mo          | `iso/grub.cfg`, `build/kfs.iso` (~2 Mo, taille vérifiée par le Makefile) |
| Boot ASM gérant l'en-tête Multiboot                 | `src/arch/x86/boot.asm`              |
| Linker script propre (pas celui de l'hôte)          | `src/arch/x86/linker.ld`             |
| Flags équivalents à `-nostdlib`, `-fno-builtin`…    | `Makefile` (section *Options de compilation*) |
| Bibliothèque de base (types, `strlen`, `strcmp`…)   | `src/klib/`                          |
| Interface avec l'écran                              | `src/drivers/vga/`, `src/console/`   |
| Afficher « 42 »                                     | `src/kmain.rs` (`print_banner`)      |
| Makefile compilant ASM + Rust et liant le tout      | `Makefile`                           |

### Bonus

| Bonus du sujet                     | Réalisation                                                       |
|------------------------------------|-------------------------------------------------------------------|
| Scroll et curseur                  | Défilement automatique, **historique de 200 lignes** par écran (PgUp/PgDn), curseur matériel |
| Couleurs                           | 16 couleurs de texte **et** de fond (clignotement désactivé), un thème par écran, `kprint_color!` |
| `printf` / `printk`                | `kprint!`, `kprintln!`, `printk!(Level, …)`, `kinfo!`, `kok!`, `kwarn!`, `kerror!`, `kdebug!` — tout le formatage Rust (`{:#x}`, `{:>8}`…) |
| Clavier                            | Pilote PS/2, Shift / Ctrl / Alt / Verr. Maj / Verr. Num, pavé numérique, flèches, F1-F12 |
| Plusieurs écrans + raccourcis      | **4 terminaux virtuels** indépendants (contenu, historique, curseur, couleurs, ligne de saisie) |

### En plus (pour gagner du temps sur la suite)

- **Ligne de saisie éditable** : ←/→, Début/Fin, Retour arrière/Suppr, Ctrl+A/E/U/K,
  Échap. Le shell de KFS-2 n'aura qu'à traiter la ligne validée (`src/shortcuts.rs`, `execute`).
- **Port série COM1** : tout ce qui s'affiche est aussi envoyé dans le terminal
  de l'hôte (copiable, conservé après un crash). `kdebug!` n'écrit que là.
- **Tests automatiques dans le kernel** : `make test` (38 tests, quelques secondes), code de
  retour exploitable en CI.
- **Écran de panique** : message, fichier et ligne, sur fond rouge + port série.
  Les dépassements d'entier et indices hors limites sont détectés.
- **Informations Multiboot** lues et copiées : RAM, carte mémoire (pour KFS-3),
  ligne de commande, nom du chargeur.
- **Plan mémoire du kernel** (`arch::layout`) : adresses des sections et de la
  pile, issues du linker script (pour KFS-2/KFS-3).
- **Débogage GDB** : `make debug` + `make gdb`, symboles conservés dans `build/kfs.elf`,
  frame pointers activés (pour l'affichage de la pile de KFS-2).
- **Documentation HTML** : `make doc`.
- **Redémarrage** (Ctrl+Alt+Suppr) et extinction sous QEMU (`power::power_off`).

## Raccourcis clavier

| Touche                        | Action                                  |
|-------------------------------|-----------------------------------------|
| F1 … F4                       | Afficher le terminal 1 … 4              |
| Alt+← / Alt+→                 | Terminal précédent / suivant            |
| PgUp / PgDn                   | Remonter / redescendre d'une demi-page  |
| Shift+↑ / Shift+↓             | Remonter / redescendre d'une ligne      |
| Ctrl+L                        | Effacer l'écran                         |
| Ctrl+Alt+Suppr                | Redémarrer                              |
| ←, →, Début, Fin, Ctrl+A/E    | Se déplacer dans la ligne               |
| Retour arrière, Suppr, Ctrl+U/K, Échap | Effacer dans la ligne          |

Le clavier est en **QWERTY (US)**. Sur un clavier AZERTY, QEMU envoie la
*position* des touches : taper `A` produit donc `q`.

## Architecture

```text
.
├── Makefile                 Compilation, image, exécution, tests, doc
├── Cargo.toml               Uniquement pour l'éditeur (rust-analyzer)
├── iso/
│   ├── grub.cfg             Menu GRUB de l'image rendue
│   └── grub-test.cfg        Menu GRUB de l'image de test
├── tools/
│   └── gdbinit              Script utilisé par `make gdb`
├── docs/                    Documentation détaillée (voir ci-dessous)
├── build/kfs.iso            Image bootable rendue (seul fichier généré versionné)
└── src/
    ├── lib.rs               Racine : réglages et liste des modules
    ├── kmain.rs             Démarrage et boucle principale
    ├── shortcuts.rs         Raccourcis clavier, traitement d'une ligne validée
    ├── printk.rs            kprint!, kprintln!, printk!, kinfo!…
    ├── panic.rs             Écran de panique
    ├── testing.rs           Mini-framework de tests (make test)
    ├── arch/x86/            Tout ce qui dépend du processeur
    │   ├── boot.asm         En-tête Multiboot, pile, SSE, appel de Rust
    │   ├── linker.ld        Plan mémoire du binaire
    │   ├── entry.rs         Premier code Rust : lit les infos de GRUB
    │   ├── multiboot.rs     Infos de démarrage (RAM, carte mémoire…)
    │   ├── layout.rs        Adresses des sections du kernel
    │   ├── port.rs          Ports d'E/S (in/out)
    │   ├── cpu.rs           hlt, cli, EFLAGS
    │   ├── power.rs         Redémarrage, extinction
    │   └── qemu.rs          Sortie de QEMU avec un code (tests)
    ├── drivers/             Un dossier/fichier par matériel
    │   ├── vga/             Écran texte : cases, couleurs, curseur, CP437
    │   ├── keyboard/        PS/2, décodage des scancodes, disposition
    │   └── serial.rs        Port série COM1
    ├── console/             Terminaux virtuels (100 % Rust sûr)
    │   ├── screen.rs        Grille, curseur, défilement, historique
    │   ├── line.rs          Ligne en cours de saisie
    │   ├── terminal.rs      Écran + invite + saisie
    │   └── mod.rs           Les 4 terminaux, rendu VGA, barre d'état
    └── klib/                Bibliothèque de base
        ├── string.rs        strlen, strcmp, strncmp, strchr, strlcpy, atoi…
        ├── fixed_str.rs     Chaîne de taille fixe compatible write!
        ├── sync.rs          Mutex (spinlock)
        └── mem.rs           memcpy, memmove, memset, memcmp
```

Pour aller plus loin :

| Document                                         | Contenu                                              |
|--------------------------------------------------|------------------------------------------------------|
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)   | Démarrage pas à pas, couches, chemin d'une touche et d'un `kprintln!` |
| [`docs/SAFE_RUST.md`](docs/SAFE_RUST.md)         | Comment le projet isole `unsafe`, et comment écrire du code sûr |
| [`docs/BUILD.md`](docs/BUILD.md)                 | Compilation Rust 32 bits, flags, linker, ISO, débogage         |
| [`docs/NEXT_STEPS.md`](docs/NEXT_STEPS.md)       | Ce qui est déjà prêt pour KFS-2, 3, 4… et où brancher le code |
| `make doc`                                       | Documentation de chaque module/fonction (HTML)       |

## Toolchain Rust 32 bits

La bibliothèque `core` **i686** est installée avec `rustup` :

```sh
rustup target add i686-unknown-linux-gnu
```

Le Makefile utilise une installation existante. Si `rustup` est absent, il
l'installe avec son installateur officiel (`curl` ou `wget` est requis), puis
exécute cette commande et utilise le sysroot de `rustc`.

Les nouvelles installations utilisent le profil `minimal` : la documentation
locale `rust-docs` est omise, mais `rustdoc` reste disponible pour `make doc`.
Ce profil peut être changé avec `RUSTUP_PROFILE=default` lors de l'installation.
Sur une installation existante, `rustup component remove rust-docs` supprime la
documentation déjà présente pour la toolchain active.

Détails dans [`docs/BUILD.md`](docs/BUILD.md).

## Commandes

| Commande        | Description                                                        |
|-----------------|--------------------------------------------------------------------|
| `make`          | Compile le kernel et l'image `build/kfs.iso`                       |
| `make run`      | Lance le kernel dans QEMU (KVM si possible), logs série dans le terminal |
| `make run-term` | Idem, mais l'écran s'affiche dans le terminal (SSH)                |
| `make test`     | Compile la version de test du kernel et l'exécute dans QEMU        |
| `make check`    | Vérifie le code sans produire de binaire (rapide)                  |
| `make doc`      | Génère la documentation HTML dans `build/doc/`                     |
| `make debug`    | Démarre QEMU en pause, en attente de GDB                           |
| `make gdb`      | Attache GDB (arrêt sur `kernel_entry`)                             |
| `make clean`    | Supprime les fichiers de compilation (garde `build/kfs.iso`)       |
| `make fclean`   | Supprime tout ce qui a été généré (dont `.toolchain/`)             |
| `make clean-rustup` | Désinstalle `rustup` et **toutes** ses toolchains               |
| `make re`       | Recompile tout                                                     |
