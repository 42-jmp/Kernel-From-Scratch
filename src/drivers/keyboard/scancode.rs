//! Décodage des *scancodes* (jeu n°1) envoyés par le clavier.
//!
//! Le clavier n'envoie pas des caractères mais des numéros de **touches
//! physiques** :
//!
//! ```text
//!   appui sur A (position QWERTY)   : 0x1E          (« make code »)
//!   relâchement                     : 0x9E = 0x1E | 0x80  (« break code »)
//!   flèche droite (touche étendue)  : 0xE0 0x4D     (préfixe 0xE0)
//!   Pause                           : 0xE1 0x1D 0x45 0xE1 0x9D 0xC5
//! ```
//!
//! Le [`Decoder`] transforme ce flux d'octets en [`ScanEvent`]s. Il ne
//! connaît ni les dispositions (QWERTY, AZERTY) ni les modificateurs : c'est
//! le rôle de [`super::Keyboard`].

/// Préfixe des touches « étendues » (flèches, Ctrl droit, AltGr…).
const EXTENDED_PREFIX: u8 = 0xE0;
/// Préfixe de la touche Pause, suivi de 5 octets.
const PAUSE_PREFIX: u8 = 0xE1;
/// Bit indiquant un relâchement de touche.
const RELEASE_BIT: u8 = 0x80;

/// Identifiant d'une touche physique.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanCode {
    /// Touche ordinaire (un seul octet).
    Normal(u8),
    /// Touche précédée de `0xE0`.
    Extended(u8),
}

/// Une touche a été pressée ou relâchée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanEvent {
    /// Touche concernée.
    pub code: ScanCode,
    /// `true` à l'appui, `false` au relâchement.
    pub pressed: bool,
}

/// Machine à états qui assemble les octets en événements.
#[derive(Debug, Clone, Copy)]
pub struct Decoder {
    extended: bool,
    bytes_to_skip: u8,
}

impl Decoder {
    /// Nouveau décodeur, en attente d'un premier octet.
    pub const fn new() -> Self {
        Self { extended: false, bytes_to_skip: 0 }
    }

    /// Donne un octet au décodeur ; renvoie un événement quand une touche est complète.
    pub fn feed(&mut self, byte: u8) -> Option<ScanEvent> {
        if self.bytes_to_skip > 0 {
            self.bytes_to_skip -= 1;
            return None;
        }
        match byte {
            EXTENDED_PREFIX => {
                self.extended = true;
                None
            }
            PAUSE_PREFIX => {
                self.bytes_to_skip = 5; // Pause n'a pas d'usage pour nous
                None
            }
            // 0x00 / 0xFF : erreurs ; 0xFA : ACK ; 0xFE : « renvoyer ».
            // (Attention : 0xAA n'est pas filtré, c'est aussi le relâchement
            // de Shift gauche.)
            0x00 | 0xFF | 0xFA | 0xFE if !self.extended => None,
            _ => {
                let pressed = byte & RELEASE_BIT == 0;
                let number = byte & !RELEASE_BIT;
                let code = if self.extended {
                    ScanCode::Extended(number)
                } else {
                    ScanCode::Normal(number)
                };
                self.extended = false;
                Some(ScanEvent { code, pressed })
            }
        }
    }
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(kernel_test)]
pub(crate) mod tests {
    use super::*;

    pub const TESTS: &[crate::testing::Test] =
        crate::test_list![press_release, extended_keys, pause_is_ignored];

    fn press_release() {
        let mut decoder = Decoder::new();
        let press = decoder.feed(0x1E).unwrap();
        assert_eq!(press, ScanEvent { code: ScanCode::Normal(0x1E), pressed: true });
        let release = decoder.feed(0x9E).unwrap();
        assert_eq!(release, ScanEvent { code: ScanCode::Normal(0x1E), pressed: false });
        assert_eq!(decoder.feed(0xFA), None);
    }

    fn extended_keys() {
        let mut decoder = Decoder::new();
        assert_eq!(decoder.feed(0xE0), None);
        let right = decoder.feed(0x4D).unwrap();
        assert_eq!(right, ScanEvent { code: ScanCode::Extended(0x4D), pressed: true });
        // Le préfixe ne s'applique qu'à l'octet suivant.
        assert_eq!(decoder.feed(0x4D).unwrap().code, ScanCode::Normal(0x4D));
    }

    fn pause_is_ignored() {
        let mut decoder = Decoder::new();
        for byte in [0xE1, 0x1D, 0x45, 0xE1, 0x9D, 0xC5] {
            assert_eq!(decoder.feed(byte), None);
        }
        assert!(decoder.feed(0x10).is_some());
    }
}
