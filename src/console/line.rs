//! Tampon de la ligne en cours de saisie (édition au clavier).
//!
//! Pure structure de données : aucun affichage ici, ce qui la rend simple à
//! tester. C'est [`super::terminal::Terminal`] qui la dessine à l'écran.
//!
//! Les caractères sont stockés en CP437 (un octet par case d'écran).

/// Nombre maximal de caractères d'une ligne saisie.
pub const LINE_CAPACITY: usize = 72;

/// Ligne en cours d'édition, avec la position du curseur.
#[derive(Debug, Clone, Copy)]
pub struct LineBuffer {
    bytes: [u8; LINE_CAPACITY],
    len: usize,
    cursor: usize,
}

impl LineBuffer {
    /// Ligne vide.
    pub const fn new() -> Self {
        Self { bytes: [0; LINE_CAPACITY], len: 0, cursor: 0 }
    }

    /// Contenu actuel.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    /// Position du curseur (0 = avant le premier caractère).
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Nombre de caractères.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Indique si la ligne est vide.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Insère un caractère au curseur. Renvoie `false` si la ligne est pleine.
    pub fn insert(&mut self, byte: u8) -> bool {
        if self.len == LINE_CAPACITY {
            return false;
        }
        // Décale la fin de ligne d'une case vers la droite.
        self.bytes.copy_within(self.cursor..self.len, self.cursor + 1);
        self.bytes[self.cursor] = byte;
        self.len += 1;
        self.cursor += 1;
        true
    }

    /// Efface le caractère avant le curseur (touche Retour arrière).
    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.delete()
    }

    /// Efface le caractère sous le curseur (touche Suppr).
    pub fn delete(&mut self) -> bool {
        if self.cursor == self.len {
            return false;
        }
        self.bytes.copy_within(self.cursor + 1..self.len, self.cursor);
        self.len -= 1;
        true
    }

    /// Curseur d'un caractère à gauche.
    pub fn move_left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    /// Curseur d'un caractère à droite.
    pub fn move_right(&mut self) {
        self.cursor = (self.cursor + 1).min(self.len);
    }

    /// Curseur au début de la ligne.
    pub fn move_home(&mut self) {
        self.cursor = 0;
    }

    /// Curseur à la fin de la ligne.
    pub fn move_end(&mut self) {
        self.cursor = self.len;
    }

    /// Efface tout ce qui suit le curseur.
    pub fn kill_to_end(&mut self) {
        self.len = self.cursor;
    }

    /// Vide la ligne.
    pub fn clear(&mut self) {
        self.len = 0;
        self.cursor = 0;
    }

    /// Renvoie le contenu sous forme de [`Line`] et vide le tampon.
    pub fn take(&mut self) -> Line {
        let line = Line { bytes: self.bytes, len: self.len };
        self.clear();
        line
    }
}

impl Default for LineBuffer {
    fn default() -> Self {
        Self::new()
    }
}

/// Une ligne validée par Entrée.
#[derive(Debug, Clone, Copy)]
pub struct Line {
    bytes: [u8; LINE_CAPACITY],
    len: usize,
}

impl Line {
    /// Contenu brut (CP437).
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    /// Contenu en `&str`, si la ligne ne contient que de l'ASCII.
    ///
    /// Le futur shell (KFS-2) l'utilisera pour découper les commandes.
    pub fn as_str(&self) -> Option<&str> {
        let bytes = self.as_bytes();
        if bytes.is_ascii() { core::str::from_utf8(bytes).ok() } else { None }
    }

    /// Indique si la ligne est vide.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[cfg(kernel_test)]
pub(crate) mod tests {
    use super::*;

    pub const TESTS: &[crate::testing::Test] =
        crate::test_list![insert_in_middle, erase, capacity, take_line];

    fn typed(text: &str) -> LineBuffer {
        let mut line = LineBuffer::new();
        text.bytes().for_each(|byte| assert!(line.insert(byte)));
        line
    }

    fn insert_in_middle() {
        let mut line = typed("kfs");
        line.move_left();
        line.move_left();
        line.insert(b'X');
        assert_eq!(line.as_bytes(), b"kXfs");
        assert_eq!(line.cursor(), 2);
        line.move_home();
        line.move_left();
        assert_eq!(line.cursor(), 0);
        line.move_end();
        line.move_right();
        assert_eq!(line.cursor(), 4);
    }

    fn erase() {
        let mut line = typed("abcd");
        assert!(line.backspace());
        assert_eq!(line.as_bytes(), b"abc");
        line.move_home();
        assert!(!line.backspace());
        assert!(line.delete());
        assert_eq!(line.as_bytes(), b"bc");
        line.move_right();
        line.kill_to_end();
        assert_eq!(line.as_bytes(), b"b");
    }

    fn capacity() {
        let mut line = LineBuffer::new();
        for _ in 0..LINE_CAPACITY {
            assert!(line.insert(b'x'));
        }
        assert!(!line.insert(b'x'));
        assert_eq!(line.len(), LINE_CAPACITY);
    }

    fn take_line() {
        let mut line = typed("help");
        let taken = line.take();
        assert_eq!(taken.as_str(), Some("help"));
        assert!(line.is_empty());
        let mut accented = LineBuffer::new();
        accented.insert(0x82); // é
        assert_eq!(accented.take().as_str(), None);
    }
}
