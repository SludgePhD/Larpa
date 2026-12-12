//! Command-level argument parser.
//!
//! The [`parser`][crate::parser] module turns raw command-line chunks into a stream of
//! [`RawArg`]s. This module is the next layer: it consumes that stream and stores the parsed
//! values into the slots that the `#[derive(Command)]` macro generated for a command.
//!
//! The derive macro generates, for every command (or enum variant):
//!
//! - one typed slot per argument (an `Option<T>`/`Vec<T>`, or a bare flag value),
//! - a *setter* closure that knows how to parse and store the value for each argument index,
//! - an optional [`SubcommandSlot`] that knows how to dispatch a nested subcommand.
//!
//! [`parse_command_args`] then drives the whole parse using only the [`CommandDesc`] that the macro
//! already generates. Argument names and argument kind metadata are therefore not duplicated into
//! the generated parsing code, and the parser itself is only compiled once.
//!
//! [`CommandDesc`]: crate::desc::CommandDesc

use std::ffi::OsStr;

use crate::{
    Context, Error,
    desc::{ArgumentDesc, CommandDesc},
    error::ErrorKind,
    private::{ArgSource, ContextExt, Result},
    raw_parser::{ParseState, RawArg},
};

/// A generated callback that stores one occurrence of an argument.
///
/// The arguments are the parsing context, the raw value (or an empty string for flags), and the
/// argument's index in [`CommandDesc::args`][crate::desc::CommandDesc::args].
///
/// Implementations are generated as closures capturing the typed slot locals;
/// they are passed as a trait object so that [`parse_command_args`] stays non-generic.
pub type SetArg<'a> = dyn FnMut(&mut Context, &OsStr, usize) -> Result<(), Error> + 'a;

/// A callback that parses a nested subcommand and stores the result in the generated slot.
pub type ParseSubcommand<'a> = dyn FnMut(&OsStr, &mut Context, &mut ParseState) -> Result<()> + 'a;

#[inline(never)]
pub fn parse_command_args(
    cx: &mut Context,
    p: &mut ParseState,
    set: &mut SetArg<'_>,
    parse_subcommand: Option<&mut ParseSubcommand<'_>>,
) -> Result<()> {
    let desc = cx.command_desc().clone();
    let args = desc.args();
    // Clone the `Arc` so that we can borrow from the raw arguments.
    let chunks = cx.chunks().clone();

    let mut next_positional = 0;
    loop {
        let arg = match p.peek_next(&chunks) {
            Ok((arg, state)) => {
                *p = state;
                arg
            }
            Err(e) => return Err(cx.err(e)),
        };

        match arg {
            RawArg::Short(_) | RawArg::Long(_) => {
                let Some(idx) = find_arg(args, &arg) else {
                    return Err(cx.err_unexpected(arg));
                };
                let raw = if args[idx].takes_value() {
                    match p.peek_value(&chunks) {
                        Some((val, state)) => {
                            *p = state;
                            Some(val)
                        }
                        None => return Err(cx.err(ErrorKind::MissingArgValue(idx))),
                    }
                } else {
                    cx.no_value(p, idx)?;
                    None
                };
                handle_arg(cx, set, &args[idx], idx, raw)?;
            }
            RawArg::Value(value) => {
                // Either a positional argument or a subcommand.
                while next_positional < args.len() && !args[next_positional].is_positional() {
                    next_positional += 1;
                }

                if next_positional < args.len() {
                    let idx = next_positional;
                    handle_arg(cx, set, &args[idx], idx, Some(value))?;

                    if !args[idx].is_repeating() {
                        next_positional += 1;
                    }
                } else if let Some(parse_subcommand) = parse_subcommand {
                    parse_subcommand(value, cx, p)?;
                    break;
                } else {
                    return Err(cx.err_unexpected(RawArg::Value(value)));
                }
            }
            RawArg::Eof => break,
        }
    }

    cx.version_or_help_request()?;
    Ok(())
}

/// Handles the auto-generated `help` subcommand.
///
/// Consumes the remaining subcommand names, descends into the corresponding [`CommandDesc`]s, and
/// returns a [`HelpRequested`][ErrorKind::HelpRequested] error for the deepest command reached.
/// This makes `cmd help` behave like `cmd --help`, and `cmd help subcmd` behave like
/// `cmd --help subcmd` or `cmd subcmd --help`.
#[inline(never)]
pub fn help_subcommand(cx: &mut Context, p: &mut ParseState) -> Error {
    let chunks = cx.chunks().clone();

    loop {
        let (arg, state) = match p.peek_next(&chunks) {
            Ok(v) => v,
            Err(e) => return cx.err(e),
        };

        match arg {
            RawArg::Eof => break,
            RawArg::Value(value) => {
                *p = state;

                let Some(desc) = find_subcommand_desc(cx.command_desc(), value) else {
                    return cx.err(ErrorKind::UnknownSubcommand(value.to_os_string()));
                };

                *cx = cx.for_subcommand(value, desc);
            }
            _ => return cx.err_unexpected(arg),
        }
    }

    cx.err(ErrorKind::HelpRequested)
}

/// Looks up a subcommand by name in the command's description.
#[inline(never)]
fn find_subcommand_desc(desc: &CommandDesc, cmd: &OsStr) -> Option<CommandDesc> {
    desc.subcommands()
        .iter()
        .find(|sub| sub.canonical_name().as_bytes() == cmd.as_encoded_bytes())
        .map(|sub| sub.0.clone())
}

/// Looks up the argument with the given short or long name.
#[inline(never)]
fn find_arg(args: &[ArgumentDesc], arg: &RawArg<'_>) -> Option<usize> {
    match arg {
        RawArg::Short(short) => args.iter().position(|arg| arg.short() == Some(*short)),
        RawArg::Long(long) => args.iter().position(|arg| arg.long() == Some(*long)),
        RawArg::Value(_) | RawArg::Eof => None,
    }
}

/// Handles one occurrence of the argument at `idx`.
#[inline(never)]
fn handle_arg(
    cx: &mut Context,
    set: &mut SetArg<'_>,
    desc: &ArgumentDesc,
    idx: usize,
    raw: Option<&OsStr>,
) -> Result<()> {
    // We handle the auto-generated `--help` flag here to reduce code size.
    match desc.0.source {
        ArgSource::AutoHelp => {
            cx.help_requested = true;
            return Ok(());
        }
        ArgSource::User => {}
    }

    if let Some(raw) = raw
        && let Some(choices) = desc.choices()
        && !choices
            .iter()
            .any(|choice| choice.as_bytes() == raw.as_encoded_bytes())
    {
        let value: Box<OsStr> = raw.into();
        return Err(cx.err(ErrorKind::ValueParseError {
            arg: idx,
            value,
            error: None,
        }));
    }

    set(cx, raw.unwrap_or_default(), idx)
}
