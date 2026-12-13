use std::ffi::OsString;

use expect_test::expect;

use crate::desc::{CommandDesc, DiscoveredSubcommand};
use crate::{Command, tests::check_err};

#[test]
fn basic_subcommands() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum MyCmd {
        Sub1,
        #[larpa(name = "sub2")]
        Other,
    }

    assert_eq!(MyCmd::from_iter(["my-cmd", "sub1"]), MyCmd::Sub1);
    assert_eq!(MyCmd::from_iter(["my-cmd", "sub2"]), MyCmd::Other);

    check_err::<MyCmd>(
        ["my-cmd"],
        expect![[r#"
            <red>error</red>: a subcommand is required

            <b>usage</b>: <b>my-cmd</b> [--help] <u><b>sub1</b></u>|<u><b>sub2</b></u>|<u><b>help</b></u>
        "#]],
    );
    check_err::<MyCmd>(
        ["my-cmd", "other"],
        expect![[r#"
            <red>error</red>: unknown subcommand `<yellow><i>other</i></yellow>`

            <b>usage</b>: <b>my-cmd</b> [--help] <u><b>sub1</b></u>|<u><b>sub2</b></u>|<u><b>help</b></u>
        "#]],
    );
}

#[test]
fn subcommand_args() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum MyCmd {
        Sub1 {
            #[larpa(flag, name = "-f")]
            first: u8,
        },
        Sub2 {
            #[larpa(flag, name = "-s")]
            second: u8,
        },
    }

    check_err::<MyCmd>(
        ["my-cmd"],
        expect![[r#"
            <red>error</red>: a subcommand is required

            <b>usage</b>: <b>my-cmd</b> [--help] <u><b>sub1</b></u>|<u><b>sub2</b></u>|<u><b>help</b></u>
        "#]],
    );
    check_err::<MyCmd>(
        ["my-cmd", "weirdcmd"],
        expect![[r#"
            <red>error</red>: unknown subcommand `<yellow><i>weirdcmd</i></yellow>`

            <b>usage</b>: <b>my-cmd</b> [--help] <u><b>sub1</b></u>|<u><b>sub2</b></u>|<u><b>help</b></u>
        "#]],
    );
    assert_eq!(
        MyCmd::from_iter(["my-cmd", "sub1"]),
        MyCmd::Sub1 { first: 0 }
    );
    assert_eq!(
        MyCmd::from_iter(["my-cmd", "sub1", "-f"]),
        MyCmd::Sub1 { first: 1 }
    );
    assert_eq!(
        MyCmd::from_iter(["my-cmd", "sub1", "-ff"]),
        MyCmd::Sub1 { first: 2 }
    );
    check_err::<MyCmd>(
        ["my-cmd", "sub1", "-s"],
        expect![[r#"
            <red>error</red>: unexpected argument `<yellow><i>-s</i></yellow>`

            <b>usage</b>: <b>my-cmd sub1</b> [-f] [--help]
        "#]],
    );

    assert_eq!(
        MyCmd::from_iter(["my-cmd", "sub2"]),
        MyCmd::Sub2 { second: 0 }
    );
    assert_eq!(
        MyCmd::from_iter(["my-cmd", "sub2", "-s"]),
        MyCmd::Sub2 { second: 1 }
    );
    assert_eq!(
        MyCmd::from_iter(["my-cmd", "sub2", "-ss"]),
        MyCmd::Sub2 { second: 2 }
    );
    check_err::<MyCmd>(
        ["my-cmd", "sub2", "-f"],
        expect![[r#"
            <red>error</red>: unexpected argument `<yellow><i>-f</i></yellow>`

            <b>usage</b>: <b>my-cmd sub2</b> [-s] [--help]
        "#]],
    );
    check_err::<MyCmd>(
        ["my-cmd", "sub2", "bla"],
        expect![[r#"
            <red>error</red>: unexpected argument `<yellow><i>bla</i></yellow>`

            <b>usage</b>: <b>my-cmd sub2</b> [-s] [--help]
        "#]],
    );
}

#[test]
fn wrapped() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum MyCmd {
        Sub1 {
            #[larpa(flag, name = "-f")]
            first: u8,
        },
        Sub2(Sub2),
    }

    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    struct Sub2 {
        #[larpa(flag, name = "-s")]
        second: u8,
    }

    assert_eq!(
        MyCmd::from_iter(["my-cmd", "sub2"]),
        MyCmd::Sub2(Sub2 { second: 0 })
    );
    assert_eq!(
        MyCmd::from_iter(["my-cmd", "sub2", "-ss"]),
        MyCmd::Sub2(Sub2 { second: 2 })
    );
}

#[test]
fn subcommand_takes_arg() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum MyCmd {
        Sub1 {
            #[larpa(name = "-i")]
            int: u8,
        },
    }

    assert_eq!(
        MyCmd::from_iter(["my-cmd", "sub1", "-i9"]),
        MyCmd::Sub1 { int: 9 },
    );
}

#[test]
fn fallback() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum MyCmd {
        Builtin {
            #[larpa(flag, name = "-f")]
            first: u8,
        },
        #[larpa(fallback)]
        External(Vec<OsString>),
    }

    assert_eq!(
        MyCmd::from_iter(["my-cmd", "builtin"]),
        MyCmd::Builtin { first: 0 },
    );
    assert_eq!(
        MyCmd::from_iter(["my-cmd", "builtin", "-f"]),
        MyCmd::Builtin { first: 1 },
    );
    assert_eq!(
        MyCmd::from_iter(["my-cmd", "dunno"]),
        MyCmd::External(vec!["dunno".into()]),
    );
    assert_eq!(
        MyCmd::from_iter(["my-cmd", "dunno", "--bla"]),
        MyCmd::External(vec!["dunno".into(), "--bla".into()]),
    );
}

#[test]
fn subcommand_field() {
    ///
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate", no_repository, no_license)]
    struct Cmd {
        #[larpa(flag, name = "-a")]
        arg: u8,

        #[larpa(subcommand)]
        subcmd: Subcmd,
    }

    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum Subcmd {
        List,
        Status,
    }

    assert_eq!(
        Cmd::from_iter(["cmd", "list"]),
        Cmd {
            arg: 0,
            subcmd: Subcmd::List
        }
    );
    assert_eq!(
        Cmd::from_iter(["cmd", "-a", "list"]),
        Cmd {
            arg: 1,
            subcmd: Subcmd::List
        }
    );
    assert_eq!(
        Cmd::from_iter(["cmd", "-a", "status"]),
        Cmd {
            arg: 1,
            subcmd: Subcmd::Status
        }
    );

    check_err::<Cmd>(
        ["cmd"],
        expect![[r#"
            <red>error</red>: a subcommand is required

            <b>usage</b>: <b>cmd</b> [-a] [--help] <u><b>list</b></u>|<u><b>status</b></u>|<u><b>help</b></u>
        "#]],
    );

    // The generated `help` subcommand also applies to subcommand enums embedded in structs.
    check_err::<Cmd>(
        ["cmd", "help"],
        expect![[r#"
            <b>cmd</b> [-a] [--help] <b>list</b>|<b>status</b>|<b>help</b>

            <b>OPTIONS</b>:
              <b>-a</b>
              <b>    --help</b>  Print help information.

            <b>SUBCOMMANDS</b>:
              <b>list</b>
              <b>status</b>
              <b>help</b>    Print help information.
        "#]],
    );
}

#[test]
fn opt_subcommand_field() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    struct Cmd {
        #[larpa(name = "-n")]
        num: u8,

        #[larpa(subcommand)]
        subcmd: Option<Subcmd>,
    }

    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum Subcmd {
        List,
        Status,
    }

    assert_eq!(
        Cmd::from_iter(["cmd", "-n1", "list"]),
        Cmd {
            num: 1,
            subcmd: Some(Subcmd::List),
        }
    );
    assert_eq!(
        Cmd::from_iter(["cmd", "-n1"]),
        Cmd {
            num: 1,
            subcmd: None,
        }
    );
}

#[test]
fn with_required_arg() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    struct Cmd {
        #[larpa(name = "-a")]
        arg: u8,

        #[larpa(subcommand)]
        subcmd: Subcmd,
    }

    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum Subcmd {
        List,
        Status,
    }

    check_err::<Cmd>(
        ["cmd"],
        expect![[r#"
            <red>error</red>: missing argument `<yellow><i>-a</i></yellow>`

            <b>usage</b>: <b>cmd</b> [--help] <b><u>-a <ARG></b></u> <b>list</b>|<b>status</b>|<b>help</b>
        "#]],
    );
    check_err::<Cmd>(
        ["cmd", "list"],
        expect![[r#"
            <red>error</red>: missing argument `<yellow><i>-a</i></yellow>`

            <b>usage</b>: <b>cmd</b> [--help] <b><u>-a <ARG></b></u> <b>list</b>|<b>status</b>|<b>help</b>
        "#]],
    );

    check_err::<Cmd>(
        ["cmd", "-a"],
        expect![[r#"
            <red>error</red>: argument `<yellow><i>-a</i></yellow>` requires a value

            <b>usage</b>: <b>cmd</b> [--help] <b><u>-a <ARG></b></u> <b>list</b>|<b>status</b>|<b>help</b>
        "#]],
    );

    check_err::<Cmd>(
        ["cmd", "-a", "3"],
        expect![[r#"
            <red>error</red>: a subcommand is required

            <b>usage</b>: <b>cmd</b> [--help] <b>-a <ARG></b> <u><b>list</b></u>|<u><b>status</b></u>|<u><b>help</b></u>
        "#]],
    );
}

#[test]
fn with_positional() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    struct Pos {
        positional: u8,
        #[larpa(subcommand)]
        subcmd: Option<Subcmd>,
    }

    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum Subcmd {
        List,
        Status,
    }

    assert_eq!(
        Pos::from_iter(["cmd", "123"]),
        Pos {
            positional: 123,
            subcmd: None,
        }
    );
    assert_eq!(
        Pos::from_iter(["cmd", "123", "list"]),
        Pos {
            positional: 123,
            subcmd: Some(Subcmd::List),
        }
    );
    check_err::<Pos>(
        ["cmd", "list"],
        expect![[r#"
            <red>error</red>: invalid value '<i><b>list</b></i>' for argument `<yellow><i>POSITIONAL</i></yellow>`: invalid digit found in string

            <b>usage</b>: <b>cmd</b> [--help] <u><b><POSITIONAL></b></u> [list|status|help]
        "#]],
    );
    check_err::<Pos>(
        ["cmd", "help"],
        expect![[r#"
            <red>error</red>: invalid value '<i><b>help</b></i>' for argument `<yellow><i>POSITIONAL</i></yellow>`: invalid digit found in string

            <b>usage</b>: <b>cmd</b> [--help] <u><b><POSITIONAL></b></u> [list|status|help]
        "#]],
    );
}

#[test]
fn default_discovery() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate", name = "larpa-test-cmd-without-subcommands")]
    enum Cmd {
        #[larpa(fallback, discover)]
        Fallback(Vec<OsString>),
    }

    check_err::<Cmd>(
        ["cmd"],
        expect![[r#"
            <red>error</red>: a subcommand is required

            <b>usage</b>: <b>cmd</b> [--help] <u><b>help</b></u>|<u><b>...</b></u>
        "#]],
    );
}

#[test]
fn custom_discovery() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate", name = "cmd")]
    enum Cmd {
        #[larpa(fallback, discover = "custom_discovery")]
        Fallback(Vec<OsString>),
    }

    fn custom_discovery(_desc: &CommandDesc) -> Vec<DiscoveredSubcommand> {
        vec![DiscoveredSubcommand::new("dynamic")]
    }

    check_err::<Cmd>(
        ["cmd"],
        expect![[r#"
            <red>error</red>: a subcommand is required

            <b>usage</b>: <b>cmd</b> [--help] <u><b>help</b></u>|<u><b>dynamic</b></u>|<u><b>...</b></u>
        "#]],
    );
}

#[test]
fn nested() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum Cmd {
        Sub1(Sub1),
    }

    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum Sub1 {
        Sub2(Sub2),
    }

    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum Sub2 {
        Done,
    }

    Cmd::from_iter(["top-level", "sub1", "sub2", "done"]);

    check_err::<Cmd>(
        ["cmd", "sub1", "sub2", "wrong"],
        expect![[r#"
            <red>error</red>: unknown subcommand `<yellow><i>wrong</i></yellow>`

            <b>usage</b>: <b>cmd sub1 sub2</b> [--help] <u><b>done</b></u>|<u><b>help</b></u>
        "#]],
    );
    check_err::<Cmd>(
        ["cmd", "sub1", "sub2"],
        expect![[r#"
            <red>error</red>: a subcommand is required

            <b>usage</b>: <b>cmd sub1 sub2</b> [--help] <u><b>done</b></u>|<u><b>help</b></u>
        "#]],
    );
    check_err::<Cmd>(
        ["cmd", "sub1"],
        expect![[r#"
            <red>error</red>: a subcommand is required

            <b>usage</b>: <b>cmd sub1</b> [--help] <u><b>sub2</b></u>|<u><b>help</b></u>
        "#]],
    );
    check_err::<Cmd>(
        ["cmd"],
        expect![[r#"
            <red>error</red>: a subcommand is required

            <b>usage</b>: <b>cmd</b> [--help] <u><b>sub1</b></u>|<u><b>help</b></u>
        "#]],
    );
}

#[test]
fn top_level_help_flag() {
    ///
    #[derive(Command)]
    #[larpa(crate = "crate", no_repository, no_license)]
    enum Git {
        Status,
        Push,
        Pull,
    }

    check_err::<Git>(
        ["git", "--help"],
        expect![[r#"
            <b>git</b> [--help] <b>status</b>|<b>push</b>|<b>pull</b>|<b>help</b>

            <b>OPTIONS</b>:
              <b>    --help</b>  Print help information.

            <b>SUBCOMMANDS</b>:
              <b>status</b>
              <b>push</b>
              <b>pull</b>
              <b>help</b>    Print help information.
        "#]],
    );

    // A top-level `--help` before a subcommand applies to that subcommand, just like it does for
    // structs that embed a subcommand enum.
    check_err::<Git>(
        ["git", "--help", "status"],
        expect![[r#"
            <b>git status</b> [--help]

            <b>OPTIONS</b>:
              <b>    --help</b>  Print help information.
        "#]],
    );

    ///
    #[derive(Command)]
    #[larpa(crate = "crate", no_repository, no_license)]
    struct GitWrapper {
        #[larpa(subcommand)]
        _cmd: Git,
    }

    check_err::<GitWrapper>(
        ["git", "--help"],
        expect![[r#"
            <b>git</b> [--help] <b>status</b>|<b>push</b>|<b>pull</b>|<b>help</b>

            <b>OPTIONS</b>:
              <b>    --help</b>  Print help information.

            <b>SUBCOMMANDS</b>:
              <b>status</b>
              <b>push</b>
              <b>pull</b>
              <b>help</b>    Print help information.
        "#]],
    );
}

#[test]
fn help_subcommand() {
    ///
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate", no_repository, no_license)]
    enum Git {
        Status,
        Push {
            /// Force-overwrite the remote ref.
            #[larpa(flag, name = ["-f", "--force"])]
            force: bool,

            /// The remote to push to.
            remote: String,
        },
    }

    assert_eq!(Git::DESC.subcommands().len(), 3);
    assert_eq!(
        Git::DESC.subcommands().nth(2).unwrap().canonical_name(),
        "help"
    );

    // `cmd help` behaves like `cmd --help`
    check_err::<Git>(
        ["git", "help"],
        expect![[r#"
            <b>git</b> [--help] <b>status</b>|<b>push</b>|<b>help</b>

            <b>OPTIONS</b>:
              <b>    --help</b>  Print help information.

            <b>SUBCOMMANDS</b>:
              <b>status</b>
              <b>push</b>
              <b>help</b>    Print help information.
        "#]],
    );

    // `cmd help <subcommand>` shows the subcommand's help, just like `--help <subcommand>`
    check_err::<Git>(
        ["git", "help", "push"],
        expect![[r#"
            <b>git push</b> [-f] [--force] [--help] <b><REMOTE></b>

            <b>ARGUMENTS</b>:
              <b>REMOTE</b>  The remote to push to.

            <b>OPTIONS</b>:
              <b>-f, --force</b>  Force-overwrite the remote ref.
              <b>    --help</b>   Print help information.
        "#]],
    );

    // Unknown subcommands are still reported as such.
    check_err::<Git>(
        ["git", "help", "nope"],
        expect![[r#"
            <red>error</red>: unknown subcommand `<yellow><i>nope</i></yellow>`

            <b>usage</b>: <b>git</b> [--help] <u><b>status</b></u>|<u><b>push</b></u>|<u><b>help</b></u>
        "#]],
    );

    // Nested subcommands can be selected too.
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate", no_repository, no_license)]
    enum Outer {
        Inner(Inner),
    }

    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate", no_repository, no_license)]
    enum Inner {
        Leaf,
    }

    check_err::<Outer>(
        ["outer", "help", "inner", "leaf"],
        expect![[r#"
            <b>outer inner leaf</b> [--help]

            <b>OPTIONS</b>:
              <b>    --help</b>  Print help information.
        "#]],
    );
}

#[test]
fn user_defined_help_subcommand() {
    ///
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate", no_repository, no_license)]
    enum MyCmd {
        Status,
        Help,
    }

    // The user-defined `help` subcommand takes precedence over the generated one.
    assert_eq!(MyCmd::from_iter(["my-cmd", "help"]), MyCmd::Help);
    assert_eq!(MyCmd::DESC.subcommands().len(), 2);

    check_err::<MyCmd>(
        ["my-cmd", "--help"],
        expect![[r#"
            <b>my-cmd</b> [--help] <b>status</b>|<b>help</b>

            <b>OPTIONS</b>:
              <b>    --help</b>  Print help information.

            <b>SUBCOMMANDS</b>:
              <b>status</b>
              <b>help</b>
        "#]],
    );
}

#[test]
fn custom_named_help_subcommand() {
    ///
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate", no_repository, no_license)]
    enum MyCmd {
        Status,
        #[larpa(name = "help")]
        Other,
    }

    assert_eq!(MyCmd::from_iter(["my-cmd", "help"]), MyCmd::Other);
    assert_eq!(MyCmd::DESC.subcommands().len(), 2);
}

#[test]
fn help_opt_out() {
    ///
    #[derive(Command)]
    #[larpa(crate = "crate", no_repository, no_license, no_generate_help)]
    enum Git {
        Status,
        Push,
        Pull,
    }

    // `no_generate_help` opts out both the parent and subcommand.
    check_err::<Git>(
        ["git", "--help"],
        expect![[r#"
            <red>error</red>: unexpected argument `<yellow><i>--help</i></yellow>`

            <b>usage</b>: <b>git</b> <b>status</b>|<b>push</b>|<b>pull</b>
        "#]],
    );
    check_err::<Git>(
        ["git", "status", "--help"],
        expect![[r#"
            <red>error</red>: unexpected argument `<yellow><i>--help</i></yellow>`

            <b>usage</b>: <b>git status</b>
        "#]],
    );

    // The generated `help` subcommand is opted out as well.
    check_err::<Git>(
        ["git", "help"],
        expect![[r#"
            <red>error</red>: unknown subcommand `<yellow><i>help</i></yellow>`

            <b>usage</b>: <b>git</b> <u><b>status</b></u>|<u><b>push</b></u>|<u><b>pull</b></u>
        "#]],
    );
}
