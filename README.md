# KFS — Kernel From Scratch

Développement d'un noyau de système d'exploitation en Rust et en assembleur x86 32 bits, dans le cadre du cursus de l'école 42.

---

## Sommaire

- Présentation
- Stack technique
- Choix techniques
- Architecture du projet
- Environnement de développement
- Fonctionnement du kernel
- Système de compilation
- Virtualisation
- Avancement

## Présentation

Kernel From Scratch est un projet visant à comprendre le fonctionnement interne d'un système d'exploitation en développant progressivement notre propre kernel.

Contrairement à une application classique, notre kernel ne repose pas sur un système d'exploitation existant. Il fonctionne directement sur le matériel : c'est ce que l'on appelle le développement **bare metal**.

## Stack technique

| Technologie | Rôle |
|---|---|
| Rust | Développement du kernel |
| NASM | Initialisation bas niveau |
| x86 32 bits | Architecture cible |
| GRUB | Chargement du kernel |
| Multiboot | Protocole de démarrage |
| GNU ld | Édition des liens |
| GNU Make | Automatisation de la compilation |
| QEMU | Émulation de la machine |
| KVM | Accélération matérielle |
| xorriso | Génération de l'image ISO |

## Choix techniques

### Rust

Rust permet de bénéficier de garanties de sécurité mémoire sans garbage collector.

Ses principaux avantages pour le développement d'un kernel sont :

- **Ownership** : gestion de la propriété des données.
- **Borrowing** : contrôle des références et des emprunts.
- **Lifetimes** : vérification de la durée de vie des références.
- **Type safety** : détection de nombreuses erreurs à la compilation.
- **Zero-cost abstractions** : utilisation d'abstractions sans surcoût systématique à l'exécution.

Certaines opérations matérielles nécessiteront l'utilisation de `unsafe`. Notre objectif est de limiter ces opérations et de les encapsuler derrière des interfaces sûres.

### Assembleur

L'assembleur permet d'interagir directement avec le processeur et de préparer l'environnement nécessaire à l'exécution du kernel Rust.

### GNU Make

Le projet utilise GNU Make plutôt que Cargo comme système de compilation principal.

Ce choix permet de centraliser la compilation Rust, l'assemblage, l'édition des liens et la génération de l'image bootable.

Cargo reste facultatif et peut être utilisé pour faciliter le développement dans un éditeur compatible avec rust-analyzer.

## Architecture du projet

```text
Kernel-From-Scratch/
├── src/
│   ├── boot.asm         # Démarrage assembleur
│   ├── main.rs          # Point d'entrée du kernel et gestionnaire de panique
│   ├── vga.rs           # Interface écran (VGA 80×25, curseur, défilement, couleurs)
│   ├── io.rs            # Ports d'entrée/sortie et arrêt du processeur
│   ├── sync.rs          # Verrou actif (`Mutex`)
│   ├── string.rs        # Helpers de chaînes (`strlen`, `strcmp`, `strncmp`)
│   └── mem.rs           # `memcpy`, `memmove`, `memset`, `memcmp` exigés par le compilateur
├── grub/grub.cfg        # Configuration de démarrage GRUB
├── .toolchain/          # Bibliothèques Rust 32 bits
├── .gitignore           # Exclusions Git
├── .dockerignore        # Exclusions du contexte Docker
├── Cargo.lock           # Verrouillage des dépendances
├── Cargo.toml           # Configuration Rust
├── Dockerfile           # Environnement de compilation
├── linker.ld            # Organisation du kernel en mémoire
├── Makefile             # Système de compilation
└── README.md            # Documentation
```

Les dossiers `target/` et `.toolchain/` ne sont pas versionnés. Dans `build/`, seule l'image `kfs.iso` est versionnée, car le sujet exige de rendre une image virtuelle de moins de 10 Mo (elle fait environ 1,6 Mo).

## Environnement de développement

### Avec Docker

Seuls Docker et Make sont nécessaires sur la machine hôte : Rust, Cargo, la
cible Rust 32 bits et les outils de compilation sont installés dans l'image.
QEMU et KVM restent sur l'hôte.

Depuis la racine du projet, compiler avec Docker :

```bash
make
```

