use std::ffi::{OsStr, OsString};

use expect_test::expect;

use crate::{Command, tests::check_err, types::Color};

// Inner items cannot be tested, so we use module-level items here.

#[derive(Debug, PartialEq, Command)]
#[larpa(crate = "crate")]
struct CustomDefault {
    #[larpa(default = "5", name = "-i")]
    int: u8,
}

#[test]
fn custom_default() {
    assert_eq!(
        CustomDefault::from_iter(["my-cmd"]),
        CustomDefault { int: 5 }
    );
    assert_eq!(
        CustomDefault::from_iter(["my-cmd", "-i0"]),
        CustomDefault { int: 0 }
    );
    assert_eq!(
        CustomDefault::from_iter(["my-cmd", "-i", "123"]),
        CustomDefault { int: 123 }
    );
}

// We should not emit a unit test for this one.
#[derive(Debug, PartialEq, Command)]
#[larpa(crate = "crate", no_generate_tests)]
struct InvalidDefault {
    #[larpa(name = "-i", default = "invalid")]
    int: u8,
}

#[test]
fn invalid_custom_default() {
    // `InvalidDefault` has an invalid default value and disables generated tests.
    check_err::<InvalidDefault>(
        ["my-cmd"],
        expect![[r#"
            <red>error</red>: invalid value '<i><b>invalid</b></i>' for argument `<yellow><i>-i</i></yellow>`: invalid digit found in string

            <b>usage</b>: <b>my-cmd</b> [--help] [<u>-i <INT></u>]
        "#]],
    );
}

#[derive(Debug, PartialEq, Command)]
#[larpa(crate = "crate")]
struct ColorDefault {
    #[larpa(name = "--color", default = "always")]
    color: Color,

    required: u8,
}

#[test]
fn color_default_updates_context() {
    assert_eq!(
        ColorDefault::from_iter(["my-cmd", "--color=never", "0"]),
        ColorDefault {
            color: Color::Never,
            required: 0,
        }
    );

    // The default goes through the normal `ArgValue` conversion path, so the magic `Color` type
    // updates the context even when it only comes from a default.
    assert_eq!(
        ColorDefault::from_iter(["my-cmd", "0"]),
        ColorDefault {
            color: Color::Always,
            required: 0,
        }
    );

    // The default is converted lazily during finalization. A later failure (here: a missing
    // required argument) must still observe the color that came from the default.
    let err = ColorDefault::try_from_iter(["my-cmd"]).unwrap_err();
    assert_eq!(err.context.color(), Color::Always);
}

#[derive(Debug, PartialEq, Command)]
#[larpa(crate = "crate")]
struct FromOsStrDefault {
    #[larpa(name = "--path", default = "/tmp/example")]
    path: NotFromStr,
}

/// A custom type that goes through the `TryFrom<&OsStr>` path since it does not implement `FromStr`.
#[derive(Debug, PartialEq)]
struct NotFromStr(OsString);
impl From<&OsStr> for NotFromStr {
    fn from(s: &OsStr) -> Self {
        Self(s.into())
    }
}

#[test]
fn custom_default_without_from_str() {
    assert_eq!(
        FromOsStrDefault::from_iter(["my-cmd"]),
        FromOsStrDefault {
            path: NotFromStr(OsString::from("/tmp/example"))
        }
    );
    assert_eq!(
        FromOsStrDefault::from_iter(["my-cmd", "--path", "foo"]),
        FromOsStrDefault {
            path: NotFromStr(OsString::from("foo"))
        }
    );
}
