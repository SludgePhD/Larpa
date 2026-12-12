use std::ffi::OsStr;

use crate::{
    Printer,
    desc::{ArgumentDesc, CommandDesc},
    print::Printee,
    text,
    writer::{BOLD, FAINT, RESET, Writer},
};

/// A help string generator.
///
/// Returned by [`CommandDesc::help`].
pub struct Help<'a> {
    desc: &'a CommandDesc,
    invocation: Option<&'a OsStr>,
}

impl<'a> Help<'a> {
    pub(crate) fn new(desc: &'a CommandDesc) -> Self {
        Self {
            desc,
            invocation: None,
        }
    }

    pub(crate) fn with_invocation(self, invocation: &'a OsStr) -> Self {
        Self {
            invocation: Some(invocation),
            ..self
        }
    }

    pub fn printer(&self) -> Printer<'_> {
        Printer::new(self)
    }
}

impl Printee for Help<'_> {
    fn write_to(&self, w: &mut Writer) {
        if let Some(desc) = self.desc.description()
            && !desc.trim().is_empty()
        {
            w.write_str(desc);
            w.write_str("\n\n");
        }

        let mut usage = self.desc.usage();
        if let Some(inv) = self.invocation {
            usage = usage.with_invocation(inv);
        }
        usage.write_to(w);
        w.write_str("\n");
        w.set_indentation(0);

        // If any positionals have documentation or choices, print all of them.
        // Otherwise this wouldn't add any information that isn't already in the usage string.
        if positionals(self.desc).any(|arg| arg.description().is_some() || arg.choices().is_some())
        {
            w.write_str("\n");
            w.bold_str("ARGUMENTS");
            w.write_str(":\n");

            let name_len = positionals(self.desc)
                .map(|arg| arg.value_name().unwrap().len())
                .max()
                .unwrap_or(0);
            let indent = name_len + 4;
            w.set_indentation(indent);

            for arg in positionals(self.desc) {
                let value = arg.value_name().unwrap();

                w.write_str("  ");
                w.bold_str(value);
                if has_arg_desc(arg) {
                    w.write_spaces(indent - value.len() - 2);
                    write_arg_desc(w, arg);
                }
                w.write_str("\n");
            }

            w.set_indentation(0);
        }

        if named(self.desc).next().is_some() {
            w.write_str("\n");
            w.bold_str("OPTIONS");
            w.write_str(":\n");

            // Left column contains "  -s, --long  "
            let longest_len = named(self.desc)
                .map(|arg| {
                    let name = arg.long().unwrap_or("").len();
                    let value = arg.value_name().map_or(0, |n| n.len() + 1);
                    name + value
                })
                .max()
                .unwrap_or(0);
            let indent = "  -s, --".len() + longest_len + "  ".len();
            w.set_indentation(indent);

            for arg in self.desc.args() {
                if arg.is_positional() {
                    continue;
                }

                w.write_str("  ");
                w.write_style(BOLD);
                let mut len = 2;
                len += match (arg.short(), arg.long()) {
                    (None, None) => unreachable!(),
                    (Some(short), None) => {
                        w.write_str("-");
                        w.write_char(short);
                        1 + text::char_width(short)
                    }
                    (None, Some(long)) => {
                        w.write_str("    --");
                        w.write_str(long);
                        6 + text::width(long.as_bytes())
                    }
                    (Some(short), Some(long)) => {
                        w.write_str("-");
                        w.write_char(short);
                        w.write_str(", --");
                        w.write_str(long);
                        6 + text::width(long.as_bytes())
                    }
                };
                w.write_style(RESET);
                if let Some(val) = arg.value_name() {
                    let sep = if arg.long().is_some() { "=" } else { " " };
                    w.write_str(sep);
                    w.write_str(val);
                    len += 1 + text::width(val.as_bytes());
                }
                if has_arg_desc(arg) {
                    w.write_spaces(indent - len);
                    write_arg_desc(w, arg);
                }
                w.write_str("\n");
            }

            w.set_indentation(0);
        }

        let discovered = self.desc.discover_subcommands();
        if !self.desc.subcommands().is_empty() || !discovered.is_empty() {
            w.write_str("\n");
            w.bold_str("SUBCOMMANDS");
            w.write_str(":\n");

            let name_width = self
                .desc
                .subcommands()
                .iter()
                .map(|cmd| text::width(cmd.canonical_name().as_bytes()))
                .chain(
                    discovered
                        .iter()
                        .map(|cmd| text::width(cmd.name().as_encoded_bytes())),
                )
                .max()
                .unwrap_or(0);
            let indent = name_width + 4;
            w.set_indentation(indent);

            for cmd in self.desc.subcommands() {
                w.write_str("  ");
                w.bold_str(cmd.canonical_name());
                if let Some(desc) = cmd.description() {
                    w.write_spaces(indent - text::width(cmd.canonical_name().as_bytes()) - 2);
                    write_multiline(w, desc);
                }
                w.write_str("\n");
            }
            for cmd in &discovered {
                w.write_str("  ");
                w.write_styled(BOLD, |w| w.write_bytes(cmd.name().as_encoded_bytes()));
                if let Some(desc) = cmd.description() {
                    w.write_spaces(indent - text::width(cmd.name().as_encoded_bytes()) - 2);
                    write_multiline(w, desc);
                } else if let Some(path) = cmd.path() {
                    w.write_spaces(indent - text::width(cmd.name().as_encoded_bytes()) - 2);
                    w.write_bytes(path.as_os_str().as_encoded_bytes());
                }
                w.write_str("\n");
            }

            w.set_indentation(0);
        }

        if self.desc.authors().is_some()
            || self.desc.homepage().is_some()
            || self.desc.repository().is_some()
            || self.desc.license().is_some()
        {
            w.write_str("\n");
        }
        if let Some(authors) = self.desc.authors() {
            write_field(w, "Authors", authors);
        }
        if let Some(hp) = self.desc.homepage() {
            write_field(w, "Homepage", hp);
        }
        if let Some(repo) = self.desc.repository() {
            write_field(w, "Repository", repo);
        }
        if let Some(license) = self.desc.license() {
            write_field(w, "License", license);
        }
    }
}

