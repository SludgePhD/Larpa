use std::{cell::Cell, ffi::OsString, fmt};

use expect_test::expect;

use crate::{Command, Context, error::ErrorKind, tests::check_err, types::Verbosity};

fn validate_conflicts(_cx: &Context, cmd: MyCmd) -> Result<MyCmd, String> {
    if cmd.force && cmd.dry_run {
        Err("`--force` cannot be used together with `--dry-run`".into())
    } else {
        Ok(cmd)
    }
}

#[derive(Debug, PartialEq, Command)]
#[larpa(crate = "crate", validate = "validate_conflicts")]
struct MyCmd {
    #[larpa(flag, name = ["-f", "--force"])]
    force: bool,

    #[larpa(flag, name = ["-n", "--dry-run"])]
    dry_run: bool,
}

#[test]
fn validation_success() {
    assert_eq!(
        MyCmd::from_iter(["my-cmd"]),
        MyCmd {
            force: false,
            dry_run: false,
        },
    );
    assert_eq!(
        MyCmd::from_iter(["my-cmd", "--force"]),
        MyCmd {
            force: true,
            dry_run: false,
        },
    );
    assert_eq!(
        MyCmd::from_iter(["my-cmd", "--dry-run"]),
        MyCmd {
            force: false,
            dry_run: true,
        },
    );
}

#[test]
fn validation_error() {
    check_err::<MyCmd>(
        ["my-cmd", "--force", "--dry-run"],
        expect![[r#"
            <red>error</red>: `--force` cannot be used together with `--dry-run`

            <b>usage</b>: <b>my-cmd</b> [-fn] [--force] [--dry-run] [--help]
        "#]],
    );
}

#[test]
fn help_skips_validation() {
    let err = MyCmd::try_from_iter(["my-cmd", "--force", "--dry-run", "--help"]).unwrap_err();
    assert!(matches!(err.kind, ErrorKind::HelpRequested));
}

struct MyError;

impl fmt::Display for MyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("custom error type")
    }
}

fn validate_custom_error(_cx: &Context, cmd: CustomErrorCmd) -> Result<CustomErrorCmd, MyError> {
    if cmd.value > 10 {
        Err(MyError)
    } else {
        Ok(cmd)
    }
}

#[derive(Debug, PartialEq, Command)]
#[larpa(crate = "crate", validate = "validate_custom_error")]
struct CustomErrorCmd {
    value: u8,
}

#[test]
fn validation_accepts_arbitrary_display_error() {
    assert_eq!(
        CustomErrorCmd::from_iter(["my-cmd", "10"]),
        CustomErrorCmd { value: 10 }
    );
    check_err::<CustomErrorCmd>(
        ["my-cmd", "11"],
        expect![[r#"
            <red>error</red>: custom error type

            <b>usage</b>: <b>my-cmd</b> [--help] <b><VALUE></b>
        "#]],
    );
}

// `--debug` requires `--verbose`, which is checked through the `Context`.
fn validate_requires_verbose(cx: &Context, cmd: VerboseCmd) -> Result<VerboseCmd, String> {
    if cmd.debug && cx.verbosity() == 0 {
        Err("`--debug` requires `--verbose`".into())
    } else {
        Ok(cmd)
    }
}

#[derive(Debug, PartialEq, Command)]
#[larpa(crate = "crate", validate = "validate_requires_verbose")]
struct VerboseCmd {
    #[larpa(flag, name = ["-v", "--verbose"])]
    verbosity: Verbosity,

    #[larpa(flag, name = "--debug")]
    debug: bool,
}

#[test]
fn validation_receives_context() {
    let cmd = VerboseCmd::from_iter(["my-cmd", "--debug", "-v"]);
    assert_eq!(cmd.verbosity.get(), 1);
    assert!(cmd.debug);

    check_err::<VerboseCmd>(
        ["my-cmd", "--debug"],
        expect![[r#"
            <red>error</red>: `--debug` requires `--verbose`

            <b>usage</b>: <b>my-cmd</b> [-v] [--verbose] [--debug] [--help]
        "#]],
    );
}

thread_local! {
    static ENUM_VALIDATED: Cell<u32> = const { Cell::new(0) };
}

fn validate_enum(_cx: &Context, cmd: Subcommand) -> Result<Subcommand, &'static str> {
    match cmd {
        Subcommand::Print => Err("`print` cannot be used"),
        other => {
            ENUM_VALIDATED.update(|n| n + 1);
            Ok(other)
        }
    }
}

#[derive(Debug, PartialEq, Command)]
#[larpa(crate = "crate", validate = "validate_enum")]
enum Subcommand {
    Print,
    Copy,
}

#[derive(Debug, PartialEq, Command)]
#[larpa(crate = "crate")]
struct NestedCmd {
    #[larpa(subcommand)]
    subcommand: Subcommand,
}

#[test]
fn validation_on_enum() {
    assert_eq!(Subcommand::from_iter(["my-cmd", "copy"]), Subcommand::Copy);

    // Minor oddity: we will currently call enum validation functions twice.
    // Not a big deal, so it may or may not get fixed.
    assert_eq!(ENUM_VALIDATED.get(), 2);

    assert_eq!(
        NestedCmd::from_iter(["my-cmd", "copy"]),
        NestedCmd {
            subcommand: Subcommand::Copy
        }
    );

    check_err::<NestedCmd>(
        ["my-cmd", "print"],
        expect![[r#"
            <red>error</red>: `print` cannot be used

            <b>usage</b>: <b>my-cmd</b> [--help] <b>print</b>|<b>copy</b>|<b>help</b>
        "#]],
    );
}

fn validate_fallback(_cx: &Context, cmd: FallbackCmd) -> Result<FallbackCmd, String> {
    match &cmd {
        FallbackCmd::Other(args) if args.len() > 2 => Err("too many arguments".into()),
        _ => Ok(cmd),
    }
}

#[derive(Debug, PartialEq, Command)]
#[larpa(crate = "crate", validate = "validate_fallback")]
enum FallbackCmd {
    Known,
    #[larpa(fallback)]
    Other(Vec<OsString>),
}

#[test]
fn validation_on_fallback_variant() {
    assert_eq!(
        FallbackCmd::from_iter(["my-cmd", "known"]),
        FallbackCmd::Known
    );
    assert_eq!(
        FallbackCmd::from_iter(["my-cmd", "other"]),
        FallbackCmd::Other(vec!["other".into()])
    );

    check_err::<FallbackCmd>(
        ["my-cmd", "a", "b", "c"],
        expect![[r#"
            <red>error</red>: too many arguments

            <b>usage</b>: <b>my-cmd</b> [--help] <b>known</b>|<b>help</b>|<b>...</b>
        "#]],
    );
}
