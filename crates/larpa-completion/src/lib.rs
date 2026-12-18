//! Completion script generator for [larpa].
//!
//! # Integration
//!
//! This crate is designed to be integrated in one of two ways.
//!
//! ## Method 1: Development-Time Generation (recommended)
//!
//! This method generates completion files in a `#[test]`, and lets you check the generated files
//! into your repository, ready to be packaged and installed.
//!
//! To do this, `larpa-completion` is added as a `[dev-dependency]`:
//!
//! ```toml
//! [dev-dependencies]
//! larpa-completion = "…"
//! ```
//!
//! Then, in an integration test like `tests/completion.rs`:
//!
//! ```
//! use larpa_completion::Generator;
//! use larpa::Command;
//! # #[derive(Command)] struct MyCommand;
//!
//! #[test]
//! fn generate() {
//!     Generator::new(MyCommand::DESC).update_dir_or_panic("completions/");
//! }
//! ```
//!
//! [`update_dir_or_panic`] will write the completion files and fail the test by panicking
//! if any completions were modified.
//! This way, developers are informed of the change when running tests locally,
//! and CI will fail if completions are not in sync.
//!
//! Since checking generated files into git is often frowned upon, this added robustness hopefully
//! alleviates some of the usual concerns with that approach.
//!
//! [`update_dir_or_panic`]: Generator::update_dir_or_panic
//!
//! ## Method 2: Runtime Generation
//!
//! This method typically involves adding a `my-cmd completion` subcommand or a `--completion`
//! argument that accepts the name of the shell.
//!
//! To that end, the [`Shell`] type can be used as the argument value, and `larpa-completion` has
//! to be added as a regular `[dependency]`.
//!
//! ```toml
//! [dependencies]
//! larpa-completion = "…"
//! ```
//!
//! Integration into your command can then look something like this:
//!
//! ```no_run
//! use larpa::Command;
//! use larpa_completion::{Generator, Shell};
//!
//! #[derive(Command)]
//! enum MyCmd {
//!     Run,
//!     Test,
//!     Check,
//!     Completion {
//!         shell: Shell,
//!     },
//! }
//!
//! fn main() {
//!     match MyCmd::from_args() {
//!         MyCmd::Run | MyCmd::Test | MyCmd::Check => {
//!             // command-specific handling goes here
//!         }
//!         MyCmd::Completion { shell } => {
//!             let completion = Generator::new(MyCmd::DESC).generate(shell);
//!             println!("{completion}");
//!         }
//!     }
//! }
//! ```
//!
//! This method matches the convention used by many *clap* applications, but requires the completion
//! generator to be part of the program binary, increasing binary size.
//!
//! It also violates the "traditional" way shell completion scripts are treated on most
//! Unix systems, where they are part of the package's static files and get installed
//! alongside the binary by the package manager.
//!
//! Of course, you're free to implement both options in your program if you wish.
//!
//! # Current Limitations
//!
//! - There is no support for dynamic completion. For example, there is no mechanism
//!   for dynamically listing all valid branches in `git branch `.
//! - The completions handle subcommands heuristically. As long as you don't use any
//!   positionals *before* subcommands, and the user doesn't use `--long cmd` where `cmd`
//!   is also the name of a subcommand, this should not be a problem.
//!
//! [larpa]: https://github.com/SludgePhD/larpa

#[cfg(test)]
mod tests;

use std::{error::Error, fmt, io, path::Path, str::FromStr};

use larpa::desc::{Arguments, CommandDesc, Subcommands};
use minijinja::{Environment, State, Value, context, syntax::SyntaxConfig, value::Rest};

const TEMPLATES: &[(&str, &str)] = &[
    ("completion.fish", include_str!("shells/completion.fish.j2")),
    ("completion.bash", include_str!("shells/completion.bash.j2")),
    ("completion.zsh", include_str!("shells/completion.zsh.j2")),
];

/// Filter that pipes the input through a user-defined macro.
fn call_macro(
    state: &mut State,
    value: Value,
    macro_name: &str,
) -> Result<String, minijinja::Error> {
    state.call_macro(macro_name, &[value])
}

/// Filter that applies a user-defined macro to each element of a list.
fn map_macro(
    state: &mut State,
    values: Value,
    macro_name: &str,
    extra_args: Rest<Value>,
) -> Result<Vec<Value>, minijinja::Error> {
    let mut out = Vec::new();

    for item in values.try_iter()? {
        // First argument is the current list element.
        // Remaining arguments are forwarded to the macro.
        let mut args = Vec::with_capacity(1 + extra_args.len());
        args.push(item);
        args.extend(extra_args.iter().cloned());

        let rendered = state.call_macro(macro_name, &args)?;
        out.push(Value::from(rendered));
    }

    Ok(out)
}

/// A shell supported by the completion generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shell {
    Fish,
    Bash,
    Zsh,
}

