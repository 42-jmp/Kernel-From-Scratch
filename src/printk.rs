//! Macros d'affichage : `kprint!`, `kprintln!`, `printk!` et les logs.
//!
//! Elles s'utilisent exactement comme `print!` / `println!` de Rust :
//!
//! ```ignore
//! kprintln!("42");
//! kprintln!("RAM : {} Mio", total / 1024);
//! kprint_color!(Color::LightRed, "attention\n");
//!
//! kinfo!("clavier : {}", layout.name);   // [ INFO ] clavier : QWERTY (US)
//! kok!("écran prêt");                     // [  OK  ] écran prêt
//! kwarn!("pas de port série");            // [ WARN ] pas de port série
//! kerror!("magic invalide");              // [ERROR ] magic invalide
//! kdebug!("valeur = {:#x}", value);       // port série uniquement
//! printk!(Level::Info, "comme kinfo!");
//! ```
//!
//! Tout ce qui est affiché à l'écran est **aussi** envoyé sur le port série
//! (donc dans le terminal où tourne `make run`). Les messages `kdebug!` ne
//! vont *que* sur le port série, pour ne pas encombrer l'écran.

use core::fmt;

use crate::console;
use crate::drivers::serial;
use crate::drivers::vga::Color;

/// Niveau d'importance d'un message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Détail technique : port série uniquement.
    Debug,
    /// Information.
    Info,
    /// Une étape a réussi.
    Ok,
    /// Problème non bloquant.
    Warn,
    /// Erreur.
    Error,
}

impl Level {
    /// Étiquette affichée entre crochets (toujours 6 caractères).
    pub const fn tag(self) -> &'static str {
        match self {
            Level::Debug => "DEBUG ",
            Level::Info => " INFO ",
            Level::Ok => "  OK  ",
            Level::Warn => " WARN ",
            Level::Error => "ERROR ",
        }
    }

    /// Couleur de l'étiquette à l'écran.
    pub const fn color(self) -> Color {
        match self {
            Level::Debug => Color::DarkGray,
            Level::Info => Color::LightCyan,
            Level::Ok => Color::LightGreen,
            Level::Warn => Color::Yellow,
            Level::Error => Color::LightRed,
        }
    }

    /// Code couleur ANSI pour le terminal de l'hôte (port série).
    const fn ansi_color(self) -> &'static str {
        match self {
            Level::Debug => "\x1b[90m",
            Level::Info => "\x1b[96m",
            Level::Ok => "\x1b[92m",
            Level::Warn => "\x1b[93m",
            Level::Error => "\x1b[91m",
        }
    }
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments<'_>) {
    serial::write_fmt(args);
    console::print(args);
}

#[doc(hidden)]
pub fn _print_color(color: Color, args: fmt::Arguments<'_>) {
    serial::write_fmt(args);
    console::print_colored(color, args);
}

#[doc(hidden)]
pub fn _log(level: Level, args: fmt::Arguments<'_>) {
    serial::write_fmt(format_args!("[{}{}\x1b[0m] {}\n", level.ansi_color(), level.tag(), args));
    if level != Level::Debug {
        console::print_log(level.tag(), level.color(), args);
    }
}

/// Affiche du texte formaté (écran + port série).
#[macro_export]
macro_rules! kprint {
    ($($arg:tt)*) => { $crate::printk::_print(format_args!($($arg)*)) };
}

/// Comme [`kprint!`], avec un retour à la ligne.
#[macro_export]
macro_rules! kprintln {
    () => { $crate::kprint!("\n") };
    ($($arg:tt)*) => { $crate::printk::_print(format_args!("{}\n", format_args!($($arg)*))) };
}

/// Affiche du texte formaté dans une couleur donnée (`Color::…`).
#[macro_export]
macro_rules! kprint_color {
    ($color:expr, $($arg:tt)*) => { $crate::printk::_print_color($color, format_args!($($arg)*)) };
}

/// Affiche un message avec un niveau : `printk!(Level::Warn, "...")`.
#[macro_export]
macro_rules! printk {
    ($level:expr, $($arg:tt)*) => { $crate::printk::_log($level, format_args!($($arg)*)) };
}

/// Message de débogage (port série uniquement).
#[macro_export]
macro_rules! kdebug {
    ($($arg:tt)*) => { $crate::printk!($crate::printk::Level::Debug, $($arg)*) };
}

/// Message d'information : `[ INFO ] ...`.
#[macro_export]
macro_rules! kinfo {
    ($($arg:tt)*) => { $crate::printk!($crate::printk::Level::Info, $($arg)*) };
}

/// Étape réussie : `[  OK  ] ...`.
#[macro_export]
macro_rules! kok {
    ($($arg:tt)*) => { $crate::printk!($crate::printk::Level::Ok, $($arg)*) };
}

/// Avertissement : `[ WARN ] ...`.
#[macro_export]
macro_rules! kwarn {
    ($($arg:tt)*) => { $crate::printk!($crate::printk::Level::Warn, $($arg)*) };
}

/// Erreur : `[ERROR ] ...`.
#[macro_export]
macro_rules! kerror {
    ($($arg:tt)*) => { $crate::printk!($crate::printk::Level::Error, $($arg)*) };
}

/// Écrit uniquement sur le port série.
#[macro_export]
macro_rules! serial_print {
    ($($arg:tt)*) => { $crate::drivers::serial::write_fmt(format_args!($($arg)*)) };
}

/// Comme [`serial_print!`], avec un retour à la ligne.
#[macro_export]
macro_rules! serial_println {
    () => { $crate::serial_print!("\n") };
    ($($arg:tt)*) => { $crate::serial_print!("{}\n", format_args!($($arg)*)) };
}
