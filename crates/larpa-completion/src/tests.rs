use expect_test::expect_file;
use larpa::Command;

use crate::{Generator, Shell};

const SHELLS: &[(&str, Shell)] = &[
    ("fish", Shell::Fish),
    ("bash", Shell::Bash),
    ("zsh", Shell::Zsh),
];

fn snap<C: Command>(basename: &str) {
    let g = Generator::new(C::DESC);
    for (ext, sh) in SHELLS {
        let expect = expect_file![format!("./snapshots/{basename}.{ext}")];
        let out = g.generate(*sh);
        expect.assert_eq(&out);
    }
}

#[test]
fn args() {
    // No subcommands, but positional args
    #[derive(Command)]
    #[larpa(name = "args", no_generate_tests)]
    #[allow(unused)]
    struct Args {
        #[larpa(name = ["--mode", "-m"], choices = ["mode 1", "mode' \"2"])]
        mode: String,

        #[larpa(choices = ["first choice", "second choice"])]
        pos_choices: String,
    }

    snap::<Args>("args");
}

#[test]
fn subcommands() {
    /// Tool with subcommands.
    #[derive(Command)]
    #[larpa(name = "subcommands", no_generate_tests)]
    #[allow(unused)]
    struct Subcommands {
        /// Configuration ([{'" file.
        #[larpa(name = ["-c", "--config"])]
        config: Option<String>,

        /// Input ([{'" file.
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

        /// Check ([{'" things.
        Check {
            /// Enable strict mode.
            #[larpa(flag, name = ["-s", "--strict"])]
            strict: bool,

            #[larpa(flag, name = "-u")]
            undocumented: bool,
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
            #[larpa(flag, name = ["-f", "--force"])]
            force: bool,

            /// Don't force
            #[larpa(flag, name = "--unforce", inverse_of = "force")]
            unforce: (),
        },
        // (undocumented)
        Remove {
            /// opt. positional
            #[larpa(choices = ["remoteA", "remoteB"])]
            remote: Option<String>,
        },
    }

    snap::<Subcommands>("subcommands");
}
