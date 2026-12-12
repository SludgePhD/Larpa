//! Internal functionality used by the derive macro.
//!
//! Not part of the public API. Semver-exempt.

pub mod attrs;
pub mod discover;
mod snap;
pub mod version;

use std::ffi::OsString;
use std::fmt;

use crate::desc::{ArgumentName, DiscoveredSubcommand};

pub use crate::desc::CommandDesc;
pub use crate::error::ErrorKind;
pub use crate::flag::{Flag, FlagInternal, InvertibleFlag};
pub use crate::parser::{help_subcommand, parse_command_args};
pub use crate::raw_parser::{ParseState, RawArg};
use crate::value::ValueError;
pub use crate::value::{Converter, parse_with};
pub use crate::{
    Command, Context, Error,
    desc::{ArgumentDesc, SubcommandDesc},
};

pub use snap::snap;

pub use core::default::Default;
pub use core::option::Option::{self, None, Some};
pub use core::result::Result::{Err, Ok};
pub use core::str::FromStr;
pub use std::ffi::OsStr;
pub use std::vec::Vec;

pub mod prelude {
    pub use super::ContextExt as _;
    pub use crate::value::{
        ViaArgValue as _, ViaArgValueChoices as _, ViaFromStr as _, ViaTryFromOsStr as _,
        ViaTryFromStr as _,
    };
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

pub fn dummy_context() -> Context {
    Context::dummy()
}

/// Applies a user-provided validation function to a parsed command.
#[inline(never)]
pub fn validate<T, E>(
    cx: &Context,
    value: T,
    validate: fn(&Context, T) -> Result<T, E>,
) -> Result<T>
where
    E: fmt::Display,
{
    validate(cx, value).map_err(|e| cx.err_validation(e.to_string()))
}

/// Methods on [`Context`] that are used by macro-generated code.
///
/// Everything that is only needed by the parser itself lives as an inherent (crate-private)
/// method on [`Context`] instead.
pub trait ContextExt {
    fn for_subcommand(&self, invoked_name: &OsStr, desc: CommandDesc) -> Context;
    fn drain(&self, cmd: &OsStr, p: &mut ParseState) -> Vec<OsString>;
    fn err_missing_subcommand(&self) -> Error;
    fn err_missing_arg(&self, index: usize) -> Error;
    fn err_unknown_subcommand(&self, cmd: &OsStr) -> Error;
    fn err_duplicate(&self, argidx: usize) -> Error;
    fn err_value(&self, value: &OsStr, e: ValueError, argidx: usize) -> Error;
    fn err_validation(&self, error: String) -> Error;
}

impl ContextExt for Context {
    #[inline]
    fn for_subcommand(&self, invoked_name: &OsStr, desc: CommandDesc) -> Context {
        let command_chain = OsString::from_iter([
            self.command_chain.as_os_str(),
            OsStr::new(" "),
            invoked_name,
        ]);
        Context {
            chunks: self.chunks.clone(),
            command_chain,
            desc,
            root_desc: self.root_desc.clone(),
            color: self.color,
            verbosity: self.verbosity,
            version_requested: self.version_requested,
            help_requested: self.help_requested,
        }
    }

    #[inline]
    fn drain(&self, cmd: &OsStr, p: &mut ParseState) -> Vec<OsString> {
        let chunks = &self.chunks()[p.chunk_index()..];
        let mut out = Vec::with_capacity(chunks.len() + 1);
        out.push(cmd.to_os_string());
        out.extend_from_slice(chunks);
        out
    }

    #[inline]
    fn err_missing_subcommand(&self) -> Error {
        self.err(ErrorKind::MissingSubcommand)
    }

    #[inline]
    fn err_missing_arg(&self, index: usize) -> Error {
        self.err(ErrorKind::MissingArg(index))
    }

    #[inline]
    fn err_unknown_subcommand(&self, cmd: &OsStr) -> Error {
        self.err(ErrorKind::UnknownSubcommand(cmd.to_os_string()))
    }

    fn err_duplicate(&self, argidx: usize) -> Error {
        self.err(ErrorKind::DuplicateArg(argidx))
    }

