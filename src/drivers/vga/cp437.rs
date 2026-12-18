//! Conversion des caractères Unicode vers la police de la carte VGA.
//!
//! La carte VGA ne connaît pas l'UTF-8 : sa police contient 256 symboles,
//! organisés selon la *code page 437* (CP437). Les 128 premiers sont l'ASCII ;
//! les autres contiennent quelques lettres accentuées, des cadres, des blocs…
//!
//! Grâce à cette table, on peut écrire `kprintln!("Démarré à 100 %")` ou
//! taper `é`, `à`, `ç` sur un clavier AZERTY et voir le bon caractère.

/// Symbole affiché pour un caractère qui n'existe pas dans la police (`■`).
pub const UNKNOWN: u8 = 0xFE;

/// Convertit un caractère en code CP437 (ou [`UNKNOWN`]).
pub fn encode(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        // Lettres accentuées (français, allemand…)
        'Ç' => 0x80,
        'ü' => 0x81,
        'é' => 0x82,
        'â' => 0x83,
        'ä' => 0x84,
        'à' => 0x85,
        'ç' => 0x87,
        'ê' => 0x88,
        'ë' => 0x89,
        'è' => 0x8A,
        'ï' => 0x8B,
        'î' => 0x8C,
        'Ä' => 0x8E,
        'É' => 0x90,
        'ô' => 0x93,
        'ö' => 0x94,
        'û' => 0x96,
        'ù' => 0x97,
        'Ö' => 0x99,
        'Ü' => 0x9A,
        // Symboles
        '§' => 0x15,
        '£' => 0x9C,
        '←' => 0x1B,
        '→' => 0x1A,
        '↑' => 0x18,
        '↓' => 0x19,
        '•' => 0x07,
        'µ' => 0xE6,
        '°' => 0xF8,
        '²' => 0xFD,
        '·' => 0xFA,
        '±' => 0xF1,
        // Blocs et cadres
        '░' => 0xB0,
        '▒' => 0xB1,
        '▓' => 0xB2,
        '█' => 0xDB,
        '▀' => 0xDF,
        '▄' => 0xDC,
        '│' => 0xB3,
        '─' => 0xC4,
        '┌' => 0xDA,
        '┐' => 0xBF,
        '└' => 0xC0,
        '┘' => 0xD9,
        '├' => 0xC3,
        '┤' => 0xB4,
        '║' => 0xBA,
        '═' => 0xCD,
        '╔' => 0xC9,
        '╗' => 0xBB,
        '╚' => 0xC8,
        '╝' => 0xBC,
        '■' => 0xFE,
        _ => UNKNOWN,
    }
}

#[cfg(kernel_test)]
pub(crate) mod tests {
    use super::*;

    pub const TESTS: &[crate::testing::Test] = crate::test_list![ascii_and_accents];

    fn ascii_and_accents() {
        assert_eq!(encode('4'), b'4');
        assert_eq!(encode('~'), b'~');
        assert_eq!(encode('é'), 0x82);
        assert_eq!(encode('█'), 0xDB);
        assert_eq!(encode('€'), UNKNOWN);
        assert_eq!(encode('\n'), UNKNOWN);
    }
}
