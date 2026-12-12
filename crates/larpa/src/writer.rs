//! Terminal writer with minimal styling support.

use std::{fmt, ops};

use crate::text::Wrapper;

pub(crate) const DEFAULT_LINE_WIDTH: usize = 100;

pub(crate) struct Writer {
    enable_color: bool,
    max_line_width: usize,
    /// Rendered output.
    buf: Vec<u8>,
    /// Paragraph buffer.
    paragraph: Vec<u8>,
    /// Indentation to put at the beginning of each auto-wrapped line.
    ///
    /// This contains `\n`, followed by a number of space characters that make up the indentation.
    indentation: Vec<u8>,
}

impl Writer {
    /// Creates a new [`Writer`].
    ///
    /// If `enable_color` is set, ANSI escape sequences are kept in the output; otherwise they are
    /// stripped.
    pub(crate) fn new(enable_color: bool) -> Self {
        Self {
            enable_color,
            max_line_width: DEFAULT_LINE_WIDTH,
            buf: Vec::new(),
            paragraph: Vec::new(),
            indentation: vec![b'\n'],
        }
    }

    /// Finishes the output and returns the rendered bytes.
    ///
    /// The caller is responsible for writing these bytes to their destination.
    pub(crate) fn finish(mut self) -> Vec<u8> {
        self.finish_paragraph();
        self.buf
    }

    pub(crate) fn finish_string(self) -> String {
        String::from_utf8_lossy_owned(self.finish())
    }

    pub fn max_line_width(&self) -> usize {
        self.max_line_width
    }

    pub fn set_max_line_width(&mut self, width: usize) {
        self.max_line_width = width;
    }

    pub fn indentation(&self) -> usize {
        self.indentation.len() - 1
    }

    pub fn set_indentation(&mut self, indent: usize) {
        self.indentation.resize(indent + 1, b' ');
    }

    fn finish_paragraph(&mut self) {
        // Softwrap `self.paragraph` and apply indentation.
        let iter = Wrapper::new(&self.paragraph, self.max_line_width)
            .with_newline(&self.indentation, self.indentation.len() - 1)
            .wrap();

        for frag in iter {
            translate(frag, &mut self.buf);
        }

        self.paragraph.clear();
    }

    /// Appends a string to the buffer.
    pub(crate) fn write_str(&mut self, s: &str) {
        self.write_bytes(s.as_bytes());
    }

    /// Appends a single character to the buffer.
    pub(crate) fn write_char(&mut self, c: char) {
        let mut buf = [0; 4];
        self.write_bytes(c.encode_utf8(&mut buf).as_bytes());
    }

    /// Appends `n` spaces to the buffer.
    pub(crate) fn write_spaces(&mut self, n: usize) {
        self.paragraph.resize(self.paragraph.len() + n, b' ');
    }

    /// Appends the ANSI escape sequence for `style` to the buffer.
    ///
    /// Does nothing for [`Style::NONE`], or when colors are disabled.
    #[inline(never)]
    pub(crate) fn write_style(&mut self, style: Style) {
        if style.0 != 0 && self.enable_color {
            style.write_to(&mut self.paragraph);
        }
    }

    /// Appends `body` wrapped in `style` and a trailing [`RESET`].
    ///
    /// The reset is written even when `style` is [`Style::NONE`], matching the historical output.
    pub(crate) fn write_styled(&mut self, style: Style, body: impl FnOnce(&mut Self)) {
        self.write_style(style);
        body(self);
        self.write_style(RESET);
    }

    pub(crate) fn bold_str(&mut self, s: &str) {
        self.write_style(BOLD);
        self.write_str(s);
        self.write_style(RESET);
    }

    /// Appends raw bytes to the buffer.
    ///
    /// Used for output that is not necessarily valid UTF-8, such as `OsStr::as_encoded_bytes`.
    pub(crate) fn write_bytes(&mut self, buf: &[u8]) {
        // Assumption: ANSI escapes are not torn apart when being written to the `Writer`.
        // This simplifies stripping the escapes when colors are disabled.
        // `Style` makes sure that the whole escape sequence is written in one go.

        for chunk in buf.utf8_chunks() {
            for line in chunk.valid().split_inclusive('\n') {
                if self.enable_color {
                    self.paragraph.extend_from_slice(line.as_bytes());
                } else {
                    strip_escapes(line.as_bytes(), &mut self.paragraph);
                }
                if line.ends_with('\n') {
                    self.finish_paragraph();
                }
            }

            // Replace invalid UTF-8 with a replacement char.
            if !chunk.invalid().is_empty() {
                self.paragraph.extend_from_slice("\u{fffe}".as_bytes());
            }
        }
    }

    pub(crate) fn write_choices<'a>(&mut self, choices: impl Iterator<Item = &'a str>) {
        self.write_styled(FAINT, |w| {
            w.write_str("[choices: ");
            for (i, choice) in choices.enumerate() {
                if i > 0 {
                    w.write_str(", ");
                }
                w.write_str(choice);
            }
            w.write_str("]");
        });
    }
}

