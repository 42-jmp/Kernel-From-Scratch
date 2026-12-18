//! Un écran virtuel : grille de caractères, curseur, couleur, historique.
//!
//! Le contenu est gardé **en RAM** (pas dans la mémoire vidéo) : on peut
//! ainsi avoir plusieurs écrans, n'en afficher qu'un, et remonter dans
//! l'historique de ce qui a défilé.
//!
//! ```text
//!   cells (SCROLLBACK + HEIGHT lignes)
//!   ┌─────────────────────────┐
//!   │ historique (ancien)     │  ← lignes sorties par le haut
//!   │ ...                     │
//!   ├─────────────────────────┤  ← ligne SCROLLBACK
//!   │ zone « vivante »        │  ← HEIGHT lignes : là où l'on écrit
//!   │ (le curseur est ici)    │
//!   └─────────────────────────┘
//! ```
//!
//! Quand on remonte dans l'historique (`scroll_view_up`), seule la *vue*
//! change : l'écriture continue dans la zone vivante.

use core::fmt;

use crate::drivers::vga::{Cell, Color, ColorCode, cp437};

/// Largeur d'un écran, en caractères.
pub const WIDTH: usize = crate::drivers::vga::WIDTH;
/// Hauteur d'un écran (la dernière ligne VGA est réservée à la barre d'état).
pub const HEIGHT: usize = crate::drivers::vga::HEIGHT - 1;
/// Nombre de lignes d'historique conservées au-dessus de l'écran.
pub const SCROLLBACK: usize = 200;
/// Largeur d'une tabulation.
pub const TAB_WIDTH: usize = 4;

const ROWS: usize = SCROLLBACK + HEIGHT;

/// Un écran virtuel.
#[derive(Debug)]
pub struct Screen {
    cells: [Cell; WIDTH * ROWS],
    /// Ligne du curseur dans la zone vivante (`0..HEIGHT`).
    row: usize,
    /// Colonne du curseur (`0..=WIDTH`, voir [`Screen::put_glyph`]).
    column: usize,
    color: ColorCode,
    /// Nombre de lignes réellement présentes dans l'historique.
    history: usize,
    /// De combien de lignes la vue est remontée (0 = vue normale).
    view_offset: usize,
}

impl Screen {
    /// Écran vide.
    ///
    /// Tout est à zéro (y compris les couleurs) : le compilateur peut alors
    /// placer l'écran dans `.bss`, qui ne prend aucune place dans le binaire.
    /// Il faut appeler [`Screen::reset`] avant de l'utiliser.
    ///
    /// Attention : un écran pèse ~36 Kio, plus que la pile du kernel. Il ne
    /// doit exister que dans des variables `static`, jamais en variable locale.
    pub const fn new() -> Self {
        Self {
            cells: [Cell::new(0, ColorCode::new(Color::Black, Color::Black)); WIDTH * ROWS],
            row: 0,
            column: 0,
            color: ColorCode::new(Color::Black, Color::Black),
            history: 0,
            view_offset: 0,
        }
    }

    /// Choisit la couleur par défaut puis efface tout.
    pub fn reset(&mut self, color: ColorCode) {
        self.color = color;
        self.cells.fill(Cell::blank(color));
        self.row = 0;
        self.column = 0;
        self.history = 0;
        self.view_offset = 0;
    }

    /// Efface la zone vivante et replace le curseur en haut à gauche.
    ///
    /// L'historique est conservé : l'ancien contenu reste accessible en
    /// remontant, comme dans un vrai terminal.
    pub fn clear(&mut self) {
        // Les lignes utilisées (0 à `row`) partent dans l'historique d'un coup.
        let used_rows = self.row + 1;
        self.cells.copy_within(used_rows * WIDTH.., 0);
        self.history = (self.history + used_rows).min(SCROLLBACK);
        self.cells[index(0, 0)..].fill(Cell::blank(self.color));
        self.row = 0;
        self.column = 0;
        self.view_offset = 0;
    }

    /// Couleur actuelle d'écriture.
    pub fn color(&self) -> ColorCode {
        self.color
    }

    /// Change la couleur des prochains caractères.
    pub fn set_color(&mut self, color: ColorCode) {
        self.color = color;
    }

