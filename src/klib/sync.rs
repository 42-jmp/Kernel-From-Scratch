//! [`Mutex`] : verrou actif (*spinlock*) pour protéger les variables globales.
//!
//! # Pourquoi un verrou alors qu'il n'y a qu'un seul fil d'exécution ?
//!
//! Rust interdit de modifier une variable `static` sans synchronisation : le
//! compilateur ne peut pas savoir que le kernel n'a qu'un seul CPU et pas
//! encore d'interruptions. `Mutex` rend la modification **sûre** :
//!
//! ```ignore
//! static COUNTER: Mutex<u32> = Mutex::new(0);
//! *COUNTER.lock() += 1; // verrou relâché automatiquement à la fin de l'instruction
//! ```
//!
//! # À savoir pour KFS-4 (interruptions)
//!
//! Si un gestionnaire d'interruption prend un verrou déjà tenu par le code
//! qu'il a interrompu, il attendra pour toujours (*deadlock*). Il faudra alors
//! prendre ces verrous avec les interruptions coupées
//! (voir [`crate::arch::cpu::without_interrupts`]).

#![allow(unsafe_code)]

use core::cell::UnsafeCell;
use core::fmt;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicBool, Ordering};

/// Verrou d'exclusion mutuelle protégeant une valeur de type `T`.
pub struct Mutex<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: l'accès à `value` est réservé au détenteur du verrou, un seul à la
// fois : partager un `Mutex<T>` entre contextes est donc sûr si `T` peut
// être envoyé d'un contexte à l'autre (`Send`).
unsafe impl<T: Send> Sync for Mutex<T> {}

impl<T> Mutex<T> {
    /// Crée un verrou (utilisable dans un `static`, car `const`).
    pub const fn new(value: T) -> Self {
        Self { locked: AtomicBool::new(false), value: UnsafeCell::new(value) }
    }

    /// Prend le verrou, en attendant activement s'il est déjà pris.
    ///
    /// Le verrou est relâché quand le [`MutexGuard`] renvoyé est détruit.
    pub fn lock(&self) -> MutexGuard<'_, T> {
        loop {
            if let Some(guard) = self.try_lock() {
                return guard;
            }
            while self.is_locked() {
                core::hint::spin_loop();
            }
        }
    }

    /// Essaie de prendre le verrou, sans attendre.
    pub fn try_lock(&self) -> Option<MutexGuard<'_, T>> {
        self.locked
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| MutexGuard { mutex: self })
    }

    /// Indique si le verrou est actuellement pris.
    pub fn is_locked(&self) -> bool {
        self.locked.load(Ordering::Relaxed)
    }
}

impl<T> fmt::Debug for Mutex<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mutex").field("locked", &self.is_locked()).finish_non_exhaustive()
    }
}

/// Preuve que le verrou est tenu ; donne accès à la valeur protégée.
#[derive(Debug)]
pub struct MutexGuard<'a, T> {
    mutex: &'a Mutex<T>,
}

impl<T> Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: l'existence du garde prouve qu'on détient le verrou.
        unsafe { &*self.mutex.value.get() }
    }
}

impl<T> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: l'existence du garde prouve qu'on détient le verrou, et
        // `&mut self` garantit qu'aucune autre référence au garde n'existe.
        unsafe { &mut *self.mutex.value.get() }
    }
}

impl<T> Drop for MutexGuard<'_, T> {
    fn drop(&mut self) {
        self.mutex.locked.store(false, Ordering::Release);
    }
}

#[cfg(kernel_test)]
pub(crate) mod tests {
    use super::*;

    pub const TESTS: &[crate::testing::Test] = crate::test_list![lock_unlock];

    fn lock_unlock() {
        let mutex = Mutex::new(41);
        {
            let mut guard = mutex.lock();
            *guard += 1;
            assert!(mutex.is_locked());
            assert!(mutex.try_lock().is_none());
        }
        assert!(!mutex.is_locked());
        assert_eq!(*mutex.lock(), 42);
    }
}
