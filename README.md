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
│   ├── boot.asm         # Démarrage assembleur (TODO)
│   └── main.rs          # Kernel Rust
├── .toolchain/          # Bibliothèques Rust 32 bits
├── .gitignore           # Exclusions Git
├── Cargo.lock           # Verrouillage des dépendances
├── Cargo.toml           # Configuration Rust
├── Makefile             # Système de compilation
└── README.md            # Documentation
```

Les dossiers `build/`, `target/` et `.toolchain/` ne sont pas versionnés.

## Environnement de développement

### Prérequis

Le projet est conçu pour fonctionner sur les machines de l'école 42, sans installation système supplémentaire et sans privilèges administrateur, sous réserve de la disponibilité des outils suivants :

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

Le fichier `main.rs` définit actuellement l'environnement minimal nécessaire au développement d'un kernel en Rust.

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

Le démarrage sera donc assuré par notre propre code assembleur.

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

Cette implémentation est temporaire.

À terme, le gestionnaire de panique devra afficher les informations de l'erreur et arrêter proprement le processeur.

### Assembleur — `src/boot.asm`

**TODO**

### Linker script — `linker.ld`

**TODO**

### Configuration GRUB — `grub/grub.cfg`

**TODO**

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
| `make check` | Vérifie les outils nécessaires |
| `make setup` | Prépare les bibliothèques Rust |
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
SETUP    Preparing Rust toolchain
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
- [ ] Validation complète du Makefile
- [ ] Validation de KVM

### Kernel

- [x] Désactivation de la bibliothèque standard
- [x] Désactivation du point d'entrée Rust standard
- [x] Gestionnaire de panique minimal
- [ ] Initialisation assembleur validée
- [ ] En-tête Multiboot validé
- [ ] Initialisation de la pile
- [ ] Linker script
- [ ] Point d'entrée Rust
- [ ] Configuration GRUB
- [ ] Génération de l'image ISO
- [ ] Premier démarrage du kernel
- [ ] Interface d'affichage VGA
- [ ] Affichage de `42`

---

Projet réalisé dans le cadre du cursus de l'école 42.