//! Code dépendant de l'architecture du processeur.
//!
//! KFS impose l'architecture **i386** (x86 32 bits) : tout ce qui touche
//! directement au processeur (instructions spéciales, ports d'E/S, démarrage,
//! plus tard GDT/IDT/pagination) vit dans [`x86`].
//!
//! Le reste du kernel n'utilise que les fonctions *sûres* exposées ici. Si un
//! jour le kernel était porté sur une autre architecture, seul ce dossier
//! changerait.

pub mod x86;

pub use x86::{cpu, layout, multiboot, port, power, qemu};