    /// Position du curseur `(ligne, colonne)` dans la zone vivante.
    pub fn cursor(&self) -> (usize, usize) {
        (self.row, self.column)
    }

    /// Déplace le curseur (coordonnées ramenées dans l'écran).
    pub fn set_cursor(&mut self, row: usize, column: usize) {
        self.row = row.min(HEIGHT - 1);
        self.column = column.min(WIDTH);
    }

    /// Écrit une case précise, sans bouger le curseur.
    pub fn set_cell(&mut self, row: usize, column: usize, cell: Cell) {
        if row < HEIGHT && column < WIDTH {
            self.cells[index(row, column)] = cell;
        }
    }

    /// Lit une case de la zone vivante.
    pub fn cell(&self, row: usize, column: usize) -> Cell {
        self.cells[index(row, column)]
    }

    /// Écrit un texte (UTF-8, converti en CP437).
    pub fn write_str(&mut self, text: &str) {
        text.chars().for_each(|c| self.write_char(c));
    }

    /// Écrit un caractère, en interprétant `\n`, `\r`, `\t` et `\x08`.
    pub fn write_char(&mut self, c: char) {
        match c {
            '\n' => self.new_line(),
            '\r' => self.column = 0,
            '\t' => {
                let next_stop = (self.column / TAB_WIDTH + 1) * TAB_WIDTH;
                while self.column < next_stop.min(WIDTH) {
                    self.put_glyph(b' ');
                }
            }
            '\x08' => self.backspace(),
            c if c.is_control() => {}
            c => self.put_glyph(cp437::encode(c)),
        }
    }

    /// Écrit un caractère CP437 au curseur, puis avance.
    ///
    /// Le retour à la ligne est *différé* : après avoir écrit la dernière
    /// colonne, le curseur reste en `column == WIDTH` et la ligne ne change
    /// qu'au caractère suivant. Ainsi, une ligne de 80 caractères suivie de
    /// `\n` ne produit pas de ligne vide parasite.
    pub fn put_glyph(&mut self, glyph: u8) {
        if self.column >= WIDTH {
            self.new_line();
        }
        self.cells[index(self.row, self.column)] = Cell::new(glyph, self.color);
        self.column += 1;
    }

    /// Recule d'une case et l'efface (sans remonter à la ligne précédente).
    pub fn backspace(&mut self) {
        if self.column > 0 {
            self.column -= 1;
            self.cells[index(self.row, self.column)] = Cell::blank(self.color);
        }
    }

    /// Passe à la ligne suivante, en faisant défiler si on est en bas.
    pub fn new_line(&mut self) {
        self.column = 0;
        if self.row + 1 < HEIGHT {
            self.row += 1;
        } else {
            self.scroll();
        }
    }

    /// Fait monter tout le contenu d'une ligne ; la ligne du haut part dans
    /// l'historique, une ligne vide apparaît en bas.
    fn scroll(&mut self) {
        self.cells.copy_within(WIDTH.., 0);
        self.cells[index(HEIGHT - 1, 0)..].fill(Cell::blank(self.color));
        self.history = (self.history + 1).min(SCROLLBACK);
        // Si l'utilisateur lit l'historique, sa vue ne doit pas bouger.
        if self.view_offset > 0 {
            self.view_offset = (self.view_offset + 1).min(self.history);
        }
    }

    /// Remonte la vue de `lines` lignes dans l'historique.
    pub fn scroll_view_up(&mut self, lines: usize) {
        self.view_offset = (self.view_offset + lines).min(self.history);
    }

    /// Redescend la vue de `lines` lignes.
    pub fn scroll_view_down(&mut self, lines: usize) {
        self.view_offset = self.view_offset.saturating_sub(lines);
    }

    /// Revient à la vue normale (bas de l'écran).
    pub fn reset_view(&mut self) {
        self.view_offset = 0;
    }

    /// De combien de lignes la vue est remontée.
    pub fn view_offset(&self) -> usize {
        self.view_offset
    }

    /// Ligne `row` (0 = haut de l'écran) telle qu'elle doit être affichée.
    pub fn visible_row(&self, row: usize) -> &[Cell] {
        let start = index(row, 0) - self.view_offset * WIDTH;
        &self.cells[start..start + WIDTH]
    }
}