impl Shell {
    fn template_name(self) -> &'static str {
        match self {
            Shell::Fish => "completion.fish",
            Shell::Bash => "completion.bash",
            Shell::Zsh => "completion.zsh",
        }
    }
}

impl fmt::Display for Shell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Shell::Fish => "fish",
            Shell::Bash => "bash",
            Shell::Zsh => "zsh",
        })
    }
}
impl FromStr for Shell {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "fish" => Ok(Self::Fish),
            "bash" => Ok(Self::Bash),
            "zsh" => Ok(Self::Zsh),
            _ => Err(ParseError),
        }
    }
}

/// Error returned by the [`FromStr`] implementation of [`Shell`].
#[derive(Debug)]
pub struct ParseError;

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid or unknown shell")
    }
}
impl Error for ParseError {}

/// A shell completion script generator.
pub struct Generator {
    env: Environment<'static>,
    ctx: Value,
}

impl Generator {
    /// Creates a new generator for a [`CommandDesc`].
    pub fn new(desc: CommandDesc) -> Self {
        let mut env = Environment::new();
        env.set_syntax(
            SyntaxConfig::builder()
                .trim_blocks(true)
                .lstrip_blocks(true)
                .keep_trailing_newline(true)
                .build()
                .unwrap(),
        );
        env.add_filter("call_macro", call_macro);
        env.add_filter("map_macro", map_macro);

        for (name, source) in TEMPLATES {
            env.add_template(name, source).unwrap();
        }

        let ctx = lower_command(&desc);
        Self { env, ctx }
    }

    /// Generates a completion script for a [`Shell`].
    pub fn generate(&self, shell: Shell) -> String {
        let tpl = self.env.get_template(shell.template_name()).unwrap();

        tpl.render(&self.ctx).unwrap()
    }

    /// Generate completions for all supported shells, and panic if any of them are changed.
    ///
    /// This is intended to be invoked from a `#[test]` function, and will fail the test to indicate
    /// that the completions are not up to date.
    /// Refer to the [crate documentation][crate] for advise on how to integrate this.
    pub fn update_dir_or_panic<P: AsRef<Path>>(&self, dir: P) {
        let dir = dir.as_ref();
        let changed = self
            .update_dir(dir)
            .unwrap_or_else(|e| panic!("failed to update completions in `{}`: {e}", dir.display()));
        if changed {
            panic!(
                "Shell completion files in `{}` have been updated.\n\
                If you are running this locally, simply re-run the test and it will pass.\n\
                If this failure is happening in CI, run the test locally and push the modified completions.",
                dir.display(),
            );
        }
    }

    /// Generate completions for all supported shells, storing them in the given directory.
    ///
    /// Returns a `bool` indicating whether any of the completions have been changed by this
    /// operation.
    pub fn update_dir<P: AsRef<Path>>(&self, dir: P) -> io::Result<bool> {
        self.update_dir_impl(dir.as_ref())
    }

    fn update_dir_impl(&self, _dir: &Path) -> io::Result<bool> {
        todo!()
    }
}

fn lower_command(cmd: &CommandDesc) -> Value {
    let mut all_subcommands = Vec::new();
    let subcommands = lower_subcmds(&[], cmd.subcommands(), &mut all_subcommands);
    context! {
        canonical_name => cmd.canonical_name(),
        description => cmd.description(),
        version => cmd.version(),
        authors => cmd.authors(),
        license => cmd.license(),
        homepage => cmd.homepage(),
        repository => cmd.repository(),
        args => lower_args(cmd.args()),
        subcommands,
        all_subcommands,
    }
}

fn lower_args(args: Arguments<'_>) -> Vec<Value> {
    args.map(|arg| {
        context! {
            is_positional => arg.is_positional(),
            is_optional => arg.is_optional(),
            is_repeating => arg.is_repeating(),
            takes_value => arg.takes_value(),
            name => arg.name().to_string(),
            value_name => arg.value_name(),
            description => arg.description(),
            custom_default => arg.custom_default(),
            short => arg.short(),
            long => arg.long(),
            choices => arg.choices().map(|ch| ch.map(|s| s.to_string()).collect::<Vec<_>>()),
        }
    })
    .collect()
}

/// Lowers `cmds`, returning them as a `Vec` and appending them and all their recursive child commands to `all`.
fn lower_subcmds(chain: &[String], cmds: Subcommands<'_>, all: &mut Vec<Value>) -> Vec<Value> {
    let mut out = Vec::new();
    for cmd in cmds {
        let mut chain = chain.to_vec();
        chain.push(cmd.canonical_name().to_string());

        let subcommands = lower_subcmds(&chain, cmd.subcommands(), all);

        let lowered = context! {
            // Each subcommand has a `chain` value, which is the list of subcommands
            // that have to be invoked to get to this subcommand.
            chain => &chain,
            canonical_name => cmd.canonical_name(),
            description => cmd.description(),
            args => lower_args(cmd.args()),
            subcommands => &subcommands,
        };
        out.push(lowered.clone());
        all.push(lowered);
    }
    out
}
