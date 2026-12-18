//! Pilote du clavier PS/2 (disposition QWERTY US).
//!
//! Le chemin d'une touche, de la puce jusqu'au caractère :
//!
//! ```text
//!   ps2::read_byte()        octets bruts           0xE0 0x4D
//!        │
//!   scancode::Decoder       touche physique         Extended(0x4D), pressée
//!        │
//!   Keyboard::process()     modificateurs + layout  KeyEvent { Key::Right, mods }
//!        │
//!   keyboard::poll()        API publique utilisée par le kernel
//! ```
//!
//! Utilisation :
//!
//! ```ignore
//! if let Some(event) = keyboard::poll() {
//!     if let Key::Char(c) = event.key { kprint!("{c}"); }
//! }
//! ```
//!
//! En KFS-4, `poll()` sera simplement appelé depuis l'interruption IRQ1 au
//! lieu de la boucle principale : le reste ne changera pas.

pub mod layout;
pub mod ps2;
pub mod scancode;

pub use layout::Layout;

use crate::klib::Mutex;
use scancode::{Decoder, ScanCode};

/// Une touche, après application de la disposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)] // les noms parlent d'eux-mêmes
pub enum Key {
    /// Touche produisant un caractère (déjà traduit selon la disposition).
    Char(char),
    Enter,
    Backspace,
    Tab,
    Escape,
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    /// Touche de fonction F1 à F12.
    F(u8),
}

/// État des touches de modification au moment de l'appui.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    /// Shift (gauche ou droit).
    pub shift: bool,
    /// Ctrl (gauche ou droit).
    pub ctrl: bool,
    /// Alt gauche.
    pub alt: bool,
    /// AltGr (Alt droit).
    pub altgr: bool,
    /// Verrouillage majuscules actif.
    pub caps_lock: bool,
    /// Verrouillage du pavé numérique actif.
    pub num_lock: bool,
}

/// Un appui sur une touche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    /// La touche.
    pub key: Key,
    /// Les modificateurs actifs.
    pub mods: Modifiers,
}

/// État du clavier : décodeur, touches de modification, disposition.
///
/// Ne touche pas au matériel : on lui donne des octets, il rend des
/// événements. C'est ce qui permet de le tester sans clavier.
#[derive(Debug)]
pub struct Keyboard {
    decoder: Decoder,
    left_shift: bool,
    right_shift: bool,
    left_ctrl: bool,
    right_ctrl: bool,
    alt: bool,
    altgr: bool,
    caps_lock: bool,
    num_lock: bool,
    layout: &'static Layout,
}

impl Keyboard {
    /// Nouveau clavier avec la disposition donnée.
    pub const fn new(layout: &'static Layout) -> Self {
        Self {
            decoder: Decoder::new(),
            left_shift: false,
            right_shift: false,
            left_ctrl: false,
            right_ctrl: false,
            alt: false,
            altgr: false,
            caps_lock: false,
            num_lock: true,
            layout,
        }
    }

    /// Disposition actuelle.
    pub fn layout(&self) -> &'static Layout {
        self.layout
    }

    /// Change de disposition.
    pub fn set_layout(&mut self, layout: &'static Layout) {
        self.layout = layout;
    }

    /// Modificateurs actuellement actifs.
    pub fn modifiers(&self) -> Modifiers {
        Modifiers {
            shift: self.left_shift || self.right_shift,
            ctrl: self.left_ctrl || self.right_ctrl,
            alt: self.alt,
            altgr: self.altgr,
            caps_lock: self.caps_lock,
            num_lock: self.num_lock,
        }
    }

    /// Traite un octet du clavier ; renvoie un événement à chaque appui de touche.
    pub fn process(&mut self, byte: u8) -> Option<KeyEvent> {
        let event = self.decoder.feed(byte)?;
        let pressed = event.pressed;

        // 1. Touches de modification : on met à jour l'état, sans événement.
        match event.code {
            ScanCode::Normal(0x2A) => self.left_shift = pressed,
            ScanCode::Normal(0x36) => self.right_shift = pressed,
            ScanCode::Normal(0x1D) => self.left_ctrl = pressed,
            ScanCode::Extended(0x1D) => self.right_ctrl = pressed,
            ScanCode::Normal(0x38) => self.alt = pressed,
            ScanCode::Extended(0x38) => self.altgr = pressed,
            ScanCode::Normal(0x3A) => self.caps_lock ^= pressed,
            ScanCode::Normal(0x45) => self.num_lock ^= pressed,
            ScanCode::Normal(0x46) => {} // Arrêt défil : ignoré
            // 2. Autres touches : seul l'appui produit un événement.
            code if pressed => {
                let key = self.translate(code)?;
                return Some(KeyEvent { key, mods: self.modifiers() });
            }
            _ => {}
        }
        None
    }

    /// Traduit une touche physique en [`Key`].
    fn translate(&self, code: ScanCode) -> Option<Key> {
        let key = match code {
            ScanCode::Normal(0x01) => Key::Escape,
            ScanCode::Normal(0x0E) => Key::Backspace,
            ScanCode::Normal(0x0F) => Key::Tab,
            ScanCode::Normal(0x1C) | ScanCode::Extended(0x1C) => Key::Enter,
            ScanCode::Normal(code @ 0x3B..=0x44) => Key::F(code - 0x3B + 1),
            ScanCode::Normal(0x57) => Key::F(11),
            ScanCode::Normal(0x58) => Key::F(12),
            ScanCode::Normal(0x37) => Key::Char('*'), // pavé numérique
            ScanCode::Extended(0x35) => Key::Char('/'), // pavé numérique
            ScanCode::Normal(code @ 0x47..=0x53) => return self.keypad(code),
            ScanCode::Normal(code) => {
                let mods = self.modifiers();
                let c = self.layout.translate(code, mods.shift, mods.altgr, mods.caps_lock)?;
                Key::Char(c)
            }
            ScanCode::Extended(code) => return navigation_key(code),
        };
        Some(key)
    }

    /// Pavé numérique : chiffres si Verr. Num est actif, sinon navigation.
    fn keypad(&self, code: u8) -> Option<Key> {
        const DIGITS: [char; 13] = ['7', '8', '9', '-', '4', '5', '6', '+', '1', '2', '3', '0', '.'];
        let index = usize::from(code - 0x47);
        match DIGITS[index] {
            c @ ('-' | '+') => Some(Key::Char(c)),
            c if self.num_lock => Some(Key::Char(c)),
            // Sans Verr. Num, les touches du pavé ont le même code que les
            // touches de navigation étendues.
            _ => navigation_key(code),
        }
    }
}