Cette commande construit automatiquement l'image et conserve les fichiers
générés dans le dépôt. Pour construire uniquement l'image :

```bash
make setup
```

Pour vérifier le code Rust sans installer Cargo sur l'hôte :

```bash
make check
```

Sur un hôte SELinux, ajouter si nécessaire `DOCKER_MOUNT_FLAGS=:z` à la
commande. Podman est également pris en charge, y compris lorsque `docker` est
un alias de Podman.

L'ISO générée dans `build/kfs.iso` peut être lancée sur l'hôte avec `make run`.
Le kernel minimal affiche `42` en haut à gauche de l'écran.

### Prérequis sans Docker

Pour compiler directement sur l'hôte, utiliser `make KFS_LOCAL=1`. Les outils
suivants sont alors nécessaires :

- `make`
- `rustc`
- `nasm`
- `ld`
- `grub2-mkrescue` ou `grub-mkrescue`
- `xorriso`
- `qemu-system-i386`

La récupération automatique des bibliothèques Rust nécessite également `dnf`, `curl`, `rpm2cpio` et `cpio`.

Cargo et Rustup ne sont pas nécessaires à la compilation.

### Compilation Rust en 32 bits

Le compilateur Rust disponible sur notre machine de développement possède initialement uniquement les bibliothèques compilées pour l'architecture x86_64.

Cependant, notre kernel doit fonctionner en 32 bits.

La cible `i686-unknown-linux-gnu` est reconnue par le compilateur, mais sa bibliothèque `core` est initialement absente.

Cela provoque l'erreur suivante :

```text
error[E0463]: can't find crate for `core`
```

### Solution retenue

Le Makefile récupère les bibliothèques Rust 32 bits depuis les dépôts Fedora accessibles à l'école.

Le paquet RPM correspondant à la version du compilateur est téléchargé puis extrait localement dans `.toolchain/`.

Aucun paquet n'est installé sur le système.

```text
.toolchain/
└── usr/
    └── lib/
        └── rustlib/
            └── i686-unknown-linux-gnu/
                └── lib/
```

Le compilateur utilise ensuite ce dossier comme `sysroot`, c'est-à-dire comme emplacement de recherche de ses bibliothèques.

Cette approche permet de conserver les bibliothèques dans le goinfre et d'éviter l'installation d'une toolchain Rust complète.

La cible Linux est utilisée comme base de compilation 32 bits. Le kernel ne doit cependant dépendre d'aucun service Linux. La compatibilité bare metal complète reste à valider.

## Fonctionnement du kernel

### Rust — `src/main.rs`

Le fichier `main.rs` définit l'environnement minimal nécessaire au développement d'un kernel en Rust : attributs `no_std`/`no_main`, déclaration des modules, point d'entrée `kernel_main` appelé par l'assembleur, et gestionnaire de panique. Les extraits ci-dessous expliquent les attributs de base.

```rust
#![no_std]
#![no_main]

use core::panic::PanicInfo;

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}
```

### `#![no_std]`

Désactive l'utilisation automatique de la bibliothèque standard Rust.

Un programme classique utilise les services du système d'exploitation pour accéder aux fichiers, au réseau, aux threads ou encore à la mémoire dynamique.

Dans notre kernel, ces services n'existent pas encore.

Rust possède trois bibliothèques principales :

| Bibliothèque | Fonctionnalités |
|---|---|
| `core` | Types fondamentaux, traits, itérateurs, `Option`, `Result` |
| `alloc` | Allocation dynamique, `Vec`, `String`, `Box` |
| `std` | Services système, fichiers, réseau, threads |

Nous utilisons uniquement `core` pour le moment.

Les mécanismes de sécurité du langage restent disponibles malgré l'absence de `std`.

### `#![no_main]`

Désactive le point d'entrée Rust conventionnel.

Dans un programme classique, un environnement de démarrage prépare l'exécution avant d'appeler la fonction `main()`.

Notre kernel ne dispose pas de cet environnement.

Le démarrage est assuré par notre propre code assembleur, qui appelle
`kernel_main` après avoir initialisé la pile.

### `PanicInfo`

```rust
use core::panic::PanicInfo;
```