fn named(desc: &CommandDesc) -> impl Iterator<Item = &ArgumentDesc> {
    desc.args().iter().filter(|arg| !arg.is_positional())
}

fn positionals(desc: &CommandDesc) -> impl Iterator<Item = &ArgumentDesc> {
    desc.args().iter().filter(|arg| arg.is_positional())
}

/// Returns whether the argument would produce any help text.
fn has_arg_desc(arg: &ArgumentDesc) -> bool {
    arg.custom_default().is_some()
        || arg.choices().is_some()
        || arg.description().is_some_and(|desc| !desc.is_empty())
}

/// Writes the argument's description, including its `[default: …]` and `[choices: …]` suffixes
/// if present.
fn write_arg_desc(w: &mut Writer, arg: &ArgumentDesc) {
    let desc = arg.description().unwrap_or("");
    let mut lines = desc.split_inclusive('\n');
    let Some(first) = lines.next() else {
        write_arg_meta(w, arg, false);
        return;
    };

    w.write_str(first.strip_suffix('\n').unwrap_or(first));
    write_arg_meta(w, arg, !first.is_empty());
    if first.ends_with('\n') {
        w.write_str("\n");
    }

    let indent = w.indentation();
    for line in lines {
        if line != "\n" && !line.is_empty() {
            w.write_spaces(indent);
        }
        w.write_str(line);
    }
}

fn write_arg_meta(w: &mut Writer, arg: &ArgumentDesc, mut needs_space: bool) {
    if let Some(choices) = arg.choices() {
        if needs_space {
            w.write_str(" ");
        }
        w.write_choices(choices);
        needs_space = true;
    }

    if let Some(dfl) = arg.custom_default() {
        if needs_space {
            w.write_str(" ");
        }
        write_default(w, dfl);
    }
}

