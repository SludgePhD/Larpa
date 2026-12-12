//! Introspectable command description.
//!
//! This module contains [`CommandDesc`], which is automatically generated for every
//! [`Command`][crate::Command] and allows generating `--help` output, a command usage string,
//! man pages, shell completions, etc. by simply inspecting its contents.

use std::{
    ffi::{OsStr, OsString},
    fmt,
    path::{Path, PathBuf},
    slice::Iter,
};

use crate::{
    Context, Usage,
    generate::help::Help,
    private::{
        ArgumentDescImpl, ArgumentNameImpl, CommandDescImpl, CommandDescInner,
        version::default_formatter,
    },
    writer::Writer,
};

/// Introspectable command description.
#[derive(Debug, Clone)]
pub struct CommandDesc(pub(crate) CommandDescImpl);

impl CommandDesc {
    pub(crate) fn inner(&self) -> &'static CommandDescInner {
        self.0.0
    }

    /// Returns the canonical name of the command.
    ///
    /// This is derived from the name of the crate that defines the command.
    /// The *invoked name* of a command is `argv[0]`, which is typically the name of the executable,
    /// and may differ from the canonical name.
    #[inline]
    pub fn canonical_name(&self) -> &str {
        self.inner().canonical_name
    }

    #[inline]
    pub fn description(&self) -> Option<&str> {
        self.inner().description
    }

    /// Returns the version string of the command.
    ///
    /// This defaults to the Cargo package version (via `CARGO_PKG_VERSION`), but can be customized
    /// via [`#[larpa(version = "custom-version")]`][version].
    ///
    /// Returns [`None`] when no version was specified manually and `CARGO_PKG_VERSION` was not set
    /// (likely because the package wasn't built by Cargo).
    ///
    /// [version]: crate::attrs::top_level::version
    #[inline]
    pub fn version(&self) -> Option<&str> {
        self.inner().info.and_then(|info| info.version)
    }

    #[inline]
    pub fn authors(&self) -> Option<&str> {
        self.inner().info.and_then(|info| info.authors)
    }

    /// Returns the custom function used to format `--version` output, if any.
    #[inline]
    pub(crate) fn version_formatter(&self) -> fn(&Context) -> String {
        self.inner()
            .info
            .and_then(|info| info.version_formatter)
            .unwrap_or(default_formatter)
    }

    /// Returns the program license identifier.
    ///
    /// By default, this is taken from the package's `Cargo.toml`, but it can be overridden with
    /// [`#[larpa(license)]`][license].
    ///
    /// [license]: crate::attrs::top_level::license
    #[inline]
    pub fn license(&self) -> Option<&str> {
        self.inner().info.and_then(|info| info.license)
    }

    #[inline]
    pub fn homepage(&self) -> Option<&str> {
        self.inner().info.and_then(|info| info.homepage)
    }

    #[inline]
    pub fn repository(&self) -> Option<&str> {
        self.inner().info.and_then(|info| info.repository)
    }

    /// Returns an iterator over the command's arguments (both named and positional).
    ///
    /// This includes the automatically generated `--help` argument, if any.
    #[inline]
    pub fn args(&self) -> Arguments<'_> {
        Arguments::new(self.inner().args)
    }

    #[inline]
    pub fn is_subcommand_optional(&self) -> bool {
        self.inner().subcommand_optional
    }

    /// Returns `true` if there may be invokable subcommands beyond the ones in
    /// [`CommandDesc::subcommands`].
    ///
    /// This is `true` when the command is an `enum` with a variant annotated with
    /// [`#[larpa(fallback)]`][fallback].
    ///
    /// [fallback]: crate::attrs::variant::fallback
    #[inline]
    pub fn has_subcommand_fallback(&self) -> bool {
        self.inner()
            .subcommands
            .as_ref()
            .is_some_and(|d| d.has_fallback)
    }

    /// Invokes the dynamic subcommand discovery function.
    ///
    /// For `enum`s with a [`#[larpa(fallback)]`][fallback] variant, a dynamic subcommand discovery
    /// function may be provided by the user that finds additional applicable subcommands at
    /// runtime.
    ///
    /// If [`#[larpa(discover)]`][discover] was not used, this will return an empty [`Vec`].
    ///
    /// [fallback]: crate::attrs::variant::fallback
    /// [discover]: crate::attrs::variant::discover
    pub fn discover_subcommands(&self) -> Vec<DiscoveredSubcommand> {
        match self
            .inner()
            .subcommands
            .as_ref()
            .and_then(|d| d.discover_subcommands)
        {
            Some(desc) => desc(self),
            None => Vec::new(),
        }
    }

    /// Returns an iterator over the built-in subcommands, if this command has any.
    #[inline]
    pub fn subcommands(&self) -> Subcommands<'_> {
        let subcommands: &[SubcommandDesc] = match self.inner().subcommands.as_ref() {
            Some(desc) => desc.subcommands,
            None => &[],
        };
        Subcommands::new(subcommands)
    }

    pub fn usage(&self) -> Usage<'_> {
        Usage::new(self)
    }

    pub fn help(&self) -> Help<'_> {
        Help::new(self)
    }
}