/// Touches de navigation (flèches, Début, Fin…), communes au pavé et aux touches étendues.
fn navigation_key(code: u8) -> Option<Key> {
    Some(match code {
        0x47 => Key::Home,
        0x48 => Key::Up,
        0x49 => Key::PageUp,
        0x4B => Key::Left,
        0x4D => Key::Right,
        0x4F => Key::End,
        0x50 => Key::Down,
        0x51 => Key::PageDown,
        0x52 => Key::Insert,
        0x53 => Key::Delete,
        _ => return None,
    })
}

/// L'état global du clavier (un seul clavier physique).
static KEYBOARD: Mutex<Keyboard> = Mutex::new(Keyboard::new(&layout::US));

/// Prépare le clavier : vide les octets reçus pendant le démarrage.
pub fn init() {
    ps2::flush();
}

/// Renvoie le prochain appui de touche, ou `None` si rien n'a été tapé.
pub fn poll() -> Option<KeyEvent> {
    while let Some(byte) = ps2::read_byte() {
        if let Some(event) = KEYBOARD.lock().process(byte) {
            return Some(event);
        }
    }
    None
}

/// Disposition actuelle.
pub fn layout() -> &'static Layout {
    KEYBOARD.lock().layout()
}

/// Change la disposition.
pub fn set_layout(layout: &'static Layout) {
    KEYBOARD.lock().set_layout(layout);
}

#[cfg(kernel_test)]
pub(crate) mod tests {
    use super::*;

    pub const TESTS: &[crate::testing::Test] =
        crate::test_list![letters_and_shift, modifiers_state, arrows_and_keypad, function_keys];

    fn feed(keyboard: &mut Keyboard, bytes: &[u8]) -> Option<KeyEvent> {
        bytes.iter().fold(None, |last, &byte| keyboard.process(byte).or(last))
    }

    fn letters_and_shift() {
        let mut keyboard = Keyboard::new(&layout::US);
        assert_eq!(feed(&mut keyboard, &[0x1E]).unwrap().key, Key::Char('a'));
        assert_eq!(feed(&mut keyboard, &[0x9E]), None); // relâchement
        let shifted = feed(&mut keyboard, &[0x2A, 0x1E]).unwrap();
        assert_eq!(shifted.key, Key::Char('A'));
        assert!(shifted.mods.shift);
        // 0xAA = relâchement de Shift gauche.
        assert_eq!(feed(&mut keyboard, &[0xAA, 0x1E]).unwrap().key, Key::Char('a'));
    }

    fn modifiers_state() {
        let mut keyboard = Keyboard::new(&layout::US);
        let event = feed(&mut keyboard, &[0x1D, 0x38, 0xE0, 0x53]).unwrap();
        assert_eq!(event.key, Key::Delete);
        assert!(event.mods.ctrl && event.mods.alt);
        feed(&mut keyboard, &[0x9D, 0xB8]);
        assert!(!keyboard.modifiers().ctrl && !keyboard.modifiers().alt);
        feed(&mut keyboard, &[0x3A, 0xBA]);
        assert!(keyboard.modifiers().caps_lock);
    }

    fn arrows_and_keypad() {
        let mut keyboard = Keyboard::new(&layout::US);
        assert_eq!(feed(&mut keyboard, &[0xE0, 0x48]).unwrap().key, Key::Up);
        assert_eq!(feed(&mut keyboard, &[0x48]).unwrap().key, Key::Char('8'));
        feed(&mut keyboard, &[0x45, 0xC5]); // Verr. Num désactivé
        assert_eq!(feed(&mut keyboard, &[0x48]).unwrap().key, Key::Up);
        assert_eq!(feed(&mut keyboard, &[0x4E]).unwrap().key, Key::Char('+'));
    }

    fn function_keys() {
        let mut keyboard = Keyboard::new(&layout::US);
        assert_eq!(feed(&mut keyboard, &[0x3B]).unwrap().key, Key::F(1));
        assert_eq!(feed(&mut keyboard, &[0x44]).unwrap().key, Key::F(10));
        assert_eq!(feed(&mut keyboard, &[0x58]).unwrap().key, Key::F(12));
    }
}
