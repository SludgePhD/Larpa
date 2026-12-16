//! Completion script generator for [larpa].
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

use std::{error::Error, fmt, str::FromStr};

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

#[derive(Debug)]
pub struct ParseError;

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid or unknown shell")
    }
}
impl Error for ParseError {}

pub struct Generator {
    env: Environment<'static>,
    ctx: Value,
}

impl Generator {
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

    pub fn generate(&self, shell: Shell) -> String {
        let tpl = self.env.get_template(shell.template_name()).unwrap();

        tpl.render(&self.ctx).unwrap()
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
