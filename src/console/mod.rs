//! La console : plusieurs terminaux virtuels affichés sur l'écran VGA.
//!
//! ```text
//!   ┌──────────────────────────────────────────────┐
//!   │ terminal actif (24 lignes, avec historique)  │  ← Terminal / Screen
//!   │ kfs-1> _                                     │
//!   ├──────────────────────────────────────────────┤
//!   │ KFS  1  2  3  4 │ us │      F1-F4 tty  ...   │  ← barre d'état
//!   └──────────────────────────────────────────────┘
//! ```
//!
//! | Fichier         | Rôle                                                   |
//! |-----------------|--------------------------------------------------------|
//! | [`screen`]      | Grille de caractères, curseur, défilement, historique  |
//! | [`line`](mod@line)        | Édition de la ligne tapée au clavier                   |
//! | [`terminal`]    | Écran + invite + ligne de saisie                       |
//! | `mod.rs` (ici)  | Les 4 terminaux, l'affichage sur le VGA, l'API publique|
//!
//! Tout le module est **sans `unsafe`** : il ne parle au matériel qu'à
//! travers [`crate::drivers::vga`].
//!
//! # Affichage
//!
//! Chaque terminal écrit dans sa propre mémoire. Après chaque opération,
//! `Console::render` recopie le terminal actif sur l'écran VGA, en ne
//! modifiant que les cases qui ont changé (une écriture dans la mémoire
//! vidéo est lente sous QEMU/KVM).
//!
//! Pour afficher du texte, on utilise les macros de [`crate::printk`](mod@crate::printk)
//! (`kprintln!`, `kinfo!`…) plutôt que ces fonctions directement.

pub mod line;
pub mod screen;
pub mod terminal;

use core::fmt::{self, Write};

pub use line::Line;
pub use terminal::Theme;

use crate::drivers::keyboard::KeyEvent;
use crate::drivers::vga::{self, Cell, Color, ColorCode};
use crate::klib::Mutex;
use screen::WIDTH;
use terminal::Terminal;

/// Nombre de terminaux virtuels (F1 à F4).
pub const SCREEN_COUNT: usize = 4;

/// Couleurs de chaque terminal.
const THEMES: [Theme; SCREEN_COUNT] = [
    Theme {
        text: ColorCode::new(Color::LightGray, Color::Black),
        prompt: ColorCode::new(Color::LightGreen, Color::Black),
    },
    Theme {
        text: ColorCode::new(Color::White, Color::Blue),
        prompt: ColorCode::new(Color::Yellow, Color::Blue),
    },
    Theme {
        text: ColorCode::new(Color::LightGreen, Color::Black),
        prompt: ColorCode::new(Color::LightCyan, Color::Black),
    },
    Theme {
        text: ColorCode::new(Color::Black, Color::LightGray),
        prompt: ColorCode::new(Color::Red, Color::LightGray),
    },
];

/// Ligne VGA de la barre d'état (la dernière).
const STATUS_ROW: usize = vga::HEIGHT - 1;
const STATUS_COLOR: ColorCode = ColorCode::new(Color::Black, Color::LightGray);
const STATUS_ACCENT: ColorCode = ColorCode::new(Color::White, Color::Blue);
const STATUS_WARNING: ColorCode = ColorCode::new(Color::Black, Color::Yellow);

/// L'ensemble des terminaux et l'état de l'affichage.
#[derive(Debug)]
pub struct Console {
    terminals: [Terminal; SCREEN_COUNT],
    active: usize,
    /// Copie de ce qui est actuellement à l'écran VGA.
    frame: [Cell; vga::WIDTH * vga::HEIGHT],
    /// `false` tant que `frame` ne reflète pas l'écran (au démarrage).
    frame_valid: bool,
}

impl Console {
    /// Console vide.
    ///
    /// Tous les champs valent zéro : le compilateur place alors la console
    /// (~150 Kio) dans `.bss`, qui n'occupe aucune place dans le binaire ni
    /// dans l'ISO. Une seule valeur non nulle et tout irait dans `.data` !
    pub const fn new() -> Self {
        Self {
            terminals: [const { Terminal::new() }; SCREEN_COUNT],
            active: 0,
            frame: [Cell::new(0, ColorCode::new(Color::Black, Color::Black)); vga::WIDTH * vga::HEIGHT],
            frame_valid: false,
        }
    }

