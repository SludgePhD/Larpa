use std::{ffi::OsStr, fmt};

use crate::{
    CommandDesc, Printer,
    desc::ArgumentDesc,
    print::Printee,
    text,
    writer::{BOLD, NBSP, RESET, Style, UNDERLINE, Writer, ZWSP},
};

/// A usage string generator.
///
/// Returned by [`CommandDesc::usage`].
pub struct Usage<'a> {
    desc: &'a CommandDesc,
    invocation: Option<&'a OsStr>,
    /// Whether to include `usage: ` as a prefix.
    prefix: bool,
    highlight_arg: Option<usize>,
    highlight_subcommand: bool,
}

impl<'a> Usage<'a> {
    pub(crate) fn new(desc: &'a CommandDesc) -> Self {
        Self {
            desc,
            invocation: None,
            prefix: false,
            highlight_arg: None,
            highlight_subcommand: false,
        }
    }

    pub(crate) fn with_invocation(self, invocation: &'a OsStr) -> Self {
        Self {
            invocation: Some(invocation),
            ..self
        }
    }

    pub(crate) fn with_prefix(self) -> Self {
        Self {
            prefix: true,
            ..self
        }
    }

    pub(crate) fn highlight_arg(self, index: usize) -> Self {
        Self {
            highlight_arg: Some(index),
            ..self
        }
    }

    pub(crate) fn highlight_subcommand(self) -> Self {
        Self {
            highlight_subcommand: true,
            ..self
        }
    }

    fn args(&self) -> impl Iterator<Item = (bool, &ArgumentDesc)> + Clone {
        self.desc
            .args()
            .iter()
            .enumerate()
            .map(|(i, desc)| (Some(i) == self.highlight_arg, desc))
    }

    pub fn printer(&self) -> Printer<'_> {
        Printer::new(self)
    }
}

impl fmt::Display for Usage<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut w = Writer::new(false);
        self.write_to(&mut w);
        f.write_str(&w.finish_string())
    }
}

