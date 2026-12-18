//! Mini-framework de tests **exécutés dans le kernel**, sous QEMU.
//!
//! Le `#[test]` habituel de Rust a besoin de `std` : inutilisable ici. On
//! compile donc une version spéciale du kernel (`--cfg kernel_test`) qui, au
//! lieu de démarrer normalement, lance tous les tests puis quitte QEMU avec
//! un code de succès ou d'échec. `make test` fait tout cela automatiquement.
//!
//! # Ajouter des tests à un module
//!
//! ```ignore
//! #[cfg(kernel_test)]
//! pub(crate) mod tests {
//!     use super::*;
//!
//!     pub const TESTS: &[crate::testing::Test] = crate::test_list![addition];
//!
//!     fn addition() {
//!         assert_eq!(2 + 2, 4);
//!     }
//! }
//! ```
//!
//! puis ajouter `my_module::tests::TESTS` dans [`SUITES`] ci-dessous.
//! Un test réussit s'il se termine, échoue s'il panique.

use core::sync::atomic::{AtomicUsize, Ordering};

use crate::arch::qemu::{self, ExitCode};

/// Un test : un nom et une fonction.
#[derive(Debug, Clone, Copy)]
pub struct Test {
    /// Nom affiché (chemin de la fonction).
    pub name: &'static str,
    /// Fonction de test : doit paniquer en cas d'échec.
    pub run: fn(),
}

/// Construit une liste de [`Test`] à partir de noms de fonctions.
#[macro_export]
macro_rules! test_list {
    ($($test:path),* $(,)?) => {
        &[$($crate::testing::Test { name: stringify!($test), run: $test }),*]
    };
}

/// Toutes les suites de tests du kernel : `(nom du module, tests)`.
const SUITES: &[(&str, &[Test])] = &[
    ("arch::multiboot", crate::arch::multiboot::tests::TESTS),
    ("klib::mem", crate::klib::mem::tests::TESTS),
    ("klib::string", crate::klib::string::tests::TESTS),
    ("klib::fixed_str", crate::klib::fixed_str::tests::TESTS),
    ("klib::sync", crate::klib::sync::tests::TESTS),
    ("vga::color", crate::drivers::vga::color::tests::TESTS),
    ("vga::cp437", crate::drivers::vga::cp437::tests::TESTS),
    ("keyboard::scancode", crate::drivers::keyboard::scancode::tests::TESTS),
    ("keyboard::layout", crate::drivers::keyboard::layout::tests::TESTS),
    ("keyboard", crate::drivers::keyboard::tests::TESTS),
    ("console::line", crate::console::line::tests::TESTS),
    ("console::screen", crate::console::screen::tests::TESTS),
    ("console::terminal", crate::console::terminal::tests::TESTS),
];

static PASSED: AtomicUsize = AtomicUsize::new(0);

/// Lance tous les tests, affiche le bilan sur le port série et quitte QEMU.
pub fn run() -> ! {
    let total: usize = SUITES.iter().map(|(_, tests)| tests.len()).sum();
    serial_println!("\nRunning {} kernel tests\n", total);

    for (suite, tests) in SUITES {
        for test in tests.iter() {
            serial_print!("  {}::{} ... ", suite, test.name);
            (test.run)();
            serial_println!("\x1b[92mok\x1b[0m");
            PASSED.fetch_add(1, Ordering::Relaxed);
        }
    }

    serial_println!("\n\x1b[92mtest result: ok.\x1b[0m {} passed\n", total);
    qemu::exit(ExitCode::Success)
}

/// Appelé par le gestionnaire de panique : le test en cours a échoué.
pub fn on_panic() -> ! {
    serial_println!("\x1b[91mFAILED\x1b[0m");
    serial_println!(
        "\n\x1b[91mtest result: FAILED.\x1b[0m {} passed before the failure\n",
        PASSED.load(Ordering::Relaxed)
    );
    qemu::exit(ExitCode::Failure)
}
