//! Helpers de chaînes de caractères de style C (`strlen`, `strcmp`, …).
//!
//! Les versions `unsafe` travaillent sur des chaînes terminées par un octet
//! nul. Les versions sûres équivalentes sur tranches sont fournies pour le
//! code Rust du kernel.

#![allow(dead_code)]

/// Longueur d'une chaîne C, sans compter l'octet nul final.
///
/// # Safety
/// `s` doit pointer vers une chaîne terminée par un octet nul valide.
pub unsafe fn strlen(s: *const u8) -> usize {
    let mut len = 0;
    while unsafe { *s.add(len) } != 0 {
        len += 1;
    }
    len
}

/// Compare deux chaînes C. Retourne 0 si elles sont égales, une valeur
/// négative si `a < b` et positive si `a > b`.
///
/// # Safety
/// `a` et `b` doivent pointer vers des chaînes terminées par un octet nul.
pub unsafe fn strcmp(a: *const u8, b: *const u8) -> i32 {
    let mut i = 0;
    loop {
        let (x, y) = unsafe { (*a.add(i), *b.add(i)) };
        if x != y || x == 0 {
            return i32::from(x) - i32::from(y);
        }
        i += 1;
    }
}

/// Compare au plus `n` octets de deux chaînes C.
///
/// # Safety
/// Mêmes exigences que [`strcmp`], pour les `n` premiers octets au plus.
pub unsafe fn strncmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    for i in 0..n {
        let (x, y) = unsafe { (*a.add(i), *b.add(i)) };
        if x != y || x == 0 {
            return i32::from(x) - i32::from(y);
        }
    }
    0
}

/// Longueur d'une tranche d'octets jusqu'au premier octet nul (ou sa taille).
pub fn strlen_bytes(s: &[u8]) -> usize {
    s.iter().position(|&b| b == 0).unwrap_or(s.len())
}

/// Compare deux tranches d'octets comme `strcmp`, en s'arrêtant au premier
/// octet nul.
pub fn strcmp_bytes(a: &[u8], b: &[u8]) -> i32 {
    let (a, b) = (&a[..strlen_bytes(a)], &b[..strlen_bytes(b)]);
    for (&x, &y) in a.iter().zip(b) {
        if x != y {
            return i32::from(x) - i32::from(y);
        }
    }
    a.len() as i32 - b.len() as i32
}