    fn err_value(&self, value: &OsStr, e: ValueError, argidx: usize) -> Error {
        self.err(ErrorKind::ValueParseError {
            arg: argidx,
            value: value.into(),
            error: Some(e),
        })
    }

    fn err_validation(&self, error: String) -> Error {
        self.err(ErrorKind::ValidationError(error))
    }
}

pub trait CommandInternal: Sized {
    fn parse(cx: &mut Context, p: &mut ParseState) -> Result<Self>;
}

#[diagnostic::on_unimplemented(
    message = "`{Self}` is not an `enum` of subcommands",
    label = "types used with `#[larpa(subcommand)]` must be `enum`s that derive `Command`"
)]
pub trait Subcommands: Sized {
    const ENUM_DESC: SubcommandEnumDesc;

    /// Parses the subcommand `cmd`.
    fn dispatch(cmd: &OsStr, cx: &mut Context, p: &mut ParseState) -> Result<Self>;
}

/// Looks up a subcommand by name.
#[inline(never)]
pub fn find_subcommand(desc: &SubcommandEnumDesc, cmd: &OsStr) -> Option<(usize, CommandDesc)> {
    let bytes = cmd.as_encoded_bytes();
    for (idx, subcommand) in desc.subcommands.iter().enumerate() {
        if subcommand.canonical_name().as_bytes() == bytes {
            let subcommand_desc = subcommand.0.clone();
            return Some((idx, subcommand_desc));
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct CommandDescImpl(pub &'static CommandDescInner);

#[derive(Debug)]
pub struct CommandDescInner {
    pub canonical_name: &'static str,
    pub description: Option<&'static str>,
    pub args: &'static [ArgumentDesc],
    pub subcommands: Option<&'static SubcommandEnumDesc>,
    /// For `enum`s, metadata is only present on the top-level command, not on the `CommandDesc`
    /// generated for each subcommand. This saves code/data size.
    pub info: Option<&'static CommandInfo>,
    pub subcommand_optional: bool,
}

/// Metadata of a top-level command.
#[derive(Debug)]
pub struct CommandInfo {
    pub version: Option<&'static str>,
    pub authors: Option<&'static str>,
    pub license: Option<&'static str>,
    pub homepage: Option<&'static str>,
    pub repository: Option<&'static str>,
    pub version_formatter: Option<fn(&Context) -> String>,
}

#[derive(Debug)]
pub struct SubcommandEnumDesc {
    pub has_fallback: bool,
    pub discover_subcommands: Option<fn(&CommandDesc) -> Vec<DiscoveredSubcommand>>,
    pub subcommands: &'static [SubcommandDesc],
}

#[derive(Debug, Clone)]
pub struct ArgumentDescImpl {
    pub description: Option<&'static str>,
    pub name: ArgumentName,
    pub custom_default: Option<&'static str>,
    pub choices: Option<fn() -> &'static [&'static str]>,
    pub optional: bool,
    pub repeating: bool,
    pub source: ArgSource,
}

#[derive(Debug, Clone)]
pub enum ArgSource {
    /// "Real" user-defined argument.
    User,
    /// Automatically generated `--help` argument.
    AutoHelp,
}

#[derive(Debug, Clone)]
pub struct ArgumentNameImpl {
    pub short: Option<char>,
    pub long: Option<&'static str>,
    /// `None` for flags (which are required to have either a short or long form).
    pub value_name: Option<&'static str>,
}

pub const fn command_desc(imp: CommandDescImpl) -> CommandDesc {
    CommandDesc(imp)
}
pub const fn command_desc_impl(desc: CommandDesc) -> CommandDescImpl {
    desc.0
}
pub const fn subcommand_desc(imp: CommandDescImpl) -> SubcommandDesc {
    SubcommandDesc(CommandDesc(imp))
}
pub const fn argument_desc(imp: ArgumentDescImpl) -> ArgumentDesc {
    ArgumentDesc(imp)
}
pub const fn argument_name(imp: ArgumentNameImpl) -> ArgumentName {
    ArgumentName(imp)
}