    fn init(&mut self) {
        for (index, terminal) in self.terminals.iter_mut().enumerate() {
            terminal.reset(index as u8 + 1, THEMES[index]);
        }
        self.active = 0;
        self.frame_valid = false;
    }

    fn active_terminal(&mut self) -> &mut Terminal {
        &mut self.terminals[self.active]
    }

    /// Écrit sur le terminal `index`, éventuellement avec une couleur de texte.
    fn write(&mut self, index: usize, color: Option<Color>, args: fmt::Arguments<'_>) {
        let terminal = &mut self.terminals[index];
        terminal.suspend_input();
        write_colored(terminal, color, args);
        terminal.resume_input();
    }

    /// Écrit `[TAG] message\n` avec le tag en couleur, en une seule fois.
    fn write_log(&mut self, tag: &str, tag_color: Color, args: fmt::Arguments<'_>) {
        let terminal = self.active_terminal();
        terminal.suspend_input();
        write_colored(terminal, None, format_args!("["));
        write_colored(terminal, Some(tag_color), format_args!("{tag}"));
        write_colored(terminal, None, format_args!("] {args}\n"));
        terminal.resume_input();
    }

    /// Recopie le terminal actif et la barre d'état sur l'écran VGA.
    fn render(&mut self) {
        let terminal = &self.terminals[self.active];
        let screen = terminal.screen();
        let frame = &mut self.frame;
        let force = !self.frame_valid;

        for row in 0..screen::HEIGHT {
            for (column, &cell) in screen.visible_row(row).iter().enumerate() {
                update_cell(frame, force, row, column, cell);
            }
        }
        let status = self.status_bar();
        for (column, &cell) in status.iter().enumerate() {
            update_cell(&mut self.frame, force, STATUS_ROW, column, cell);
        }
        self.frame_valid = true;

        // Curseur matériel : visible seulement en bas de l'historique.
        let screen = self.terminals[self.active].screen();
        if screen.view_offset() == 0 {
            let (row, column) = screen.cursor();
            vga::registers::move_cursor(row, column);
            vga::registers::enable_cursor();
        } else {
            vga::registers::disable_cursor();
        }
    }

    /// Construit la barre d'état.
    fn status_bar(&self) -> [Cell; WIDTH] {
        let mut bar = StatusBar::new();
        bar.text(" KFS ", STATUS_ACCENT);
        bar.text(" ", STATUS_COLOR);
        for index in 0..SCREEN_COUNT {
            let color = if index == self.active { STATUS_ACCENT } else { STATUS_COLOR };
            let _ = write!(bar.with_color(color), " {} ", index + 1);
        }
        let offset = self.terminals[self.active].screen().view_offset();
        if offset > 0 {
            let _ = write!(bar.with_color(STATUS_WARNING), " \u{2191} {offset} ");
        }
        bar.right_aligned("F1-F4 screens  PgUp/PgDn scroll ", STATUS_COLOR);
        bar.cells
    }
}

/// Écrit sur un terminal, en changeant temporairement la couleur du texte.
fn write_colored(terminal: &mut Terminal, color: Option<Color>, args: fmt::Arguments<'_>) {
    let screen = terminal.screen_mut();
    let saved = screen.color();
    if let Some(color) = color {
        screen.set_color(saved.with_foreground(color));
    }
    let _ = screen.write_fmt(args);
    screen.set_color(saved);
}

/// Écrit une case sur le VGA seulement si elle a changé.
fn update_cell(frame: &mut [Cell], force: bool, row: usize, column: usize, cell: Cell) {
    let index = row * vga::WIDTH + column;
    if force || frame[index] != cell {
        frame[index] = cell;
        vga::buffer::write(row, column, cell);
    }
}

/// Petit outil pour remplir la barre d'état de gauche à droite.
struct StatusBar {
    cells: [Cell; WIDTH],
    column: usize,
    color: ColorCode,
}

impl StatusBar {
    fn new() -> Self {
        Self { cells: [Cell::blank(STATUS_COLOR); WIDTH], column: 0, color: STATUS_COLOR }
    }

    fn with_color(&mut self, color: ColorCode) -> &mut Self {
        self.color = color;
        self
    }

    fn text(&mut self, text: &str, color: ColorCode) {
        self.color = color;
        let _ = self.write_str(text);
    }

