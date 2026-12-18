//! Fonctions mémoire exigées par le compilateur (`memcpy`, `memset`…).
//!
//! Même sans libc, `rustc`/LLVM génèrent des appels à ces fonctions (copie
//! d'une grosse structure, `slice::copy_from_slice`, `fill`…). Il faut donc
//! les fournir, sous leur nom C exact (`#[unsafe(no_mangle)]`).
//!
//! Piège classique : LLVM reconnaît une boucle de copie et la remplace par…
//! un appel à `memcpy`, ce qui donnerait ici une récursion infinie. Les accès
//! *volatils* l'empêchent de faire cette transformation.
//!
//! Le code du kernel n'appelle jamais ces fonctions directement : il utilise
//! les méthodes sûres de Rust (`copy_from_slice`, `fill`, `==`…), qui les
//! appellent pour lui.
//!
//! Les signatures (`c_void`, `c_int`) sont exactement celles de la libc C,
//! sinon rustc avertit (`suspicious_runtime_symbol_definitions`).

#![allow(unsafe_code)]

use core::ffi::{c_int, c_void};

/// Copie `n` octets de `src` vers `dest` (zones disjointes).
///
/// # Safety
/// `src` et `dest` doivent être valides pour `n` octets et ne pas se chevaucher.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcpy(dest: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    let (d, s) = (dest.cast::<u8>(), src.cast::<u8>());
    for i in 0..n {
        // SAFETY: `i < n`, les deux zones sont valides (contrat de la fonction).
        unsafe { d.add(i).write_volatile(s.add(i).read_volatile()) };
    }
    dest
}

/// Copie `n` octets de `src` vers `dest`, les zones pouvant se chevaucher.
///
/// # Safety
/// `src` et `dest` doivent être valides pour `n` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memmove(dest: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    if (dest as usize) <= (src as usize) {
        // Copie vers l'avant : on ne lit jamais un octet déjà écrasé.
        // SAFETY: même contrat que `memcpy`.
        return unsafe { memcpy(dest, src, n) };
    }
    // Copie vers l'arrière, pour la même raison.
    let (d, s) = (dest.cast::<u8>(), src.cast::<u8>());
    for i in (0..n).rev() {
        // SAFETY: `i < n`, les deux zones sont valides (contrat de la fonction).
        unsafe { d.add(i).write_volatile(s.add(i).read_volatile()) };
    }
    dest
}

/// Remplit `n` octets à partir de `dest` avec l'octet `value`.
///
/// # Safety
/// `dest` doit être valide en écriture pour `n` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memset(dest: *mut c_void, value: c_int, n: usize) -> *mut c_void {
    let d = dest.cast::<u8>();
    for i in 0..n {
        // SAFETY: `i < n`, la zone est valide (contrat de la fonction).
        unsafe { d.add(i).write_volatile(value as u8) };
    }
    dest
}

/// Compare `n` octets : 0 si égaux, sinon la différence du premier écart.
///
/// # Safety
/// `a` et `b` doivent être valides en lecture pour `n` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> c_int {
    let (a, b) = (a.cast::<u8>(), b.cast::<u8>());
    for i in 0..n {
        // SAFETY: `i < n`, les deux zones sont valides (contrat de la fonction).
        let (x, y) = unsafe { (a.add(i).read_volatile(), b.add(i).read_volatile()) };
        if x != y {
            return i32::from(x) - i32::from(y);
        }
    }
    0
}

/// Variante de `memcmp` utilisée par LLVM quand seul « égal / différent » compte.
///
/// # Safety
/// Même contrat que [`memcmp`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bcmp(a: *const c_void, b: *const c_void, n: usize) -> c_int {
    // SAFETY: même contrat que `memcmp`.
    unsafe { memcmp(a, b, n) }
}

#[cfg(kernel_test)]
pub(crate) mod tests {
    pub const TESTS: &[crate::testing::Test] =
        crate::test_list![copy_and_fill, overlapping_move_forward, overlapping_move_backward, compare];

    // Ces tests passent par les API sûres de Rust, qui appellent nos fonctions.

    fn copy_and_fill() {
        let mut buffer = [0u8; 64];
        buffer.fill(0xAB);
        assert!(buffer.iter().all(|&b| b == 0xAB));
        let source = [7u8; 64];
        buffer.copy_from_slice(&source);
        assert_eq!(buffer, source);
    }

    fn overlapping_move_forward() {
        let mut data = [1, 2, 3, 4, 5, 6];
        data.copy_within(2.., 0);
        assert_eq!(data, [3, 4, 5, 6, 5, 6]);
    }

    fn overlapping_move_backward() {
        let mut data = [1, 2, 3, 4, 5, 6];
        data.copy_within(..4, 2);
        assert_eq!(data, [1, 2, 1, 2, 3, 4]);
    }

    fn compare() {
        let a = [1u8; 40];
        let mut b = [1u8; 40];
        assert!(a == b);
        b[39] = 2;
        assert!(a != b);
    }
}