/// An iterator over a command's arguments.
///
/// Returned by [`CommandDesc::args`] and [`SubcommandDesc::args`].
#[derive(Debug, Clone)]
pub struct Arguments<'a> {
    iter: Iter<'a, ArgumentDesc>,
}

impl<'a> Arguments<'a> {
    fn new(args: &'a [ArgumentDesc]) -> Self {
        Self { iter: args.iter() }
    }
}

impl Iterator for Arguments<'_> {
    type Item = ArgumentDesc;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next().cloned()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

impl ExactSizeIterator for Arguments<'_> {}

/// An iterator over a command's built-in subcommands.
///
/// Returned by [`CommandDesc::subcommands`] and [`SubcommandDesc::subcommands`].
#[derive(Debug, Clone)]
pub struct Subcommands<'a> {
    iter: Iter<'a, SubcommandDesc>,
}

impl<'a> Subcommands<'a> {
    fn new(subcommands: &'a [SubcommandDesc]) -> Self {
        Self {
            iter: subcommands.iter(),
        }
    }
}

impl Iterator for Subcommands<'_> {
    type Item = SubcommandDesc;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next().cloned()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

impl ExactSizeIterator for Subcommands<'_> {}

/// An iterator over an argument's allowed values.
///
/// Returned by [`ArgumentDesc::choices`].
#[derive(Debug, Clone)]
pub struct Choices<'a> {
    iter: Iter<'a, &'a str>,
}

impl<'a> Choices<'a> {
    fn new(choices: &'a [&'a str]) -> Self {
        Self {
            iter: choices.iter(),
        }
    }
}

impl<'a> Iterator for Choices<'a> {
    type Item = &'a str;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next().copied()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

impl ExactSizeIterator for Choices<'_> {}

/// Description of a built-in subcommand.
///
/// Returned by [`CommandDesc::subcommands`].
#[derive(Debug, Clone)]
pub struct SubcommandDesc(pub(crate) CommandDesc);

impl SubcommandDesc {
    #[inline]
    pub fn canonical_name(&self) -> &str {
        self.0.canonical_name()
    }

    #[inline]
    pub fn description(&self) -> Option<&str> {
        self.0.description()
    }

    /// Returns an iterator over the subcommand's arguments.
    #[inline]
    pub fn args(&self) -> Arguments<'_> {
        self.0.args()
    }

    /// Returns an iterator over the subcommand's built-in subcommands.
    #[inline]
    pub fn subcommands(&self) -> Subcommands<'_> {
        self.0.subcommands()
    }
}

/// A dynamically discovered subcommand (for example, from searching `$PATH`).
///
/// This type can be returned by a user-defined external subcommand discovery function.
/// For more information on how to set this up, please refer to the documentation for the
/// [`#[larpa(discover)]`][discover] attribute.
///
/// [discover]: crate::attrs::variant::discover
#[derive(Debug)]
pub struct DiscoveredSubcommand {
    name: OsString,
    description: Option<String>,
    path: Option<PathBuf>,
}

impl DiscoveredSubcommand {
    /// Creates a [`DiscoveredSubcommand`] with the given subcommand name.
    ///
    /// It is assumed that `$cmd $name` (where `$cmd` is the canonical name of the command,
    /// and `$name` is the `name` argument of this function) will invoke this subcommand.
    pub fn new(name: impl Into<OsString>) -> Self {
        Self {
            name: name.into(),
            description: None,
            path: None,
        }
    }

