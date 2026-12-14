use expect_test::{ExpectFile, expect_file};
use larpa::Command;

use crate::{Generator, Shell};

fn snap<C: Command>(shell: Shell, expect: ExpectFile) {
    let out = Generator::new(C::DESC).generate(shell);
    expect.assert_eq(&out);
}

#[test]
fn basic_args() {
    /// Basic command with arguments
    #[derive(Command)]
    #[larpa(
        no_generate_tests,
        homepage = "https://example.com",
        license = "License",
        name = "basic"
    )]
    #[allow(unused)]
    struct Basic {
        /// Flag
        #[larpa(flag, name = ["-f", "--flag"])]
        flag: bool,

        /// Un-Flag
        #[larpa(flag, name = ["-i", "--inverse"], inverse_of = "flag")]
        inv: (),

        // (deliberately missing a doc comment)
        #[larpa(flag, name = ["-g", "--flag2"])]
        flag2: bool,

        /// Choices
        #[larpa(name = ["--choices"], choices = ["first", "second"], default = "first")]
        choices: String,

        /// Required named argument
        #[larpa(name = ["-R", "--required"])]
        required: String,

        /// Required positional
        mandatory: String,

        /// Optional positional
        positional: Option<String>,
    }

    snap::<Basic>(Shell::Fish, expect_file!["./snapshots/basic-args.fish"]);
    snap::<Basic>(Shell::Bash, expect_file!["./snapshots/basic-args.bash"]);
}

#[test]
fn subcommands() {
    #[derive(Command)]
    #[larpa(name = "subcmds")]
    enum Main {
        Sub1(Sub1),
        Sub2,
    }

    #[derive(Command)]
    enum Sub1 {
        Nested(Nested),
    }

    #[derive(Command)]
    enum Nested {
        Deep,
    }

    snap::<Main>(Shell::Fish, expect_file!["./snapshots/subcommands.fish"]);
    snap::<Main>(Shell::Bash, expect_file!["./snapshots/subcommands.bash"]);
}

#[test]
fn subcommands_with_args() {
    /// Tool with subcommands.
    #[derive(Command)]
    #[larpa(name = "tool", no_generate_tests)]
    #[allow(unused)]
    struct Tool {
        /// Configuration file.
        #[larpa(name = ["-c", "--config"])]
        config: Option<String>,

        /// Input file.
        input: String,

        #[larpa(subcommand)]
        cmd: Cmd,
    }

    #[derive(Command)]
    #[larpa(no_generate_tests)]
    #[allow(unused)]
    enum Cmd {
        /// Manage remotes.
        Remote(Remote),

        /// Check things.
        Check {
            /// Enable strict mode.
            #[larpa(flag, name = ["-s", "--strict"])]
            strict: bool,
        },
    }

    #[derive(Command)]
    #[larpa(no_generate_tests)]
    #[allow(unused)]
    enum Remote {
        /// Add a remote.
        Add {
            /// Protocol to use.
            #[larpa(name = ["-p", "--protocol"], choices = ["ssh", "https"])]
            protocol: String,

            /// Force the operation.
            #[larpa(flag, name = "-f")]
            force: bool,
        },
    }

    snap::<Tool>(
        Shell::Fish,
        expect_file!["./snapshots/subcommands-with-args.fish"],
    );
    snap::<Tool>(
        Shell::Bash,
        expect_file!["./snapshots/subcommands-with-args.bash"],
    );
}
