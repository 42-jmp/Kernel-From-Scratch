//! Les 16 couleurs du mode texte VGA.

/// Une des 16 couleurs de la palette VGA standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
#[allow(missing_docs)] // les noms parlent d'eux-mêmes
pub enum Color {
    Black = 0,
    Blue = 1,
    Green = 2,
    Cyan = 3,
    Red = 4,
    Magenta = 5,
    Brown = 6,
    LightGray = 7,
    DarkGray = 8,
    LightBlue = 9,
    LightGreen = 10,
    LightCyan = 11,
    LightRed = 12,
    Pink = 13,
    Yellow = 14,
    White = 15,
}

impl Color {
    /// Toutes les couleurs, dans l'ordre de leur numéro.
    pub const ALL: [Color; 16] = [
        Color::Black,
        Color::Blue,
        Color::Green,
        Color::Cyan,
        Color::Red,
        Color::Magenta,
        Color::Brown,
        Color::LightGray,
        Color::DarkGray,
        Color::LightBlue,
        Color::LightGreen,
        Color::LightCyan,
        Color::LightRed,
        Color::Pink,
        Color::Yellow,
        Color::White,
    ];

    /// Couleur correspondant aux 4 bits de poids faible de `value`.
    pub const fn from_u4(value: u8) -> Self {
        Self::ALL[(value & 0x0F) as usize]
    }
}

/// Octet de couleur d'une case : fond (4 bits hauts) + texte (4 bits bas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct ColorCode(u8);

impl ColorCode {
    /// Couleur par défaut : gris clair sur noir.
    pub const DEFAULT: Self = Self::new(Color::LightGray, Color::Black);

    /// Combine une couleur de texte et une couleur de fond.
    pub const fn new(foreground: Color, background: Color) -> Self {
        Self(((background as u8) << 4) | foreground as u8)
    }

    /// Couleur du texte.
    pub const fn foreground(self) -> Color {
        Color::from_u4(self.0)
    }

    /// Couleur du fond.
    pub const fn background(self) -> Color {
        Color::from_u4(self.0 >> 4)
    }

    /// Même fond, autre couleur de texte.
    pub const fn with_foreground(self, foreground: Color) -> Self {
        Self::new(foreground, self.background())
    }

    /// Texte et fond inversés (utile pour surligner).
    pub const fn inverted(self) -> Self {
        Self::new(self.background(), self.foreground())
    }

    /// Valeur brute de l'octet.
    pub const fn as_u8(self) -> u8 {
        self.0
    }
}

#[cfg(kernel_test)]
pub(crate) mod tests {
    use super::*;

    pub const TESTS: &[crate::testing::Test] = crate::test_list![pack_unpack];

    fn pack_unpack() {
        let code = ColorCode::new(Color::Yellow, Color::Blue);
        assert_eq!(code.as_u8(), 0x1E);
        assert_eq!(code.foreground(), Color::Yellow);
        assert_eq!(code.background(), Color::Blue);
        assert_eq!(code.inverted(), ColorCode::new(Color::Blue, Color::Yellow));
        assert_eq!(code.with_foreground(Color::Red).as_u8(), 0x14);
    }
}