impl fmt::Write for Screen {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        Screen::write_str(self, text);
        Ok(())
    }
}

/// Indice dans `cells` de la case `(row, column)` de la zone vivante.
const fn index(row: usize, column: usize) -> usize {
    (SCROLLBACK + row) * WIDTH + column
}

#[cfg(kernel_test)]
pub(crate) mod tests {
    use super::*;
    use crate::klib::{Mutex, MutexGuard};

    pub const TESTS: &[crate::testing::Test] = crate::test_list![
        write_and_wrap,
        control_chars,
        scrolling_keeps_history,
        view_is_stable,
        clear_keeps_history,
    ];

    const COLOR: ColorCode = ColorCode::new(Color::White, Color::Black);

    /// Un écran fait ~36 Kio : trop pour la pile (32 Kio). Les tests
    /// utilisent donc un écran global, remis à zéro à chaque fois.
    fn screen() -> MutexGuard<'static, Screen> {
        static TEST_SCREEN: Mutex<Screen> = Mutex::new(Screen::new());
        let mut screen = TEST_SCREEN.lock();
        screen.reset(COLOR);
        screen
    }

    fn glyph(screen: &Screen, row: usize, column: usize) -> u8 {
        screen.visible_row(row)[column].glyph
    }

    fn write_and_wrap() {
        let mut screen = screen();
        screen.write_str("42");
        assert_eq!((glyph(&screen, 0, 0), glyph(&screen, 0, 1)), (b'4', b'2'));
        assert_eq!(screen.cursor(), (0, 2));
        // Une ligne pleine + '\n' ne doit pas créer de ligne vide.
        screen.reset(COLOR);
        (0..WIDTH).for_each(|_| screen.put_glyph(b'x'));
        assert_eq!(screen.cursor(), (0, WIDTH));
        screen.write_char('\n');
        assert_eq!(screen.cursor(), (1, 0));
        // Le 81e caractère passe à la ligne.
        (0..WIDTH + 1).for_each(|_| screen.put_glyph(b'y'));
        assert_eq!(screen.cursor(), (2, 1));
    }

    fn control_chars() {
        let mut screen = screen();
        screen.write_str("ab\x08c\td\re");
        assert_eq!(glyph(&screen, 0, 0), b'e');
        assert_eq!(glyph(&screen, 0, 1), b'c');
        assert_eq!(glyph(&screen, 0, TAB_WIDTH), b'd');
        screen.write_char('é');
        assert_eq!(glyph(&screen, 0, 1), 0x82);
    }

    fn scrolling_keeps_history() {
        let mut screen = screen();
        for line in 0..HEIGHT + 3 {
            screen.put_glyph(b'A' + line as u8);
            screen.new_line();
        }
        // 4 lignes sont sorties par le haut (la dernière ligne vide compte).
        assert_eq!(glyph(&screen, 0, 0), b'A' + 4);
        screen.scroll_view_up(100);
        assert_eq!(screen.view_offset(), 4);
        assert_eq!(glyph(&screen, 0, 0), b'A');
        screen.scroll_view_down(1);
        assert_eq!(glyph(&screen, 0, 0), b'B');
        screen.reset_view();
        assert_eq!(screen.view_offset(), 0);
    }

    fn view_is_stable() {
        let mut screen = screen();
        for _ in 0..HEIGHT {
            screen.new_line();
        }
        screen.put_glyph(b'Z');
        screen.new_line();
        screen.scroll_view_up(1);
        assert_eq!(glyph(&screen, HEIGHT - 1, 0), b'Z');
        screen.new_line(); // nouveau défilement pendant la lecture
        assert_eq!(glyph(&screen, HEIGHT - 1, 0), b'Z');
    }

    fn clear_keeps_history() {
        let mut screen = screen();
        screen.write_str("old\nlines\n");
        screen.clear();
        assert_eq!(screen.cursor(), (0, 0));
        assert_eq!(glyph(&screen, 0, 0), b' ');
        screen.scroll_view_up(3);
        assert_eq!(glyph(&screen, 0, 0), b'o');
    }
}
