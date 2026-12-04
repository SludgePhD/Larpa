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
    desc::ArgumentDesc,
    error::ErrorKind,
    private::{ArgSource, Result},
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
    // Clone the `Rc` so that we can borrow from the raw arguments.
    let chunks = cx.chunks().clone();

    let mut next_positional = args
        .iter()
        .enumerate()
        .filter(|(_, arg)| arg.is_positional())
        .peekable();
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
                let idx = match arg {
                    RawArg::Short(short) => {
                        match args.iter().position(|arg| arg.short() == Some(short)) {
                            Some(idx) => idx,
                            None => return Err(cx.err_unexpected(RawArg::Short(short))),
                        }
                    }
                    RawArg::Long(long) => {
                        match args.iter().position(|arg| arg.long() == Some(long)) {
                            Some(idx) => idx,
                            None => return Err(cx.err_unexpected(RawArg::Long(long))),
                        }
                    }
                    _ => unreachable!(),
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
                if let Some((idx, arg)) = next_positional.peek() {
                    handle_arg(cx, set, &args[*idx], *idx, Some(value))?;

                    if !arg.is_repeating() {
                        next_positional.next();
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

    set(cx, raw.unwrap_or_default(), idx)
}
