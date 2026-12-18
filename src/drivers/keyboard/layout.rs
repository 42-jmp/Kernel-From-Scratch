//! Dispositions de clavier : quelle lettre produit chaque touche physique.
//!
//! Le clavier envoie la **position** d'une touche, pas une lettre : la touche
//! à droite de Tab envoie `0x10`, qu'il y ait un `Q` (QWERTY) ou un `A`
//! (AZERTY) dessus. Une disposition est donc une simple table :
//!
//! ```text
//!   scancode → (normal, avec Shift, avec AltGr)
//! ```
//!
//! Seul le QWERTY américain ([`US`]) est fourni. Pour ajouter une
//! disposition : copier la table [`US`], modifier les caractères, puis la
//! passer à [`super::set_layout`].

/// Pas de caractère pour cette combinaison.
const NONE: char = '\0';

/// Une touche « caractère » d'une disposition.
#[derive(Debug, Clone, Copy)]
struct KeyChars {
    scancode: u8,
    normal: char,
    shift: char,
    altgr: char,
}

const fn key(scancode: u8, normal: char, shift: char, altgr: char) -> KeyChars {
    KeyChars { scancode, normal, shift, altgr }
}

/// Une disposition de clavier.
#[derive(Debug)]
pub struct Layout {
    /// Nom court (ex. `us`).
    pub id: &'static str,
    /// Nom affiché à l'utilisateur.
    pub name: &'static str,
    keys: &'static [KeyChars],
}

impl Layout {
    /// Caractère produit par une touche, selon les modificateurs.
    ///
    /// La touche Verr. Maj (`caps_lock`) inverse Shift, mais seulement pour
    /// les lettres (comme sur un vrai PC).
    pub fn translate(&self, scancode: u8, shift: bool, altgr: bool, caps_lock: bool) -> Option<char> {
        let key = self.keys.iter().find(|key| key.scancode == scancode)?;
        let c = if altgr {
            key.altgr
        } else {
            let is_letter = key.normal.is_ascii_alphabetic();
            if shift ^ (caps_lock && is_letter) { key.shift } else { key.normal }
        };
        (c != NONE).then_some(c)
    }
}

/// QWERTY américain.
pub static US: Layout = Layout {
    id: "us",
    name: "QWERTY (US)",
    keys: &[
        // Rangée des chiffres
        key(0x29, '`', '~', NONE),
        key(0x02, '1', '!', NONE),
        key(0x03, '2', '@', NONE),
        key(0x04, '3', '#', NONE),
        key(0x05, '4', '$', NONE),
        key(0x06, '5', '%', NONE),
        key(0x07, '6', '^', NONE),
        key(0x08, '7', '&', NONE),
        key(0x09, '8', '*', NONE),
        key(0x0A, '9', '(', NONE),
        key(0x0B, '0', ')', NONE),
        key(0x0C, '-', '_', NONE),
        key(0x0D, '=', '+', NONE),
        // Rangée du haut
        key(0x10, 'q', 'Q', NONE),
        key(0x11, 'w', 'W', NONE),
        key(0x12, 'e', 'E', NONE),
        key(0x13, 'r', 'R', NONE),
        key(0x14, 't', 'T', NONE),
        key(0x15, 'y', 'Y', NONE),
        key(0x16, 'u', 'U', NONE),
        key(0x17, 'i', 'I', NONE),
        key(0x18, 'o', 'O', NONE),
        key(0x19, 'p', 'P', NONE),
        key(0x1A, '[', '{', NONE),
        key(0x1B, ']', '}', NONE),
        key(0x2B, '\\', '|', NONE),
        // Rangée du milieu
        key(0x1E, 'a', 'A', NONE),
        key(0x1F, 's', 'S', NONE),
        key(0x20, 'd', 'D', NONE),
        key(0x21, 'f', 'F', NONE),
        key(0x22, 'g', 'G', NONE),
        key(0x23, 'h', 'H', NONE),
        key(0x24, 'j', 'J', NONE),
        key(0x25, 'k', 'K', NONE),
        key(0x26, 'l', 'L', NONE),
        key(0x27, ';', ':', NONE),
        key(0x28, '\'', '"', NONE),
        // Rangée du bas
        key(0x56, '\\', '|', NONE),
        key(0x2C, 'z', 'Z', NONE),
        key(0x2D, 'x', 'X', NONE),
        key(0x2E, 'c', 'C', NONE),
        key(0x2F, 'v', 'V', NONE),
        key(0x30, 'b', 'B', NONE),
        key(0x31, 'n', 'N', NONE),
        key(0x32, 'm', 'M', NONE),
        key(0x33, ',', '<', NONE),
        key(0x34, '.', '>', NONE),
        key(0x35, '/', '?', NONE),
        key(0x39, ' ', ' ', NONE),
    ],
};

#[cfg(kernel_test)]
pub(crate) mod tests {
    use super::*;

    pub const TESTS: &[crate::testing::Test] = crate::test_list![qwerty, caps_lock_only_letters];

    fn qwerty() {
        assert_eq!(US.translate(0x10, false, false, false), Some('q'));
        assert_eq!(US.translate(0x10, true, false, false), Some('Q'));
        assert_eq!(US.translate(0x02, true, false, false), Some('!'));
        assert_eq!(US.translate(0x10, false, true, false), None); // pas d'AltGr en US
        assert_eq!(US.translate(0x01, false, false, false), None); // Échap
    }

    fn caps_lock_only_letters() {
        assert_eq!(US.translate(0x1E, false, false, true), Some('A'));
        assert_eq!(US.translate(0x1E, true, false, true), Some('a'));
        assert_eq!(US.translate(0x02, false, false, true), Some('1'));
    }
}
