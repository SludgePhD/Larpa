#[cfg(test)]
mod tests;

use std::collections::HashMap;

use larpa::desc::{Arguments, CommandDesc, Subcommands};
use minijinja::{Environment, Value};

const TEMPLATES: &[(&str, &str)] =
    &[("completion.fish", include_str!("shells/completion.fish.j2"))];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shell {
    Fish,
}

impl Shell {
    fn template_name(self) -> &'static str {
        match self {
            Shell::Fish => "completion.fish",
        }
    }
}

pub struct Generator {
    desc: CommandDesc,
}

impl Generator {
    pub fn new(desc: CommandDesc) -> Self {
        Self { desc }
    }

    pub fn generate(&self, shell: Shell) -> String {
        let mut env = Environment::new();
        for (name, source) in TEMPLATES {
            env.add_template(name, source).unwrap();
        }
        let tpl = env.get_template(shell.template_name()).unwrap();

        let ctx = lower_command(&self.desc);
        tpl.render(ctx).unwrap()
    }
}

type Context = HashMap<&'static str, Value>;

fn lower_command(cmd: &CommandDesc) -> Context {
    let mut ctx = Context::new();
    ctx.insert("canonical_name", cmd.canonical_name().into());
    ctx.insert("description", cmd.description().into());
    ctx.insert("version", cmd.version().into());
    ctx.insert("authors", cmd.authors().into());
    ctx.insert("license", cmd.license().into());
    ctx.insert("homepage", cmd.homepage().into());
    ctx.insert("repository", cmd.repository().into());
    ctx.insert("args", lower_args(cmd.args()).into());
    ctx.insert("subcommands", lower_subcmds(cmd.subcommands()).into());
    ctx.insert("command", ctx.clone().into());
    ctx
}

fn lower_args(args: Arguments<'_>) -> Vec<Value> {
    args.map(|arg| {
        let mut ctx = Context::new();
        ctx.insert("is_positional", arg.is_positional().into());
        ctx.insert("is_optional", arg.is_optional().into());
        ctx.insert("is_repeating", arg.is_repeating().into());
        ctx.insert("takes_value", arg.takes_value().into());
        ctx.insert("name", arg.name().to_string().into());
        ctx.insert("value_name", arg.value_name().into());
        ctx.insert("description", arg.description().into());
        ctx.insert("custom_default", arg.custom_default().into());
        ctx.insert("short", arg.short().into());
        ctx.insert("long", arg.long().into());
        ctx.insert(
            "choices",
            arg.choices()
                .map(|ch| ch.map(|s| s.to_string()).collect::<Vec<_>>())
                .into(),
        );
        ctx.into()
    })
    .collect()
}

fn lower_subcmds(cmds: Subcommands<'_>) -> Vec<Value> {
    cmds.map(|cmd| {
        let mut ctx = Context::new();
        ctx.insert("canonical_name", cmd.canonical_name().into());
        ctx.insert("description", cmd.description().into());
        ctx.insert("args", lower_args(cmd.args()).into());
        ctx.insert("subcommands", lower_subcmds(cmd.subcommands()).into());
        ctx.into()
    })
    .collect()
}
