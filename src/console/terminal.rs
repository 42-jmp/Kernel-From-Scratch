//! Un terminal = un [`Screen`] + une ligne de saisie avec son invite.
//!
//! ```text
//!   [ INFO ] un message du kernel
//!   kfs-1> echo bonjour_          ← invite + ligne en cours d'édition
//! ```
//!
//! # Messages pendant la saisie
//!
//! Si le kernel affiche un message alors qu'une ligne est en cours de saisie,
//! le terminal fait comme un shell moderne : il efface l'invite, affiche le
//! message, puis redessine l'invite et la saisie en dessous
//! ([`Terminal::suspend_input`] / [`Terminal::resume_input`]).

use super::line::{LINE_CAPACITY, Line, LineBuffer};
use super::screen::{Screen, WIDTH};
use crate::drivers::keyboard::{Key, KeyEvent};
use crate::drivers::vga::{Cell, Color, ColorCode, cp437};

/// Largeur de l'invite `kfs-N> `.
pub const PROMPT_WIDTH: usize = 7;

// Vérifié à la compilation : l'invite et la ligne tiennent sur une ligne d'écran.
const _: () = assert!(PROMPT_WIDTH + LINE_CAPACITY < WIDTH);

/// Couleurs d'un terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// Couleur du texte normal (et du fond de l'écran).
    pub text: ColorCode,
    /// Couleur de l'invite.
    pub prompt: ColorCode,
}

/// Un terminal virtuel.
#[derive(Debug)]
pub struct Terminal {
    screen: Screen,
    line: LineBuffer,
    /// Une ligne est-elle en cours de saisie ?
    editing: bool,
    /// Ligne de l'écran où commence l'invite.
    input_row: usize,
    /// Numéro affiché dans l'invite (1 à 9).
    number: u8,
    theme: Theme,
}

impl Terminal {
    /// Terminal vide (tout à zéro, voir [`Screen::new`]). Appeler [`Terminal::reset`].
    pub const fn new() -> Self {
        const ZERO: ColorCode = ColorCode::new(Color::Black, Color::Black);
        Self {
            screen: Screen::new(),
            line: LineBuffer::new(),
            editing: false,
            input_row: 0,
            number: 0,
            theme: Theme { text: ZERO, prompt: ZERO },
        }
    }

    /// Initialise le terminal numéro `number` avec ses couleurs.
    pub fn reset(&mut self, number: u8, theme: Theme) {
        self.number = number;
        self.theme = theme;
        self.screen.reset(theme.text);
        self.line.clear();
        self.editing = false;
        self.input_row = 0;
    }

    /// L'écran du terminal.
    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    /// L'écran du terminal, modifiable.
    pub fn screen_mut(&mut self) -> &mut Screen {
        &mut self.screen
    }

    /// Couleurs du terminal.
    pub fn theme(&self) -> Theme {
        self.theme
    }

    /// Indique si une ligne est en cours de saisie.
    pub fn is_editing(&self) -> bool {
        self.editing
    }

    /// Affiche l'invite et commence la saisie d'une ligne.
    pub fn start_input(&mut self) {
        if !self.editing {
            self.editing = true;
            self.line.clear();
            self.resume_input();
        }
    }

    /// Retire temporairement l'invite de l'écran avant d'afficher un message.
    pub fn suspend_input(&mut self) {
        if self.editing {
            let blank = Cell::blank(self.theme.text);
            for column in 0..WIDTH {
                self.screen.set_cell(self.input_row, column, blank);
            }
            self.screen.set_cursor(self.input_row, 0);
        }
    }

    /// Redessine l'invite sous le message affiché (voir [`Self::suspend_input`]).
    pub fn resume_input(&mut self) {
        if self.editing {
            if self.screen.cursor().1 != 0 {
                self.screen.new_line();
            }
            self.input_row = self.screen.cursor().0;
            self.draw_input();
        }
    }

    /// Efface l'écran (l'invite éventuelle est redessinée en haut).
    pub fn clear(&mut self) {
        self.screen.clear();
        if self.editing {
            self.input_row = 0;
            self.draw_input();
        }
    }