impl Printee for Usage<'_> {
    fn write_to(&self, w: &mut Writer) {
        let argv0 = self
            .invocation
            .unwrap_or(OsStr::new(self.desc.canonical_name()));
        let prefix_width = if self.prefix {
            w.bold_str("usage");
            w.write_str(": ");
            7 // "usage: "
        } else {
            0
        };
        w.write_styled(BOLD, |w| w.write_bytes(argv0.as_encoded_bytes()));
        let namelen = text::width(argv0.as_encoded_bytes()) + prefix_width;
        if namelen < w.max_line_width() / 3 {
            // If more than 2/3 of the line is still free, indent the arguments so that they line up
            // nicely.
            // If the line is too narrow (for example because the command name is long) we don't do
            // this, to avoid all arguments getting crammed into the rightmost part of the terminal.
            w.set_indentation(namelen + 1);
        } else {
            w.set_indentation(prefix_width);
        }

        // Flags first.
        let mut wrote_short = false;
        for (highlight, arg) in self.args() {
            if arg.takes_value() {
                continue;
            }

            let Some(c) = arg.short() else {
                continue;
            };
            if !wrote_short {
                w.write_str(" [-");
                wrote_short = true;
            }
            if highlight {
                w.write_styled(UNDERLINE, |w| w.write_char(c));
            } else {
                w.write_char(c);
            }
        }
        if wrote_short {
            w.write_str("]");
        }
        for (highlight, arg) in self.args() {
            if arg.takes_value() {
                continue;
            }

            if let Some(long) = arg.long() {
                if highlight {
                    w.write_str(" [");
                    w.write_styled(UNDERLINE, |w| {
                        w.write_str("--");
                        w.write_str(long);
                    });
                    w.write_str("]");
                } else {
                    w.write_str(" [--");
                    w.write_str(long);
                    w.write_str("]");
                }
            }
        }

        // Named args.
        let mut named_arg = |highlight: bool, arg: &ArgumentDesc| {
            let val = arg.value_name().unwrap();
            w.write_str(" ");
            if arg.is_optional() {
                w.write_str("[");
            } else {
                w.write_style(BOLD);
            }
            if highlight {
                w.write_style(UNDERLINE);
            }
            match (arg.short(), arg.long()) {
                (Some(short), None) => {
                    w.write_str("-");
                    w.write_char(short);
                    w.write_char(NBSP);
                    w.write_str("<");
                    w.write_str(val);
                    w.write_str(">");
                }
                (None, Some(long)) => {
                    w.write_str("--");
                    w.write_str(long);
                    w.write_str("=<");
                    w.write_str(val);
                    w.write_str(">");
                }
                (Some(short), Some(long)) => {
                    w.write_str("-");
                    w.write_char(short);
                    w.write_str("/--");
                    w.write_str(long);
                    w.write_char(NBSP);
                    w.write_str("<");
                    w.write_str(val);
                    w.write_str(">");
                }
                (None, None) => unreachable!(),
            }
            w.write_style(RESET);
            if arg.is_optional() {
                w.write_str("]");
            }
            if arg.is_repeating() {
                w.write_str("...");
            }
        };
        // Print optionals first, then mandatory ones, which fits more nicely with the optional
        // flags coming first, and positionals coming last (which are often mandatory).
        let named_args = self
            .args()
            .filter(|(_, arg)| !arg.is_positional() && arg.takes_value());
        for (hl, arg) in named_args.clone() {
            if arg.is_optional() {
                named_arg(hl, arg);
            }
        }
        for (hl, arg) in named_args.clone() {
            if !arg.is_optional() {
                named_arg(hl, arg);
            }
        }

        // Positional args after named args and flags.
        for (highlight, arg) in self.args() {
            if !arg.is_positional() {
                continue;
            }
            let Some(value_name) = arg.value_name() else {
                continue;
            };

            w.write_str(" ");
            if highlight {
                w.write_style(UNDERLINE);
            }
            if arg.is_optional() {
                w.write_str("[");
            } else {
                w.write_style(BOLD);
                w.write_str("<");
            }
            w.write_str(value_name);
            if arg.is_optional() {
                w.write_str("]");
            } else {
                w.write_str(">");
            }
            if arg.is_repeating() {
                w.write_str("...");
            }
            w.write_style(RESET);
        }

        // Subcommands at the very end.
        if !self.desc.subcommands().is_empty() || self.desc.has_subcommand_fallback() {
            w.write_str(" ");
            let opt = self.desc.is_subcommand_optional();
            let mut style = Style::NONE;
            if !opt {
                style |= BOLD;
            }
            if self.highlight_subcommand {
                style |= UNDERLINE;
            }

            if opt {
                w.write_str("[");
            }
            let mut wrote_cmd = false;
            for subcmd in self.desc.subcommands() {
                if wrote_cmd {
                    w.write_style(RESET);
                    w.write_str("|");
                    w.write_char(ZWSP);
                }
                w.write_style(style);
                w.write_str(subcmd.canonical_name());
                wrote_cmd = true;
            }
            if self.desc.has_subcommand_fallback() {
                for subcmd in self.desc.discover_subcommands() {
                    if wrote_cmd {
                        w.write_style(RESET);
                        w.write_str("|");
                        w.write_char(ZWSP);
                    }
                    w.write_style(style);
                    w.write_str(&subcmd.name().to_string_lossy());
                    wrote_cmd = true;
                }
                if wrote_cmd {
                    w.write_style(RESET);
                    w.write_str("|");
                    w.write_char(ZWSP);
                }
                w.write_style(style);
                w.write_str("...");
            }
            w.write_style(RESET);
            if self.desc.is_subcommand_optional() {
                w.write_str("]");
            }
        }
    }
}

