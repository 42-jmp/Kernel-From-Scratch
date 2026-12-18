//! Pilotes de périphériques.
//!
//! Un pilote connaît **un** matériel et l'expose via une API simple et sûre.
//! Il ne sait rien du reste du kernel (pas d'affichage de logs, pas de
//! console) : c'est la couche [`crate::console`] qui assemble les pilotes.
//!
//! | Pilote       | Matériel                                                 |
//! |--------------|----------------------------------------------------------|
//! | [`vga`]      | Écran en mode texte 80×25 (mémoire `0xB8000`, registres) |
//! | [`keyboard`] | Clavier PS/2 (ports `0x60`/`0x64`), QWERTY US            |
//! | [`serial`]   | Port série COM1 : logs visibles dans le terminal hôte    |

pub mod keyboard;
pub mod serial;
pub mod vga;
