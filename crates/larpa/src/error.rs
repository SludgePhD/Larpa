use std::{
    env,
    ffi::OsString,
    fmt,
    io::{self, IsTerminal},
    process,
    str::Utf8Error,
};

use crate::{
    Context,
    desc::ArgumentDesc,
    types::Color,
    writer::{DEFAULT_LINE_WIDTH, ITALIC, RED, RESET, Writer, YELLOW},
};

/// Indicates that a [`Command`] could not be parsed.
///
/// This error is returned from the methods in [`Command`] when the implementing type could not be
/// parsed from the command-line arguments.
/// This can happen when the user passes `--help` or `--version` (requesting a help or version
/// output instead of normal program operation), or when the provided arguments are invalid.
///
/// [`Command`]: crate::Command
#[derive(Debug)]
pub struct Error {
    pub(crate) kind: ErrorKind,
    pub(crate) context: Context,
}

impl Error {
    /// Reports the error to stdout or stderr, and exits the process with an appropriate status.
    pub fn report_and_exit(&self) -> ! {
        self.reporter().report_and_exit()
    }

    /// Returns a [`Reporter`] that can write this error to a terminal and allows customization.
    ///
    /// By default, output will be written to `stderr` (for fatal errors) or `stdout` (for
    /// non-fatal errors, such as when `--help` is requested).
    /// [`Reporter::output`] can be used to change the destination.
    pub fn reporter(&self) -> Reporter<'_> {
        let reporter = Reporter {
            error: self,
            color: self.context.color(),
            wrap_width: DEFAULT_LINE_WIDTH,
            out: Box::new(io::sink()),
            colors_supported: false,
        };
        if self.is_fatal() {
            reporter.output(io::stderr())
        } else {
            reporter.output(io::stdout())
        }
    }

    fn report_impl(&self, w: &mut Writer) {
        match &self.kind {
            ErrorKind::VersionRequested => {
                let fmt = self.context.root_desc.0.0.version_formatter;
                let version = fmt(&self.context);
                w.write_str(&version);
                if !version.ends_with('\n') {
                    w.write_str("\n");
                }
            }
            ErrorKind::HelpRequested => {
                self.context
                    .desc
                    .help()
                    .with_invocation(&self.context.command_chain)
                    .write_to(w);
            }
            _ => {
                w.write_styled(RED, |w| w.write_str("error"));
                w.write_str(": ");
                w.set_indentation("error: ".len());
                self.write_error(w);
                w.write_str("\n\n");
                let mut usage = self
                    .context
                    .desc
                    .usage()
                    .with_invocation(&self.context.command_chain)
                    .with_prefix();
                if let Some(arg) = self.kind.arg_index() {
                    usage = usage.highlight_arg(arg);
                }
                if self.kind.related_to_subcommand() {
                    usage = usage.highlight_subcommand();
                }
                usage.write_to(w);
                w.write_str("\n");
            }
        }
    }

    fn arg(&self, index: usize) -> &ArgumentDesc {
        &self.context.desc.args()[index]
    }

    fn argname(&self, index: usize, w: &mut Writer) {
        w.write_str("`");
        w.write_style(YELLOW | ITALIC);
        w.write_str(&self.arg(index).name().to_string());
        w.write_style(RESET);
        w.write_str("`");
    }

    fn write_error(&self, w: &mut Writer) {
        match &self.kind {
            ErrorKind::HelpRequested => w.write_str("help requested"),
            ErrorKind::VersionRequested => w.write_str("version requested"),

            ErrorKind::Utf8Error(_) => {
                w.write_str("arguments contain invalid UTF-8");
            }
            ErrorKind::ValueParseError { error, arg } => {
                w.write_str("invalid value for argument ");
                self.argname(*arg, w);
                w.write_str(": ");
                w.write_str(error);
            }
            ErrorKind::UnexpectedArgValue(arg) => {
                w.write_str("flag ");
                self.argname(*arg, w);
                w.write_str(" does not take a value");
            }
            ErrorKind::UnexpectedArg { arg } => {
                w.write_str("unexpected ");
                w.write_str(arg);
            }
            ErrorKind::DuplicateArg(arg) => {
                w.write_str("duplicate argument ");
                self.argname(*arg, w);
            }
            ErrorKind::MissingArg(arg) => {
                w.write_str("missing argument ");
                self.argname(*arg, w);
            }
            ErrorKind::MissingArgValue(arg) => {
                w.write_str("argument ");
                self.argname(*arg, w);
                w.write_str(" requires a value");
            }
            ErrorKind::MissingSubcommand => w.write_str("a subcommand is required"),
            ErrorKind::UnknownSubcommand(cmd) => {
                w.write_str("unknown subcommand `");
                w.write_bytes(cmd.as_encoded_bytes());
                w.write_str("`");
            }
        }
    }

    fn is_fatal(&self) -> bool {
        !matches!(
            &self.kind,
            ErrorKind::HelpRequested | ErrorKind::VersionRequested
        )
    }
}

/// This is the internal error type used throughout this library and by the macro-generated code.
///
/// It is only converted to a user-facing [`Error`] at the boundary, where [`Error`] can be enhanced
/// with command-specific context.
#[derive(Debug)]
pub enum ErrorKind {
    HelpRequested,
    VersionRequested,