// TODO: optional long args with optional values should be printed as `[--long[=<value>]]`

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use crate::{Command, markup::markup, print::Printee, writer::Writer};
    use expect_test::{Expect, expect};

    fn check<C: Command>(expect: Expect) {
        let mut w = Writer::new(true);
        C::DESC.usage().with_prefix().write_to(&mut w);
        let mut out = w.finish_string();
        out.push('\n');

        let usage = markup(&out);
        expect.assert_eq(&usage);
    }

    #[test]
    fn optional() {
        #[derive(Command)]
        #[larpa(crate = "crate")]
        #[allow(dead_code)]
        struct MyCmd {
            #[larpa(name = "-s", default)]
            short: u8,

            #[larpa(name = "--long", default)]
            long: u8,

            #[larpa(name = ["-m", "--mixed"], default)]
            mixed: u8,

            #[larpa(default)]
            opt_positional: u8,
        }

        check::<MyCmd>(expect![[r#"
            <b>usage</b>: <b>larpa</b> [--help] [-s <SHORT>] [--long=<LONG>] [-m/--mixed <MIXED>] [OPT_POSITIONAL]
        "#]]);
    }

    #[test]
    fn required() {
        #[derive(Command)]
        #[larpa(crate = "crate")]
        #[allow(dead_code)]
        struct MyCmd {
            #[larpa(name = "-s")]
            short: u8,

            #[larpa(name = "--long")]
            long: u8,

            #[larpa(name = ["-m", "--mixed"])]
            mixed: u8,

            required_positional: u8,
        }

        check::<MyCmd>(expect![[r#"
            <b>usage</b>: <b>larpa</b> [--help] <b>-s <SHORT></b> <b>--long=<LONG></b> <b>-m/--mixed <MIXED></b> <b><REQUIRED_POSITIONAL></b>
        "#]]);
    }

    #[test]
    fn repeated() {
        #[derive(Command)]
        #[larpa(crate = "crate")]
        #[allow(dead_code)]
        struct MyCmd {
            #[larpa(name = "-s")]
            short: Vec<u8>,

            #[larpa(name = "--long")]
            long: Vec<u8>,

            #[larpa(name = ["-m", "--mixed"])]
            mixed: Vec<u8>,

            positional: Vec<u8>,
        }

        check::<MyCmd>(expect![[r#"
            <b>usage</b>: <b>larpa</b> [--help] [-s <SHORT>]... [--long=<LONG>]... [-m/--mixed <MIXED>]... [POSITIONAL]...
        "#]]);
    }

    #[test]
    fn flags() {
        #[derive(Command)]
        #[larpa(crate = "crate")]
        #[allow(dead_code)]
        struct MyCmd {
            #[larpa(name = "-s", flag)]
            short_only: u8,

            #[larpa(name = "--long", flag)]
            long: u8,

            #[larpa(name = ["-e", "--either"], flag)]
            either: u8,
        }

        check::<MyCmd>(expect![[r#"
            <b>usage</b>: <b>larpa</b> [-se] [--long] [--either] [--help]
        "#]]);
    }

    #[test]
    fn subcommands() {
        #[derive(Command)]
        #[larpa(crate = "crate", name = "git")]
        #[allow(dead_code)]
        enum Git {
            Push,
            Pull,
            Commit,
        }

        check::<Git>(expect![[r#"
            <b>usage</b>: <b>git</b> [--help] <b>push</b>|<b>pull</b>|<b>commit</b>|<b>help</b>
        "#]]);

        #[derive(Command)]
        #[larpa(crate = "crate", name = "gitwrap")]
        #[allow(dead_code)]
        struct Outer {
            #[larpa(flag, name = "-f")]
            flag: bool,

            #[larpa(subcommand)]
            git: Git,
        }

        check::<Outer>(expect![[r#"
            <b>usage</b>: <b>gitwrap</b> [-f] [--help] <b>push</b>|<b>pull</b>|<b>commit</b>|<b>help</b>
        "#]]);

        #[derive(Command)]
        #[larpa(crate = "crate", name = "opt")]
        #[allow(dead_code)]
        struct Opt {
            #[larpa(flag, name = "-f")]
            flag: bool,

            #[larpa(subcommand)]
            git: Option<Git>,
        }

        check::<Opt>(expect![[r#"
            <b>usage</b>: <b>opt</b> [-f] [--help] [push|pull|commit|help]
        "#]]);
    }

    #[test]
    fn subcommands_fallback() {
        #[derive(Command)]
        #[larpa(crate = "crate", name = "fallback-cmd")]
        #[allow(dead_code)]
        enum OnlyFallback {
            #[larpa(fallback)]
            Fallback(Vec<OsString>),
        }

        check::<OnlyFallback>(expect![[r#"
            <b>usage</b>: <b>fallback-cmd</b> [--help] <b>help</b>|<b>...</b>
        "#]]);

        #[derive(Command)]
        #[larpa(crate = "crate", name = "cmd")]
        #[allow(dead_code)]
        enum Cmd {
            List,
            Status,
            #[larpa(fallback)]
            Fallback(Vec<OsString>),
        }

        check::<Cmd>(expect![[r#"
            <b>usage</b>: <b>cmd</b> [--help] <b>list</b>|<b>status</b>|<b>help</b>|<b>...</b>
        "#]]);

        #[derive(Command)]
        #[larpa(crate = "crate", name = "embed")]
        #[allow(dead_code)]
        struct Embed {
            #[larpa(subcommand)]
            fld: Cmd,
        }

        check::<Embed>(expect![[r#"
            <b>usage</b>: <b>embed</b> [--help] <b>list</b>|<b>status</b>|<b>help</b>|<b>...</b>
        "#]]);

        #[derive(Command)]
        #[larpa(crate = "crate", name = "embed")]
        #[allow(dead_code)]
        struct EmbedOpt {
            #[larpa(subcommand)]
            fld: Option<Cmd>,
        }

        check::<EmbedOpt>(expect![[r#"
            <b>usage</b>: <b>embed</b> [--help] [list|status|help|...]
        "#]]);
    }
}
