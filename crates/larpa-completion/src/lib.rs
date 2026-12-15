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

use larpa::desc::{Arguments, CommandDesc, Subcommands};
use minijinja::{Environment, Value, context, syntax::SyntaxConfig};

const TEMPLATES: &[(&str, &str)] = &[
    ("completion.fish", include_str!("shells/completion.fish.j2")),
    ("completion.bash", include_str!("shells/completion.bash.j2")),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shell {
    Fish,
    Bash,
}

impl Shell {
    fn template_name(self) -> &'static str {
        match self {
            Shell::Fish => "completion.fish",
            Shell::Bash => "completion.bash",
        }
    }
}

pub struct Generator {
    ctx: Value,
}

impl Generator {
    pub fn new(desc: CommandDesc) -> Self {
        let ctx = lower_command(&desc);
        Self { ctx }
    }

    pub fn generate(&self, shell: Shell) -> String {
        let mut env = Environment::new();
        env.set_syntax(
            SyntaxConfig::builder()
                .trim_blocks(true)
                .lstrip_blocks(true)
                .keep_trailing_newline(true)
                .build()
                .unwrap(),
        );

        for (name, source) in TEMPLATES {
            env.add_template(name, source).unwrap();
        }
        let tpl = env.get_template(shell.template_name()).unwrap();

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