    /// Sets the description of this subcommand.
    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    /// Sets the path to the external subcommand.
    pub fn with_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.path = Some(path.into());
        self
    }

    #[inline]
    pub fn name(&self) -> &OsStr {
        &self.name
    }

    #[inline]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    #[inline]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
}

/// Description of a command-line argument.
///
/// Returned by [`CommandDesc::args`] and [`SubcommandDesc::args`].
#[derive(Debug, Clone)]
pub struct ArgumentDesc(pub(crate) ArgumentDescImpl);

impl ArgumentDesc {
    /// Returns whether the argument is positional.
    ///
    /// Positional arguments have neither a short nor a long flag associated with them, and are
    /// matched purely by their position in the command line.
    #[inline]
    pub fn is_positional(&self) -> bool {
        self.short().is_none() && self.long().is_none()
    }

    /// Returns whether the argument is optional.
    #[inline]
    pub fn is_optional(&self) -> bool {
        self.0.optional
    }

    /// Returns whether the argument is required.
    ///
    /// This is the inverse of [`is_optional`][Self::is_optional].
    ///
    /// If a required argument is not provided, parsing will fail.
    #[inline]
    pub fn is_required(&self) -> bool {
        !self.is_optional()
    }

    /// Returns whether the argument can be provided multiple times.
    #[inline]
    pub fn is_repeating(&self) -> bool {
        self.0.repeating
    }

    /// Returns whether this argument takes a value.
    ///
    /// If `false`, the argument is a flag that only cares about whether (or how many times) it is
    /// present.
    #[inline]
    pub fn takes_value(&self) -> bool {
        self.value_name().is_some()
    }

    #[inline]
    pub fn value_name(&self) -> Option<&str> {
        self.0.name.0.value_name
    }

    /// Returns the description of this argument.
    #[inline]
    pub fn description(&self) -> Option<&str> {
        self.0.description
    }

    /// Returns the custom default value (if any).
    ///
    /// Note that this will only return [`Some`] when using
    /// [`#[larpa(default = "custom value")]`][dfl].
    /// Using [`#[larpa(default)]`][dfl] alone will use the field type's [`Default`] implementation
    /// and this method will return [`None`].
    ///
    /// [dfl]: crate::attrs::field::default
    #[inline]
    pub fn custom_default(&self) -> Option<&str> {
        self.0.custom_default
    }

    /// Returns an iterator over the allowed values for this argument.
    ///
    /// This is the value of [`#[larpa(choices = […])]`][choices] if it is present.
    /// Otherwise, if this argument uses a built-in type with a list of choices (like [`Color`]),
    /// it will be the type's list of values.
    /// In any other case, this will return [`None`].
    ///
    /// [choices]: crate::attrs::field::choices
    /// [`Color`]: crate::types::Color
    #[inline]
    pub fn choices(&self) -> Option<Choices<'_>> {
        let choices = (self.0.choices?)();
        if choices.is_empty() {
            None
        } else {
            Some(Choices::new(choices))
        }
    }

    /// Returns the argument's short form (eg. `-s`), without the leading `-`.
    #[inline]
    pub fn short(&self) -> Option<char> {
        self.0.name.0.short
    }

    /// Returns the argument's long form (eg. `--long`), without the leading `--`.
    #[inline]
    pub fn long(&self) -> Option<&str> {
        self.0.name.0.long
    }

    pub fn name(&self) -> &ArgumentName {
        &self.0.name
    }
}

/// A [`Display`][fmt::Display]able name of a command-line argument.
#[derive(Debug, Clone)]
pub struct ArgumentName(pub(crate) ArgumentNameImpl);

impl ArgumentName {
    pub(crate) fn write_to(&self, w: &mut Writer) {
        if self.0.short.is_none() && self.0.long.is_none() {
            w.write_str(self.0.value_name.unwrap());
        } else {
            if let Some(short) = self.0.short {
                w.write_str("-");
                w.write_char(short);
            }
            if self.0.short.is_some() && self.0.long.is_some() {
                w.write_str("/");
            }
            if let Some(long) = self.0.long {
                w.write_str("--");
                w.write_str(long);
            }
        }
    }
}

impl fmt::Display for ArgumentName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut w = Writer::new(false);
        self.write_to(&mut w);
        f.write_str(&w.finish_string())
    }
}