Importe une structure contenant les informations relatives à une panique Rust.

Une panique peut notamment être déclenchée lorsqu'un programme tente d'accéder à un élément situé en dehors des limites d'un tableau.

### `#[cfg(not(test))]`

Directive de compilation conditionnelle.

Elle indique que le gestionnaire de panique doit uniquement être compilé en dehors du mode test.

Cela permet notamment d'éviter un conflit avec le gestionnaire fourni par l'environnement de tests standard.

La prise en charge complète des tests du kernel reste à implémenter.

### `#[panic_handler]`

Indique au compilateur quelle fonction doit être exécutée lorsqu'une panique Rust survient.

Puisque nous n'utilisons pas `std`, nous devons fournir notre propre gestionnaire.

```rust
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}
```

| Élément | Signification |
|---|---|
| `_info` | Informations relatives à la panique, actuellement inutilisées |
| `&PanicInfo` | Référence immuable |
| `-> !` | Type indiquant que la fonction ne retourne jamais |
| `loop {}` | Boucle infinie empêchant la poursuite normale de l'exécution |

Cette version simplifiée est celle d'un kernel minimal. L'implémentation réelle est décrite plus bas (section « Gestionnaire de panique »).

### Interface écran — `src/vga.rs`

Le module `vga` gère le mode texte VGA (80×25, mémoire à l'adresse `0xb8000`) :

- `Color` et `ColorCode` : 16 couleurs de texte et de fond.
- `Writer` : écriture de caractères et de chaînes, retours à la ligne (`\n`, `\r`, `\t`, retour arrière), défilement automatique quand l'écran est plein, curseur matériel mis à jour via les ports `0x3d4`/`0x3d5`.
- Accès à la mémoire vidéo uniquement par lectures/écritures volatiles, pour que le compilateur ne les supprime ni ne les réordonne.
- `Writer` est protégé par un `Mutex` (`vga::WRITER`), et implémente `core::fmt::Write`, ce qui donne les macros `kprint!` et `kprintln!` avec le formatage de `core`.

```rust
kprintln!("42");
kprintln!("Hello {}", "kernel");
```

L'écran est initialisé par `vga::init()`, appelée depuis `kernel_main`.

### Helpers — `src/string.rs` et `src/mem.rs`

- `string.rs` : `strlen`, `strcmp`, `strncmp` pour les chaînes C, et leurs équivalents sûrs sur tranches.
- `mem.rs` : `memcpy`, `memmove`, `memset`, `memcmp`. Sans libc, LLVM génère pourtant des appels à ces fonctions (copies de structures, formatage…). Elles sont écrites avec des accès volatils pour éviter que LLVM ne retransforme les boucles en appels récursifs.

### Gestionnaire de panique

En cas de panique, le kernel affiche `KERNEL PANIC` avec le message et l'emplacement dans le code, sur fond rouge, puis arrête le processeur avec `hlt`. Le verrou de l'écran est libéré avant l'affichage, au cas où la panique serait survenue pendant une écriture.

### Assembleur — `src/boot.asm`

Contient l'en-tête Multiboot et le point d'entrée `_start`. Il désactive les
interruptions, initialise une pile de 16 Kio, active SSE puis appelle `kernel_main`.

SSE est activé car la bibliothèque `core` de Rust est précompilée avec SSE2. Sans cela, certaines fonctions (par exemple l'affichage d'une panique) provoquent une exception « instruction invalide », donc un triple fault.

### Linker script — `linker.ld`

Place le kernel à 1 Mio et organise ses sections, en conservant l'en-tête
Multiboot au début du fichier.

### Configuration GRUB — `grub/grub.cfg`

Charge le kernel avec la commande GRUB `multiboot`.

## Système de compilation

Le Makefile automatise la construction du kernel, depuis les fichiers sources jusqu'à la génération d'une image ISO bootable.

### Pipeline de compilation

```text
 src/boot.asm              src/main.rs
      │                         │
      ▼                         ▼
     NASM                     rustc
      │                         │
      ▼                         ▼
   boot.o                  libkernel.a
      │                         │
      └────────────┬────────────┘
                   │
                   ▼
           GNU ld + linker.ld
                   │
                   ▼
                kfs.bin
                   │
                   ▼
              GRUB / xorriso
                   │
                   ▼
                kfs.iso
                   │
                   ▼
               QEMU / KVM
```

### Étapes

1. Vérification des outils nécessaires.
2. Préparation des bibliothèques Rust 32 bits.
3. Compilation du code assembleur avec NASM.
4. Compilation du code Rust avec rustc.
5. Édition des liens avec GNU ld.
6. Génération de l'image ISO avec GRUB.
7. Exécution du kernel avec QEMU.

### Commandes

| Commande | Description |
|---|---|
| `make` | Compile le kernel et génère l'image ISO |
| `make check` | Vérifie le code Rust |
| `make setup` | Prépare l'environnement de compilation |
| `make run` | Lance le kernel avec QEMU |
| `make clean` | Supprime les fichiers compilés |
| `make fclean` | Supprime les fichiers compilés et la toolchain locale |
| `make re` | Recompile entièrement le kernel |
| `make help` | Affiche les commandes disponibles |

### Affichage

Le Makefile utilise un affichage concis permettant d'identifier chaque étape de compilation.

Exemple de compilation complète attendue :

```text
KFS — Kernel From Scratch
Rust / Assembly · x86 32-bit

CHECK    Checking build environment
ASM      src/boot.asm
RUST     src/main.rs
LINK     build/kfs.bin
ISO      build/kfs.iso

OK       Build successful — build/kfs.iso
Run with: make run
```

Les commandes internes sont masquées afin de ne pas encombrer le terminal.

Les erreurs des compilateurs restent visibles. Les logs de génération de l'image ISO sont conservés dans `build/grub.log`.

## Virtualisation

### QEMU

QEMU permet de reproduire un environnement matériel complet dans lequel notre kernel peut être exécuté.

Il fournit notamment un processeur virtuel, de la mémoire, des périphériques et une interface d'affichage.

Cela permet de tester notre système sans modifier le système d'exploitation de la machine hôte.

### KVM

KVM signifie Kernel-based Virtual Machine.

Il s'agit d'une fonctionnalité du noyau Linux permettant d'utiliser les capacités de virtualisation matérielle du processeur.

QEMU peut utiliser KVM pour exécuter directement une grande partie des instructions du processeur invité sur le processeur physique.

### TCG

TCG signifie Tiny Code Generator.

Il s'agit du moteur d'émulation logicielle de QEMU.

Lorsque KVM n'est pas utilisable, TCG permet de continuer à exécuter le kernel sans accélération matérielle.

### Configuration retenue

```makefile
QEMUFLAGS := -machine accel=kvm:tcg -m 128M
```

Cette configuration demande à QEMU :

- D'utiliser KVM en priorité.
- De se rabattre sur TCG si l'initialisation de KVM échoue.
- D'allouer 128 Mio de mémoire à la machine virtuelle.

La disponibilité de KVM peut être vérifiée avec :

```bash
ls -l /dev/kvm
qemu-system-i386 -accel help
```

Cette approche vise à assurer la compatibilité avec les différentes configurations matérielles des machines de 42.

## Avancement

### Environnement

- [x] Initialisation du dépôt Git
- [x] Initialisation du projet Rust
- [x] Récupération des bibliothèques Rust 32 bits
- [x] Validation de `cargo check` en 32 bits
- [x] Création du Makefile
- [x] Validation de la compilation et de la génération de l'ISO
- [ ] Validation de KVM

### Kernel

- [x] Désactivation de la bibliothèque standard
- [x] Désactivation du point d'entrée Rust standard
- [x] Gestionnaire de panique minimal
- [x] Initialisation assembleur validée
- [x] En-tête Multiboot validé
- [x] Initialisation de la pile
- [x] Linker script
- [x] Point d'entrée Rust
- [x] Configuration GRUB
- [x] Génération de l'image ISO
- [x] Premier démarrage du kernel
- [x] Interface d'affichage VGA (curseur, défilement, couleurs, `kprintln!`)
- [x] Helpers de base (`strlen`, `strcmp`, `mem*`)
- [x] Affichage de `42`

---

Projet réalisé dans le cadre du cursus de l'école 42.