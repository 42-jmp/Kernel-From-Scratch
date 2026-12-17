//! Interface entre le kernel et l'écran (mode texte VGA 80×25).

use core::fmt;
use core::ptr;

use crate::io::outb;
use crate::sync::Mutex;

const WIDTH: usize = 80;
const HEIGHT: usize = 25;
const BUFFER_ADDRESS: usize = 0xb8000;
const TAB_WIDTH: usize = 4;
const UNPRINTABLE: u8 = 0xfe;

const CRTC_INDEX: u16 = 0x3d4;
const CRTC_DATA: u16 = 0x3d5;

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    Black = 0,
    Blue = 1,
    Green = 2,
    Cyan = 3,
    Red = 4,
    Magenta = 5,
    Brown = 6,
    LightGray = 7,
    DarkGray = 8,
    LightBlue = 9,
    LightGreen = 10,
    LightCyan = 11,
    LightRed = 12,
    Pink = 13,
    Yellow = 14,
    White = 15,
}

#[derive(Clone, Copy)]
#[repr(transparent)]
struct ColorCode(u8);

impl ColorCode {
    const fn new(foreground: Color, background: Color) -> Self {
        Self((background as u8) << 4 | foreground as u8)
    }
}

#[derive(Clone, Copy)]
#[repr(C)]
struct ScreenChar {
    ascii: u8,
    color: ColorCode,
}

pub struct Writer {
    row: usize,
    column: usize,
    color: ColorCode,
    buffer: *mut ScreenChar,
}

// Le tampon VGA est une zone mémoire fixe, accessible depuis n'importe où.
unsafe impl Send for Writer {}

impl Writer {
    const fn new() -> Self {
        Self {
            row: 0,
            column: 0,
            color: ColorCode::new(Color::White, Color::Black),
            buffer: BUFFER_ADDRESS as *mut ScreenChar,
        }
    }

    pub fn set_color(&mut self, foreground: Color, background: Color) {
        self.color = ColorCode::new(foreground, background);
    }

    pub fn clear(&mut self) {
        for row in 0..HEIGHT {
            self.clear_row(row);
        }
        self.row = 0;
        self.column = 0;
        self.update_cursor();
    }

    pub fn write_string(&mut self, s: &str) {
        for byte in s.bytes() {
            self.put_byte(byte);
        }
        self.update_cursor();
    }

    fn put_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.new_line(),
            b'\r' => self.column = 0,
            b'\t' => {
                let next = (self.column / TAB_WIDTH + 1) * TAB_WIDTH;
                while self.column < next.min(WIDTH) {
                    self.put_byte(b' ');
                }
            }
            0x08 => self.backspace(),
            0x20..=0x7e => {
                if self.column >= WIDTH {
                    self.new_line();
                }
                self.write_cell(self.row, self.column, byte);
                self.column += 1;
            }
            _ => self.put_byte(UNPRINTABLE),
        }
    }

    fn backspace(&mut self) {
        if self.column == 0 {
            return;
        }
        self.column -= 1;
        self.write_cell(self.row, self.column, b' ');
    }

    fn new_line(&mut self) {
        self.column = 0;
        if self.row + 1 < HEIGHT {
            self.row += 1;
        } else {
            self.scroll();
        }
    }

    fn scroll(&mut self) {
        for row in 1..HEIGHT {
            for column in 0..WIDTH {
                let cell = self.read_cell(row, column);
                self.write_screen_char(row - 1, column, cell);
            }
        }
        self.clear_row(HEIGHT - 1);
    }

    fn clear_row(&mut self, row: usize) {
        for column in 0..WIDTH {
            self.write_cell(row, column, b' ');
        }
    }

    fn write_cell(&mut self, row: usize, column: usize, ascii: u8) {
        let cell = ScreenChar {
            ascii,
            color: self.color,
        };
        self.write_screen_char(row, column, cell);
    }

    fn write_screen_char(&mut self, row: usize, column: usize, cell: ScreenChar) {
        unsafe { ptr::write_volatile(self.buffer.add(row * WIDTH + column), cell) }
    }

    fn read_cell(&self, row: usize, column: usize) -> ScreenChar {
        unsafe { ptr::read_volatile(self.buffer.add(row * WIDTH + column)) }
    }

    /// Affiche le curseur matériel à la position courante.
    fn update_cursor(&self) {
        let position = (self.row * WIDTH + self.column.min(WIDTH - 1)) as u16;
        unsafe {
            outb(CRTC_INDEX, 0x0f);
            outb(CRTC_DATA, position as u8);
            outb(CRTC_INDEX, 0x0e);
            outb(CRTC_DATA, (position >> 8) as u8);
        }
    }

    fn enable_cursor(&self) {
        unsafe {
            outb(CRTC_INDEX, 0x0a);
            outb(CRTC_DATA, 0x0e);
            outb(CRTC_INDEX, 0x0b);
            outb(CRTC_DATA, 0x0f);
        }
    }
}

impl fmt::Write for Writer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_string(s);
        Ok(())
    }
}

pub static WRITER: Mutex<Writer> = Mutex::new(Writer::new());

/// Efface l'écran et active le curseur matériel.
pub fn init() {
    let mut writer = WRITER.lock();
    writer.enable_cursor();
    writer.clear();
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    let _ = WRITER.lock().write_fmt(args);
}

#[macro_export]
macro_rules! kprint {
    ($($arg:tt)*) => { $crate::vga::_print(format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! kprintln {
    () => { $crate::kprint!("\n") };
    ($($arg:tt)*) => { $crate::kprint!("{}\n", format_args!($($arg)*)) };
}
