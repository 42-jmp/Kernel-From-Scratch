//! Raccourcis clavier globaux, et que faire d'une ligne validée.
//!
//! Chaque touche passe d'abord ici : si c'est un raccourci (changer d'écran,
//! défiler…), il est exécuté ; sinon la touche est donnée à la ligne de
//! saisie du terminal actif.
//!
//! | Touche                         | Action                               |
//! |--------------------------------|--------------------------------------|
//! | F1 … F4                        | Afficher le terminal 1 … 4           |
//! | Alt+← / Alt+→                  | Terminal précédent / suivant         |
//! | PgUp / PgDn                    | Défiler d'une demi-page              |
//! | Shift+↑ / Shift+↓              | Défiler d'une ligne                  |
//! | Ctrl+L                         | Effacer l'écran                      |
//! | Ctrl+Alt+Suppr                 | Redémarrer                           |

use crate::arch::power;
use crate::console::{self, Line, screen};
use crate::drivers::keyboard::{Key, KeyEvent};

/// Nombre de lignes parcourues par PgUp / PgDn.
const PAGE: usize = screen::HEIGHT / 2;

/// Traite un appui de touche.
pub fn handle(event: KeyEvent) {
    if run_shortcut(event) {
        return;
    }
    if let Some(line) = console::handle_key(event) {
        execute(line);
    }
}

/// Exécute le raccourci correspondant à `event`. Renvoie `false` si ce n'en
/// est pas un.
fn run_shortcut(event: KeyEvent) -> bool {
    let mods = event.mods;
    match event.key {
        Key::F(number @ 1..=4) => console::switch_to(usize::from(number - 1)),
        Key::Left if mods.alt => console::previous_screen(),
        Key::Right if mods.alt => console::next_screen(),
        Key::PageUp => console::scroll_up(PAGE),
        Key::PageDown => console::scroll_down(PAGE),
        Key::Up if mods.shift => console::scroll_up(1),
        Key::Down if mods.shift => console::scroll_down(1),
        Key::Char('l' | 'L') if mods.ctrl => console::clear(),
        Key::Delete if mods.ctrl && mods.alt => {
            kwarn!("Rebooting...");
            power::reboot();
        }
        _ => return false,
    }
    true
}

/// Que faire d'une ligne validée par Entrée.
///
/// KFS-1 n'a pas de shell : la ligne reste simplement affichée. C'est ici que
/// le shell de KFS-2 viendra découper `line.as_str()` en commande + arguments
/// (`help`, `reboot`, `halt`, `stack`…).
fn execute(_line: Line) {
    console::start_input();
}
