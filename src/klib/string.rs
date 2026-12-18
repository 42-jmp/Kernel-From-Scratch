//! Fonctions de chaînes de style C, en version **sûre**.
//!
//! En C, une chaîne est un pointeur vers des octets terminés par `\0`. En
//! Rust, on manipule des *tranches* (`&[u8]`) qui connaissent leur longueur :
//! impossible de lire en dehors. Pour rester fidèle au C, chaque fonction
//! s'arrête au premier octet nul **ou** à la fin de la tranche.
//!
//! ```ignore
//! assert_eq!(strlen(b"42\0garbage"), 2);
//! assert_eq!(strcmp(b"abc", b"abd"), -1);
//! assert_eq!(atoi("-42"), Some(-42));
//! ```

/// Longueur de la chaîne, sans compter le `\0` final.
pub fn strlen(s: &[u8]) -> usize {
    s.iter().position(|&byte| byte == 0).unwrap_or(s.len())
}

/// Octet à la position `index`, ou `0` après la fin (comme le `\0` du C).
fn byte_at(s: &[u8], index: usize) -> u8 {
    s.get(index).copied().unwrap_or(0)
}

/// Compare deux chaînes.
///
/// Renvoie `0` si elles sont égales, une valeur négative si `a < b`,
/// positive si `a > b` (différence des premiers octets distincts).
pub fn strcmp(a: &[u8], b: &[u8]) -> i32 {
    strncmp(a, b, usize::MAX)
}

/// Compare au plus `n` octets de deux chaînes (voir [`strcmp`]).
pub fn strncmp(a: &[u8], b: &[u8], n: usize) -> i32 {
    let mut i = 0;
    while i < n {
        let (x, y) = (byte_at(a, i), byte_at(b, i));
        if x != y || x == 0 {
            return i32::from(x) - i32::from(y);
        }
        i += 1;
    }
    0
}

/// Position du premier octet `c` dans la chaîne, s'il existe.
pub fn strchr(s: &[u8], c: u8) -> Option<usize> {
    s[..strlen(s)].iter().position(|&byte| byte == c)
}

/// Copie `src` dans `dst` en tronquant si besoin et en ajoutant toujours un
/// `\0` final (si `dst` n'est pas vide).
///
/// Renvoie `strlen(src)` : si le résultat est `>= dst.len()`, la copie a été
/// tronquée (même convention que `strlcpy` de BSD).
pub fn strlcpy(dst: &mut [u8], src: &[u8]) -> usize {
    let src_len = strlen(src);
    if let Some(room) = dst.len().checked_sub(1) {
        let copied = src_len.min(room);
        dst[..copied].copy_from_slice(&src[..copied]);
        dst[copied] = 0;
    }
    src_len
}

/// Convertit un texte en entier signé (`"42"`, `"-7"`, `"+3"`).
///
/// Contrairement à l'`atoi` du C, renvoie `None` en cas d'erreur (texte vide,
/// caractère invalide, dépassement) au lieu d'un résultat silencieusement faux.
pub fn atoi(text: &str) -> Option<i32> {
    let (negative, digits) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    let magnitude = parse_unsigned(digits, 10)?;
    if negative {
        0i32.checked_sub_unsigned(magnitude)
    } else {
        i32::try_from(magnitude).ok()
    }
}

/// Convertit un nombre non signé, en décimal ou en hexadécimal (`0x…`).
///
/// Pratique pour un futur shell : `parse_number("0xB8000")`.
pub fn parse_number(text: &str) -> Option<u32> {
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => parse_unsigned(hex, 16),
        None => parse_unsigned(text, 10),
    }
}

fn parse_unsigned(digits: &str, radix: u32) -> Option<u32> {
    if digits.is_empty() {
        return None;
    }
    digits.chars().try_fold(0u32, |total, c| {
        let digit = c.to_digit(radix)?;
        total.checked_mul(radix)?.checked_add(digit)
    })
}

#[cfg(kernel_test)]
pub(crate) mod tests {
    use super::*;

    pub const TESTS: &[crate::testing::Test] =
        crate::test_list![length, compare, compare_n, find_char, bounded_copy, integers];

    fn length() {
        assert_eq!(strlen(b""), 0);
        assert_eq!(strlen(b"42"), 2);
        assert_eq!(strlen(b"42\0kfs"), 2);
    }

    fn compare() {
        assert_eq!(strcmp(b"kfs", b"kfs"), 0);
        assert_eq!(strcmp(b"kfs\0x", b"kfs"), 0);
        assert!(strcmp(b"abc", b"abd") < 0);
        assert!(strcmp(b"abd", b"abc") > 0);
        assert!(strcmp(b"ab", b"abc") < 0);
    }

    fn compare_n() {
        assert_eq!(strncmp(b"kernel", b"kfs", 1), 0);
        assert!(strncmp(b"kernel", b"kfs", 2) < 0);
        assert_eq!(strncmp(b"a", b"b", 0), 0);
    }

    fn find_char() {
        assert_eq!(strchr(b"hello", b'l'), Some(2));
        assert_eq!(strchr(b"he\0llo", b'l'), None);
    }

    fn bounded_copy() {
        let mut dst = [0xFFu8; 4];
        assert_eq!(strlcpy(&mut dst, b"42"), 2);
        assert_eq!(&dst[..3], b"42\0");
        assert_eq!(strlcpy(&mut dst, b"kernel"), 6);
        assert_eq!(&dst, b"ker\0");
        assert_eq!(strlcpy(&mut [], b"x"), 1);
    }

    fn integers() {
        assert_eq!(atoi("42"), Some(42));
        assert_eq!(atoi("-42"), Some(-42));
        assert_eq!(atoi("+7"), Some(7));
        assert_eq!(atoi("-2147483648"), Some(i32::MIN));
        assert_eq!(atoi("2147483648"), None);
        assert_eq!(atoi("4a"), None);
        assert_eq!(atoi("-"), None);
        assert_eq!(parse_number("0xB8000"), Some(0xB8000));
        assert_eq!(parse_number("1024"), Some(1024));
        assert_eq!(parse_number("0x"), None);
    }
}