    /// Écrit le texte collé au bord droit, s'il reste assez de place.
    fn right_aligned(&mut self, text: &str, color: ColorCode) {
        let length = text.chars().count();
        if self.column + length < WIDTH {
            self.column = WIDTH - length;
            self.text(text, color);
        }
    }
}

impl fmt::Write for StatusBar {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for c in text.chars() {
            if self.column < WIDTH {
                self.cells[self.column] = Cell::new(vga::cp437::encode(c), self.color);
                self.column += 1;
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// API publique : chaque fonction prend le verrou, agit, puis redessine.
// ---------------------------------------------------------------------------

/// La console globale.
static CONSOLE: Mutex<Console> = Mutex::new(Console::new());

/// Exécute `action` sur la console puis met l'écran à jour.
///
/// Attention : ne jamais appeler `kprintln!` dans `action` (le verrou est
/// déjà pris : le kernel se bloquerait).
fn with_console<R>(action: impl FnOnce(&mut Console) -> R) -> R {
    let mut console = CONSOLE.lock();
    let result = action(&mut console);
    console.render();
    result
}

/// Initialise l'écran : couleurs, curseur, terminaux vides.
pub fn init() {
    vga::registers::disable_blinking();
    vga::registers::enable_cursor();
    with_console(Console::init);
}

/// Affiche du texte formaté sur le terminal actif (utilisé par `kprint!`).
pub fn print(args: fmt::Arguments<'_>) {
    with_console(|console| console.write(console.active, None, args));
}

/// Affiche du texte d'une certaine couleur sur le terminal actif.
pub fn print_colored(color: Color, args: fmt::Arguments<'_>) {
    with_console(|console| console.write(console.active, Some(color), args));
}

/// Affiche du texte sur un terminal précis (même s'il n'est pas visible).
pub fn print_on(index: usize, args: fmt::Arguments<'_>) {
    with_console(|console| console.write(index % SCREEN_COUNT, None, args));
}

/// Affiche une ligne de log `[TAG] message` (utilisé par `kinfo!`…).
pub fn print_log(tag: &str, tag_color: Color, args: fmt::Arguments<'_>) {
    with_console(|console| console.write_log(tag, tag_color, args));
}

/// Change durablement les couleurs du terminal actif.
pub fn set_color(foreground: Color, background: Color) {
    with_console(|console| {
        console.active_terminal().screen_mut().set_color(ColorCode::new(foreground, background));
    });
}

/// Rétablit les couleurs d'origine du terminal actif.
pub fn reset_color() {
    with_console(|console| {
        let terminal = console.active_terminal();
        let color = terminal.theme().text;
        terminal.screen_mut().set_color(color);
    });
}

/// Efface le terminal actif (l'historique reste consultable).
pub fn clear() {
    with_console(|console| console.active_terminal().clear());
}

/// Numéro (à partir de 0) du terminal affiché.
pub fn active_screen() -> usize {
    CONSOLE.lock().active
}

/// Affiche le terminal `index` (0 à [`SCREEN_COUNT`] - 1).
pub fn switch_to(index: usize) {
    if index < SCREEN_COUNT {
        with_console(|console| console.active = index);
    }
}

/// Passe au terminal suivant (en boucle).
pub fn next_screen() {
    switch_to((active_screen() + 1) % SCREEN_COUNT);
}

/// Passe au terminal précédent (en boucle).
pub fn previous_screen() {
    switch_to((active_screen() + SCREEN_COUNT - 1) % SCREEN_COUNT);
}

/// Remonte dans l'historique du terminal actif.
pub fn scroll_up(lines: usize) {
    with_console(|console| console.active_terminal().screen_mut().scroll_view_up(lines));
}

/// Redescend dans l'historique du terminal actif.
pub fn scroll_down(lines: usize) {
    with_console(|console| console.active_terminal().screen_mut().scroll_view_down(lines));
}

/// Affiche l'invite sur le terminal actif et attend une ligne.
pub fn start_input() {
    with_console(|console| console.active_terminal().start_input());
}

/// Affiche l'invite sur tous les terminaux.
pub fn start_input_everywhere() {
    with_console(|console| console.terminals.iter_mut().for_each(Terminal::start_input));
}

/// Transmet une touche à la ligne de saisie du terminal actif.
///
/// Renvoie la ligne quand l'utilisateur valide avec Entrée.
pub fn handle_key(event: KeyEvent) -> Option<Line> {
    with_console(|console| console.active_terminal().handle_key(event))
}
