//! [`FixedStr`] : une chaîne de capacité fixe, sans allocation.
//!
//! Tant qu'il n'y a pas d'allocateur (KFS-3), `String` n'existe pas.
//! `FixedStr<N>` stocke jusqu'à `N` octets UTF-8 directement dans la structure
//! (donc sur la pile ou dans une variable globale) et accepte `write!` :
//!
//! ```ignore
//! use core::fmt::Write;
//! let mut text = FixedStr::<32>::new();
//! write!(text, "{} Kio", 640).unwrap();
//! assert_eq!(text.as_str(), "640 Kio");
//! ```

use core::fmt;
use core::ops::Deref;

/// Erreur : la chaîne est pleine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapacityError;

/// Chaîne UTF-8 de `N` octets maximum.
#[derive(Clone, Copy)]
pub struct FixedStr<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> FixedStr<N> {
    /// Chaîne vide.
    pub const fn new() -> Self {
        Self { bytes: [0; N], len: 0 }
    }

    /// Construit une chaîne à partir d'octets quelconques : les caractères
    /// ASCII imprimables sont gardés, les autres deviennent `?`.
    pub fn from_ascii_lossy(bytes: &[u8]) -> Self {
        let mut text = Self::new();
        for &byte in bytes {
            let c = if byte.is_ascii_graphic() || byte == b' ' { byte as char } else { '?' };
            if text.push(c).is_err() {
                break;
            }
        }
        text
    }

    /// Ajoute un caractère.
    pub fn push(&mut self, c: char) -> Result<(), CapacityError> {
        let mut utf8 = [0u8; 4];
        self.push_str(c.encode_utf8(&mut utf8))
    }

    /// Ajoute un texte **en entier**, ou rien du tout s'il ne rentre pas.
    pub fn push_str(&mut self, text: &str) -> Result<(), CapacityError> {
        let end = self.len + text.len();
        if end > N {
            return Err(CapacityError);
        }
        self.bytes[self.len..end].copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }

    /// Le contenu, sous forme de `&str`.
    pub fn as_str(&self) -> &str {
        // On n'ajoute jamais que des `&str` complets : le contenu est donc
        // toujours de l'UTF-8 valide et `unwrap_or` ne sert jamais.
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }

    /// Capacité maximale en octets.
    pub const fn capacity(&self) -> usize {
        N
    }

    /// Vide la chaîne.
    pub fn clear(&mut self) {
        self.len = 0;
    }
}

impl<const N: usize> Default for FixedStr<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Deref for FixedStr<N> {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl<const N: usize> fmt::Write for FixedStr<N> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.push_str(text).map_err(|_| fmt::Error)
    }
}

impl<const N: usize> fmt::Display for FixedStr<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl<const N: usize> fmt::Debug for FixedStr<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

#[cfg(kernel_test)]
pub(crate) mod tests {
    use super::*;
    use core::fmt::Write;

    pub const TESTS: &[crate::testing::Test] = crate::test_list![push_and_format, overflow, lossy];

    fn push_and_format() {
        let mut text = FixedStr::<16>::new();
        write!(text, "{}+{}", 40, 2).unwrap();
        assert_eq!(text.as_str(), "40+2");
        text.push('é').unwrap();
        assert_eq!(text.len(), 6);
        text.clear();
        assert!(text.is_empty());
    }

    fn overflow() {
        let mut text = FixedStr::<4>::new();
        text.push_str("abc").unwrap();
        assert_eq!(text.push_str("de"), Err(CapacityError));
        assert_eq!(text.as_str(), "abc");
        assert!(write!(text, "xyz").is_err());
    }

    fn lossy() {
        let text = FixedStr::<8>::from_ascii_lossy(b"GR\x01UB");
        assert_eq!(text.as_str(), "GR?UB");
    }
}