    /// Traite une touche destinée à la ligne de saisie.
    ///
    /// Renvoie la ligne quand l'utilisateur appuie sur Entrée.
    pub fn handle_key(&mut self, event: KeyEvent) -> Option<Line> {
        if !self.editing {
            return None;
        }
        self.screen.reset_view(); // taper ramène toujours en bas

        let line = &mut self.line;
        match event.key {
            // Raccourcis d'édition façon bash.
            Key::Char(c) if event.mods.ctrl => match c.to_ascii_lowercase() {
                'a' => line.move_home(),
                'e' => line.move_end(),
                'k' => line.kill_to_end(),
                'u' => line.clear(),
                _ => {}
            },
            Key::Char(c) => {
                line.insert(cp437::encode(c));
            }
            Key::Backspace => {
                line.backspace();
            }
            Key::Delete => {
                line.delete();
            }
            Key::Left => line.move_left(),
            Key::Right => line.move_right(),
            Key::Home => line.move_home(),
            Key::End => line.move_end(),
            Key::Escape => line.clear(),
            Key::Enter => return Some(self.submit()),
            _ => {}
        }
        self.draw_input();
        None
    }

    /// Valide la ligne : le curseur passe à la ligne suivante.
    fn submit(&mut self) -> Line {
        self.editing = false;
        self.screen.set_cursor(self.input_row, PROMPT_WIDTH + self.line.len());
        self.screen.new_line();
        self.line.take()
    }

    /// Dessine l'invite + la ligne, et place le curseur.
    fn draw_input(&mut self) {
        let row = self.input_row;
        let prompt = [b'k', b'f', b's', b'-', b'0' + self.number, b'>', b' '];
        let typed = self.line.as_bytes();

        for column in 0..WIDTH {
            let cell = if column < PROMPT_WIDTH {
                Cell::new(prompt[column], self.theme.prompt)
            } else {
                let glyph = typed.get(column - PROMPT_WIDTH).copied().unwrap_or(b' ');
                Cell::new(glyph, self.theme.text)
            };
            self.screen.set_cell(row, column, cell);
        }
        self.screen.set_cursor(row, PROMPT_WIDTH + self.line.cursor());
    }
}

#[cfg(kernel_test)]
pub(crate) mod tests {
    use super::*;
    use crate::drivers::keyboard::Modifiers;
    use crate::klib::{Mutex, MutexGuard};

    pub const TESTS: &[crate::testing::Test] =
        crate::test_list![prompt_and_typing, message_during_input, ctrl_shortcuts];

    const THEME: Theme = Theme {
        text: ColorCode::new(Color::LightGray, Color::Black),
        prompt: ColorCode::new(Color::LightGreen, Color::Black),
    };

    /// Trop gros pour la pile : voir `screen::tests`.
    fn terminal() -> MutexGuard<'static, Terminal> {
        static TEST_TERMINAL: Mutex<Terminal> = Mutex::new(Terminal::new());
        let mut terminal = TEST_TERMINAL.lock();
        terminal.reset(1, THEME);
        terminal
    }

    fn press(terminal: &mut Terminal, key: Key) -> Option<Line> {
        terminal.handle_key(KeyEvent { key, mods: Modifiers::default() })
    }

    fn type_text(terminal: &mut Terminal, text: &str) {
        text.chars().for_each(|c| assert!(press(terminal, Key::Char(c)).is_none()));
    }

    fn row_starts_with(terminal: &Terminal, row: usize, text: &[u8]) -> bool {
        let cells = terminal.screen().visible_row(row);
        text.iter().zip(cells).all(|(&byte, cell)| cell.glyph == byte)
    }

    fn prompt_and_typing() {
        let mut terminal = terminal();
        terminal.start_input();
        type_text(&mut terminal, "help");
        assert!(row_starts_with(&terminal, 0, b"kfs-1> help"));
        assert_eq!(terminal.screen().cursor(), (0, PROMPT_WIDTH + 4));

        let line = press(&mut terminal, Key::Enter).unwrap();
        assert_eq!(line.as_str(), Some("help"));
        assert!(!terminal.is_editing());
        assert_eq!(terminal.screen().cursor(), (1, 0));
    }

    fn message_during_input() {
        let mut terminal = terminal();
        terminal.start_input();
        type_text(&mut terminal, "ab");
        terminal.suspend_input();
        terminal.screen_mut().write_str("message\n");
        terminal.resume_input();
        assert!(row_starts_with(&terminal, 0, b"message"));
        assert!(row_starts_with(&terminal, 1, b"kfs-1> ab"));
    }

    fn ctrl_shortcuts() {
        let mut terminal = terminal();
        terminal.start_input();
        type_text(&mut terminal, "abc");
        let ctrl = Modifiers { ctrl: true, ..Modifiers::default() };
        terminal.handle_key(KeyEvent { key: Key::Char('u'), mods: ctrl });
        assert!(row_starts_with(&terminal, 0, b"kfs-1>    "));
        assert_eq!(terminal.screen().cursor(), (0, PROMPT_WIDTH));
    }
}