    Utf8Error(Utf8Error),
    /// Failed to parse an argument value.
    ///
    /// The boxed error can be [`Utf8Error`], when the type expects a valid UTF-8 input, or any
    /// type-specific parsing error, such as [`ParseIntError`][std::num::ParseIntError].
    ///
    /// The [`ErrorKind::Utf8Error`] variant indicates that invalid UTF-8 was provided as part of
    /// the *name* of an argument instead its value.
    ValueParseError {
        arg: usize,
        error: String,
    },
    /// Argument doesn't take a value, but `--arg=...` was passed.
    UnexpectedArgValue(usize),
    UnexpectedArg {
        arg: String,
    },
    /// A non-repeating argument was provided multiple times. The [`usize`] is the argument index in
    /// the `CommandDesc`.
    DuplicateArg(usize),
    /// A required argument was not provided. The [`usize`] is the argument index in the
    /// `CommandDesc`.
    MissingArg(usize),
    MissingArgValue(usize),
    /// A subcommand is required, but none was provided.
    MissingSubcommand,
    /// A subcommand was provided, and a subcommand is accepted by this command, but the name
    /// doesn't match any of the supported subcommands.
    UnknownSubcommand(OsString),
}

impl ErrorKind {
    fn arg_index(&self) -> Option<usize> {
        match self {
            ErrorKind::MissingArg(arg)
            | ErrorKind::MissingArgValue(arg)
            | ErrorKind::DuplicateArg(arg)
            | ErrorKind::UnexpectedArgValue(arg)
            | ErrorKind::ValueParseError { arg, .. } => Some(*arg),

            ErrorKind::HelpRequested
            | ErrorKind::VersionRequested
            | ErrorKind::Utf8Error(..)
            | ErrorKind::UnexpectedArg { .. }
            | ErrorKind::MissingSubcommand
            | ErrorKind::UnknownSubcommand(..) => None,
        }
    }

    fn related_to_subcommand(&self) -> bool {
        match self {
            ErrorKind::MissingSubcommand | ErrorKind::UnknownSubcommand(..) => true,

            ErrorKind::MissingArg(..)
            | ErrorKind::MissingArgValue(..)
            | ErrorKind::DuplicateArg(..)
            | ErrorKind::HelpRequested
            | ErrorKind::VersionRequested
            | ErrorKind::Utf8Error(..)
            | ErrorKind::ValueParseError { .. }
            | ErrorKind::UnexpectedArgValue { .. }
            | ErrorKind::UnexpectedArg { .. } => false,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut w = Writer::new(false);
        self.report_impl(&mut w);
        f.write_str(&w.finish_string())
    }
}
impl std::error::Error for Error {}

/// Success status code.
const EX_OK: i32 = 0;

/// This is the exit code we return with when parsing the command line fails.
///
/// It is taken from the Linux/BSD/OS X `sysexits.h` and described as
///
/// > The command was used incorrectly, e.g., with the wrong number of arguments,
/// > a bad flag, bad syntax in a parameter, or whatever.
const EX_USAGE: i32 = 64;

/// Writes an [`Error`] to a destination.
///
/// Returned by [`Error::reporter`].
pub struct Reporter<'a> {
    error: &'a Error,
    color: Color,
    wrap_width: usize,
    /// The destination the rendered output is written to.
    out: Box<dyn Destination + 'a>,
    /// Whether ANSI colors are supported by `out`.
    colors_supported: bool,
}

/// A type-erased output destination.
///
/// This is used instead of a `Box<dyn io::Write>` so that `Reporter` needs no type parameter
/// without forcing the entire `io::Write` vtable (including the vectored methods) to be
/// monomorphized for the stdio types.
trait Destination {
    /// Writes `buf` to the destination and flushes it.
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()>;
}

impl<W: io::Write> Destination for W {
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        io::Write::write_all(self, buf)?;
        io::Write::flush(self)
    }
}

impl<'a> Reporter<'a> {
    /// Configures whether to use ANSI colors.
    ///
    /// By default (if this function isn't called), [`Reporter`] will respect any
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
    /// To output to something that does not implement [`IsTerminal`], use [`Reporter::raw_output`].
    pub fn output<W: io::Write + IsTerminal + 'a>(self, w: W) -> Self {
        let colors = supports_color(&w);
        Self {
            out: Box::new(w),
            colors_supported: colors,
            ..self
        }
    }

    /// Writes the error to an [`io::Write`] implementor.
    ///
    /// This will not use ANSI colors unless colors are forcibly enabled by passing `--color=always`
    /// or calling [`Reporter::color`] with [`Color::Always`].
    pub fn raw_output<W: io::Write + 'a>(self, w: W) -> Self {
        Self {
            out: Box::new(w),
            colors_supported: false,
            ..self
        }
    }

    /// Reports the error to the configured destination.
    pub fn report(mut self) -> io::Result<()> {
        let enable_color = match self.color {
            Color::Never => false,
            Color::Always => true,
            Color::Auto => self.colors_supported,
        };
        let mut w = Writer::new(enable_color);
        w.set_max_line_width(self.wrap_width);
        self.error.report_impl(&mut w);

        let out = w.finish();
        self.out.write_all(&out)
    }

    /// Reports the error to the configured destination, and exits the process with an appropriate
    /// status.
    ///
    /// If the [`Error`] is fatal (ie. the result of an incorrect command invocation), this will
    /// exit with code `EX_USAGE` (64).
    /// Otherwise, the [`Error`] indicates that the user requested `--help` or `--version` output,
    /// and this method will exit the process with code 0.
    pub fn report_and_exit(self) -> ! {
        let code = if self.error.is_fatal() {
            EX_USAGE
        } else {
            EX_OK
        };
        self.report().ok();
        process::exit(code);
    }
}

/// Returns whether ANSI colors should be enabled for output to `fd`.
pub(crate) fn supports_color<T: IsTerminal>(fd: &T) -> bool {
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
