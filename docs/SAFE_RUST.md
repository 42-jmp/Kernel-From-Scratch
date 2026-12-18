# Écrire du Rust sûr dans le kernel

Un kernel doit forcément faire des choses que le compilateur ne peut pas
vérifier : écrire à l'adresse `0xB8000`, exécuter `out dx, al`, lire une
structure laissée par GRUB… Rust les autorise dans des blocs `unsafe`.

L'objectif du projet : **`unsafe` n'apparaît que dans une poignée de petits
fichiers bas niveau. Tout le reste, et tout le code à venir, s'écrit en Rust
sûr.**

## 1. Comment c'est imposé

Dans `src/lib.rs` :

```rust
#![deny(unsafe_code)]            // `unsafe` est une ERREUR de compilation partout…
#![deny(unsafe_op_in_unsafe_fn)] // …et même dans une `unsafe fn`, il faut un bloc `unsafe {}`
```

Un fichier qui a vraiment besoin d'`unsafe` doit le dire **en première ligne** :

```rust
#![allow(unsafe_code)]
```

Liste des fichiers autorisés (`grep -rl "allow(unsafe_code)" src/`) :

| Fichier                         | Pourquoi                                                |
|---------------------------------|---------------------------------------------------------|
| `arch/x86/port.rs`              | instructions `in` / `out`                               |
| `arch/x86/cpu.rs`               | `hlt`, `cli`, `sti`, lecture d'EFLAGS                   |
| `arch/x86/entry.rs`             | `#[no_mangle]` + appel de la lecture Multiboot          |
| `arch/x86/multiboot.rs`         | lecture de la mémoire laissée par GRUB                  |
| `arch/x86/layout.rs`            | déclaration des symboles du linker                      |
| `arch/x86/power.rs`, `qemu.rs`  | choix de ports d'E/S, `lidt`                            |
| `drivers/vga/buffer.rs`         | écriture à `0xB8000`                                    |
| `drivers/vga/registers.rs`      | choix des ports VGA                                     |
| `drivers/keyboard/ps2.rs`       | choix des ports du clavier                              |
| `drivers/serial.rs`             | choix des ports de COM1                                 |
| `klib/mem.rs`                   | `memcpy` & co, exigées par le compilateur               |
| `klib/sync.rs`                  | `Mutex` (accès à une `UnsafeCell`)                      |
| `panic.rs` (une fonction)       | symbole `rust_eh_personality` exigé par l'éditeur de liens |

**`console/`, `printk.rs`, `kmain.rs`, `shortcuts.rs`, `klib/string.rs`,
`klib/fixed_str.rs`, `keyboard/scancode.rs`, `keyboard/layout.rs`… n'ont pas
le droit d'utiliser `unsafe`** : le compilateur refuserait.

## 2. Le principe : `unsafe` à l'intérieur, API sûre à l'extérieur

Exemple avec l'écran (`drivers/vga/buffer.rs`) :

```rust
pub fn write(row: usize, column: usize, cell: Cell) {      // fonction SÛRE
    let index = offset(row, column);                       // panique si hors écran
    // SAFETY: la mémoire vidéo est toujours présente à 0xB8000 et
    // `index` est dans les 80×25 cases.
    unsafe { VGA_MEMORY.add(index).write_volatile(cell) }
}
```

La fonction vérifie elle-même tout ce qui rendrait l'opération dangereuse
(ici : les coordonnées). L'appelant ne peut **pas** faire d'erreur mémoire,
quels que soient les arguments : la fonction peut donc être sûre.

Exemple avec les ports (`arch/x86/port.rs`) : le danger vient du **choix du
port**, pas de la lecture elle-même. Donc :

```rust
// SAFETY: 0x60 est le port de données du contrôleur clavier PS/2.
const DATA: Port<u8> = unsafe { Port::new(0x60) };   // ← la décision dangereuse, justifiée une fois

let byte = DATA.read();                              // ← sûr, autant de fois qu'on veut
```

## 3. Règles du projet

1. **Chaque bloc `unsafe` a un commentaire `// SAFETY:`** qui explique
   pourquoi les conditions sont remplies.
2. **Chaque `unsafe fn` a une section `/// # Safety`** qui liste ce que
   l'appelant doit garantir.
3. Un bloc `unsafe` **le plus petit possible** : une seule opération.
4. Une fonction publique qui contient de l'`unsafe` doit être **sûre quels
   que soient ses arguments** — sinon elle doit être `unsafe fn`.
5. Avant d'ajouter `#![allow(unsafe_code)]` à un nouveau fichier, se demander
   si une API sûre existante suffit (c'est presque toujours le cas).

## 4. Les outils sûrs à disposition

| Besoin                               | Outil sûr                                     |
|--------------------------------------|-----------------------------------------------|
| Afficher                             | `kprintln!`, `kinfo!`, `kprint_color!`…       |
| Variable globale modifiable          | `static X: Mutex<T> = Mutex::new(…)` puis `X.lock()` |
| Compteur global simple               | `AtomicUsize`, `AtomicBool` (`core::sync::atomic`) |
| Chaîne construite à l'exécution      | `FixedStr<N>` + `write!`                      |
| Copier / remplir de la mémoire       | `slice.copy_from_slice`, `slice.fill`, `copy_within` |
| Comparer / chercher dans une chaîne  | `klib::string`, ou les méthodes de `str` / `[u8]` |
| Parler à un périphérique             | `Port<T>` (créé une fois, dans le pilote)     |
| Désactiver les interruptions autour d'un bloc | `arch::cpu::without_interrupts(|| …)` |

## 5. Pièges propres au kernel

- **La pile ne fait que 32 Kio.** Un `Screen` fait ~36 Kio : un gros tableau
  en variable locale fait déborder la pile *sans message d'erreur* (corruption
  silencieuse). Les grosses structures vont dans un `static`.
- **Un `static` non nul va dans `.data`** et grossit le binaire. Si possible,
  l'initialiser à zéro (`.bss`) et le remplir au démarrage (voir `Console::new`).
- **Ne jamais appeler `kprintln!` en tenant le verrou de la console** (ex. dans
  une fonction de `console/`) : le kernel se bloquerait.
- **Les interruptions (KFS-4)** : un gestionnaire d'interruption qui prend un
  verrou déjà tenu bloque le kernel. Utiliser `without_interrupts`.
- `panic!`, `unwrap()`, un indice hors limites ou un dépassement d'entier
  **arrêtent le kernel** (écran rouge). C'est voulu : mieux vaut s'arrêter
  que corrompre la mémoire. Pour un cas « normal » d'échec, renvoyer
  `Option` / `Result`.