/// Copies `frag` to `out`, replacing [`NBSP`] with a regular space and removing [`ZWSP`].
fn translate(frag: &[u8], out: &mut Vec<u8>) {
    const NBSP_BYTES: &[u8] = b"\xC2\xA0";
    const ZWSP_BYTES: &[u8] = b"\xE2\x80\x8B";

    let mut rest = frag;
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == NBSP_BYTES[0] && tail.starts_with(&NBSP_BYTES[1..]) {
            out.push(b' ');
            rest = &tail[1..];
        } else if byte == ZWSP_BYTES[0] && tail.starts_with(&ZWSP_BYTES[1..]) {
            rest = &tail[2..];
        } else {
            out.push(byte);
            rest = tail;
        }
    }
}

fn strip_escapes(input: &[u8], output: &mut Vec<u8>) {
    let mut in_escape = false;
    for &byte in input {
        match byte {
            b'\x1b' => in_escape = true,
            b'm' if in_escape => in_escape = false,
            _ if !in_escape => output.push(byte),
            _ => {}
        }
    }
}

/// A non-breaking space character.
///
/// This can be used to prevent automatic line wrapping from happening at this position.
pub const NBSP: char = '\u{00A0}';

/// An invisible, zero-width space that allows line breaking.
///
/// This can be used to mark a place where a line break may be inserted, without taking up any
/// space.
pub const ZWSP: char = '\u{200B}';

const fn style(bit: u64) -> Style {
    Style(1 << bit)
}
pub const RESET: Style = style(0);
pub const BOLD: Style = style(1);
pub const FAINT: Style = style(2);
pub const ITALIC: Style = style(3);
pub const UNDERLINE: Style = style(4);
pub const RED: Style = style(31);
pub const YELLOW: Style = style(33);

/// A set of ANSI escape codes that modify the text style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style(pub u64);

impl Style {
    /// No change to style.
    pub const NONE: Style = Style(0);

    /// Appends the ANSI escape sequence for this style to `out`.
    ///
    /// The bit index of every set bit is the ANSI code that is emitted for it.
    fn write_to(&self, out: &mut Vec<u8>) {
        if self.0 == 0 {
            return;
        }

        out.extend_from_slice(b"\x1b[");
        let mut first = true;
        let mut bits = self.0;
        let mut code = 0u8;
        while bits != 0 {
            if bits & 1 != 0 {
                if !first {
                    out.push(b';');
                }
                first = false;

                if code < 10 {
                    out.push(b'0' + code);
                } else {
                    out.push(b'0' + code / 10);
                    out.push(b'0' + code % 10);
                }
            }
            bits >>= 1;
            code += 1;
        }
        out.push(b'm');
    }
}

impl ops::BitOr for Style {
    type Output = Style;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}
impl ops::BitOrAssign for Style {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl fmt::Display for Style {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut buf = Vec::new();
        self.write_to(&mut buf);
        f.write_str(str::from_utf8(&buf).unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn col_check(color: bool, f: impl FnOnce(&mut Writer), raw: &[u8]) {
        let mut w = Writer::new(color);
        f(&mut w);
        let out = w.finish();

        assert_eq!(
            raw,
            out.as_slice(),
            r#"expected "{}", got "{}""#,
            raw.escape_ascii(),
            out.escape_ascii()
        );
    }

    #[track_caller]
    fn wrapcheck(f: impl FnOnce(&mut Writer), raw: &[u8]) {
        col_check(
            true,
            |w| {
                w.max_line_width = 5;
                f(w)
            },
            raw,
        );
    }

    #[test]
    fn colors() {
        col_check(false, |w| w.write_str("abcde"), b"abcde");
        col_check(true, |w| w.write_str("abcde"), b"abcde");

        col_check(
            false,
            |w| {
                w.write_str("A");
                w.bold_str("B");
            },
            b"AB",
        );
        col_check(
            true,
            |w| {
                w.write_str("A");
                w.bold_str("B");
            },
            b"A\x1B[1mB\x1B[0m",
        );
    }

    #[test]
    fn test_wrapping() {
        wrapcheck(
            |w| w.write_str("abc def 1 2 34 56"),
            b"abc\ndef 1\n2 34\n56",
        );
    }

    #[test]
    fn test_indentation() {
        wrapcheck(
            |w| {
                w.max_line_width = 10;
                w.set_indentation(5);
                w.write_str("123 456 789 abc");
            },
            b"123 456\n     789\n     abc",
        );
    }

    #[test]
    fn test_style() {
        assert_eq!(Style::NONE.to_string(), "");
        assert_eq!((RED | UNDERLINE).to_string(), "\x1B[4;31m");
        assert_eq!(RED.to_string(), "\x1B[31m");
    }
}
