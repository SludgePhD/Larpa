use std::{
    env,
    io::{self, IsTerminal},
};

use crate::{
    types::Color,
    writer::{DEFAULT_LINE_WIDTH, Writer},
};

/// Returns whether ANSI colors should be enabled for output to `fd`.
pub(crate) fn colors_supported<T: IsTerminal>(fd: &T) -> bool {
    if env::var_os("NO_COLOR").is_some() {
        return false;
    }

    if env::var_os("CLICOLOR_FORCE").is_some() {
        return true;
    }

    if let Some(term) = env::var_os("TERM")
        && term == "dumb"
    {
        return false;
    }

    // TODO: check $COLORTERM

    fd.is_terminal()
}

/// A type-erased output destination.
///
/// This is used instead of a `Box<dyn io::Write>` to minimize vtable size.
pub(crate) trait Destination {
    /// Writes `buf` to the destination and flushes it.
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()>;
}

impl<W: io::Write> Destination for W {
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        io::Write::write_all(self, buf)?;
        io::Write::flush(self)
    }
}

pub(crate) trait Printee {
    fn write_to(&self, w: &mut Writer);
}

/// An ANSI-aware text printer.
///
/// This is returned by methods like [`Usage::printer`] and [`Help::printer`] to help with
/// formatting.
///
/// [`Usage::printer`]: crate::Usage::printer
/// [`Help::printer`]: crate::Help::printer
pub struct Printer<'a> {
    printee: &'a dyn Printee,
    color: Color,
    wrap_width: usize,
}

impl<'a> Printer<'a> {
    pub(crate) fn new(printee: &'a dyn Printee) -> Self {
        Self {
            printee,
            color: Color::Auto,
            wrap_width: DEFAULT_LINE_WIDTH,
        }
    }

    /// Configures whether to use ANSI colors.
    ///
    /// By default (if this function isn't called), [`Printer`] will respect any
    /// a `--color=<always|auto|never>` argument that was encountered on the command line
    /// (this mechanism requires the [`Command`][crate::Command] implementor to have an argument
    /// of type [`Color`]).
    ///
    /// If no `--color` argument was passed, and this method *isn't* called, the default is
    /// [`Color::Auto`].
    pub fn color(self, color: Color) -> Self {
        Self { color, ..self }
    }

    /// Sets the maximum line width.
    ///
    /// Lines will be soft-wrapped if they exceed this width.
    ///
    /// By default, lines will get wrapped after an unspecified, but typically reasonable width.
    pub fn wrap_width(self, width: usize) -> Self {
        Self {
            wrap_width: width,
            ..self
        }
    }

    /// Writes output to the given destination.
    ///
    /// The provided type has to implement [`IsTerminal`] for automatic colorization to work.
    /// To output to something that does not implement [`IsTerminal`], use [`Printer::write_raw`].
    pub fn write<W: io::Write + IsTerminal + 'a>(&self, mut w: W) -> io::Result<()> {
        let colors = colors_supported(&w);
        self.write_impl(&mut w, colors)
    }

    /// Writes the error to an [`io::Write`] implementor.
    ///
    /// This will not use ANSI colors unless colors are forcibly enabled by passing `--color=always`
    /// or calling [`Printer::color`] with [`Color::Always`].
    pub fn write_raw<W: io::Write + 'a>(&self, mut w: W) -> io::Result<()> {
        self.write_impl(&mut w, false)
    }

    pub(crate) fn write_impl(
        &self,
        dest: &mut dyn Destination,
        colors_supported: bool,
    ) -> io::Result<()> {
        let enable_color = match self.color {
            Color::Never => false,
            Color::Always => true,
            Color::Auto => colors_supported,
        };

        let mut w = Writer::new(enable_color);
        w.set_max_line_width(self.wrap_width);
        self.printee.write_to(&mut w);

        let out = w.finish();
        dest.write_all(&out)
    }
}