fn write_default(w: &mut Writer, dfl: &str) {
    w.write_styled(FAINT, |w| {
        w.write_str("[default: ");
        write_multiline(w, dfl);
        w.write_str("]");
    });
}

fn write_field(w: &mut Writer, name: &str, value: &str) {
    w.write_styled(BOLD, |f| f.write_str(name));
    w.write_str(": ");
    w.write_str(value);
    w.write_str("\n");
}

fn write_multiline(w: &mut Writer, text: &str) {
    let indent = w.indentation();
    let mut first = true;
    for line in text.split_inclusive('\n') {
        if !first && line != "\n" && !line.is_empty() {
            w.write_spaces(indent);
        }
        first = false;
        w.write_str(line);
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use expect_test::{Expect, expect};

    use crate::{Command, desc::DiscoveredSubcommand, markup::markup};

    use super::*;

    fn check<C: Command>(color: bool, expect: Expect) {
        let mut w = Writer::new(color);
        C::DESC.help().write_to(&mut w);
        let out = w.finish_string();

        let usage = markup(&out);
        expect.assert_eq(&usage);
    }

    #[test]
    fn empty() {
        /// Before.
        #[derive(Command)]
        #[larpa(
            crate = "crate",
            no_repository,
            no_license,
            no_homepage,
            name = "empty"
        )]
        /// After.
        struct Empty;

        check::<Empty>(
            true,
            expect![[r#"
                Before. After.

                <b>empty</b> [--help]

                <b>OPTIONS</b>:
                  <b>    --help</b>  Print help information.
            "#]],
        );
    }

    #[test]
    fn metadata() {
        ///
        #[derive(Command)]
        #[larpa(
            crate = "crate",
            repository = "repo",
            license = "license",
            homepage = "home page",
            name = "empty"
        )]
        struct Empty;

        check::<Empty>(
            true,
            expect![[r#"
                <b>empty</b> [--help]

                <b>OPTIONS</b>:
                  <b>    --help</b>  Print help information.

                <b>Homepage</b>: home page
                <b>Repository</b>: repo
                <b>License</b>: license
            "#]],
        );
    }

    #[test]
    fn smoke() {
        #[allow(dead_code)]
        #[derive(Command)]
        #[larpa(crate = "crate", name = "mycmd", no_generate_tests)]
        struct MyCmd {
            #[larpa(name = "--long")]
            long: u8,

            #[larpa(name = "-s")]
            short: u8,

            #[larpa(name = ["-m", "--mixed"])]
            mixed: u8,

            #[larpa(name = "--def", default = "123")]
            def: u8,

            pos: u8,

            #[larpa(subcommand)]
            _cmd: Subcmd,
        }

        #[derive(Command)]
        #[larpa(crate = "crate")]
        enum Subcmd {
            List,
            Help,
        }

        check::<MyCmd>(
            true,
            expect![[r#"
                Lousy ARgument PArser

                <b>mycmd</b> [--help] [--def=<DEF>] <b>--long=<LONG></b> <b>-s <SHORT></b> <b>-m/--mixed <MIXED></b> <b><POS></b> <b>list</b>|<b>help</b>

                <b>OPTIONS</b>:
                  <b>    --long</b>=LONG
                  <b>-s</b> SHORT
                  <b>-m, --mixed</b>=MIXED
                  <b>    --def</b>=DEF      <faint>[default: 123]</faint>
                  <b>    --help</b>         Print help information.

                <b>SUBCOMMANDS</b>:
                  <b>list</b>
                  <b>help</b>

                <b>Repository</b>: https://github.com/SludgePhD/Larpa
                <b>License</b>: 0BSD
            "#]],
        );
    }

    #[test]
    fn docs() {
        #[allow(dead_code)]
        #[derive(Command)]
        #[larpa(
            crate = "crate",
            no_repository,
            no_license,
            name = "mycmd",
            no_generate_tests
        )]
        struct MyCmd {
            /// Long. Well, not *that* long.
            #[larpa(name = "--long")]
            long: u8,

            /// Short.
            #[larpa(name = "-s")]
            short: u8,

            /// Either.
            #[larpa(name = ["-m", "--mixed"])]
            mixed: u8,

            /// This one has a default and is documented with a very long line that will be broken
            /// up to fit.
            ///
            /// Additional information for `--defaulted2`:
            /// - First item
            /// - Second item
            #[larpa(name = "--defaulted2", default = "123")]
            dfl2: u8,

            #[larpa(name = "--defaulted", default = "123")]
            dfl: u8,

            /// Documented positional with a long text that requires wrapping after the line
            /// runs on for too long.
            ///
            /// And some more text.
            pos: u8,

            positional2: u8,

            /// Another documented positional.
            positional3: u8,

            #[larpa(subcommand)]
            _cmd: Option<Subcmd>,
        }

        #[derive(Command)]
        #[larpa(crate = "crate")]
        enum Subcmd {
            /// List things.
            List,
            /// Documented subcommand with a long text that will be wrapped around so that it fits
            /// in the space.
            ///
            /// With two paragraphs.
            Documented,
            Undocumented,
        }

        check::<MyCmd>(
            false,
            expect![[r#"
                Lousy ARgument PArser

                mycmd [--help] [--defaulted2=<DFL2>] [--defaulted=<DFL>] --long=<LONG> -s <SHORT> -m/--mixed <MIXED>
                      <POS> <POSITIONAL2> <POSITIONAL3> [list|documented|undocumented|help]

                ARGUMENTS:
                  POS          Documented positional with a long text that requires wrapping after the line runs on
                               for too long.

                               And some more text.
                  POSITIONAL2
                  POSITIONAL3  Another documented positional.

                OPTIONS:
                      --long=LONG        Long. Well, not *that* long.
                  -s SHORT               Short.
                  -m, --mixed=MIXED      Either.
                      --defaulted2=DFL2  This one has a default and is documented with a very long line that will be
                                         broken up to fit. [default: 123]

                                         Additional information for `--defaulted2`:
                                         - First item
                                         - Second item
                      --defaulted=DFL    [default: 123]
                      --help             Print help information.

                SUBCOMMANDS:
                  list          List things.
                  documented    Documented subcommand with a long text that will be wrapped around so that it fits
                                in the space.

                                With two paragraphs.
                  undocumented
                  help          Print help information.
            "#]],
        );
    }

    #[test]
    fn discovered_subcommands() {
        #[allow(dead_code)]
        #[derive(Command)]
        #[larpa(crate = "crate", no_repository, no_license, name = "subcmds")]
        enum MyCmd {
            Builtin,
            #[larpa(fallback, discover = "discoverer")]
            Fallback(Vec<OsString>),
        }

        fn discoverer(_: &CommandDesc) -> Vec<DiscoveredSubcommand> {
            vec![
                DiscoveredSubcommand::new("name"),
                DiscoveredSubcommand::new("path").with_path("some/path/to/file.exe"),
                DiscoveredSubcommand::new("desc").with_description("Description"),
                DiscoveredSubcommand::new("both")
                    .with_path("some/both/file.exe")
                    .with_description("Description (2)"),
            ]
        }

        check::<MyCmd>(
            true,
            expect![[r#"
                Lousy ARgument PArser

                <b>subcmds</b> [--help] <b>builtin</b>|<b>help</b>|<b>name</b>|<b>path</b>|<b>desc</b>|<b>both</b>|<b>...</b>

                <b>OPTIONS</b>:
                  <b>    --help</b>  Print help information.

                <b>SUBCOMMANDS</b>:
                  <b>builtin</b>
                  <b>help</b>     Print help information.
                  <b>name</b>
                  <b>path</b>     some/path/to/file.exe
                  <b>desc</b>     Description
                  <b>both</b>     Description (2)
            "#]],
        );
    }
}
