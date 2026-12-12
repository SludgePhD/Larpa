use expect_test::expect;

use crate::{Command, tests::check_err, types::Color};

///
#[derive(Command, PartialEq, Debug)]
#[larpa(crate = "crate", no_repository, no_license)]
struct Choices {
    /// Output color
    #[larpa(name = "--color", default)]
    color: Color,

    /// Performance mode
    #[larpa(name = ["-m", "--mode"], default = "slow", choices = ["slow", "fast"])]
    mode: String,

    #[larpa(name = "-O", default = "0", choices = ["0", "1", "2", "3"])]
    opt_level: u8,

    #[larpa(choices = ["a", "b", "c"])]
    value: Option<char>,
}

#[test]
fn test_choices() {
    assert_eq!(
        Choices::from_iter(["my-cmd"]),
        Choices {
            color: Color::Auto,
            mode: "slow".into(),
            opt_level: 0,
            value: None,
        }
    );
    assert_eq!(
        Choices::from_iter(["my-cmd", "-O1"]),
        Choices {
            color: Color::Auto,
            mode: "slow".into(),
            opt_level: 1,
            value: None,
        }
    );
    assert_eq!(
        Choices::from_iter(["my-cmd", "b"]),
        Choices {
            color: Color::Auto,
            mode: "slow".into(),
            opt_level: 0,
            value: Some('b'),
        }
    );
    assert_eq!(
        Choices::from_iter(["my-cmd", "--color=always", "-mfast"]),
        Choices {
            color: Color::Always,
            mode: "fast".into(),
            opt_level: 0,
            value: None,
        }
    );
    assert!(
        Choices::try_from_iter(["my-cmd", "--mode=invalid"])
            .unwrap_err()
            .to_string()
            .contains("invalid value")
    );
}

#[test]
fn test_invalid_choice() {
    check_err::<Choices>(
        ["my-cmd", "--color=green"],
        expect![[r#"
            <red>error</red>: invalid value '<i><b>green</b></i>' for argument `<yellow><i>--color</i></yellow>` <faint>[choices: never, auto, always]</faint>

            <b>usage</b>: <b>my-cmd</b> [--help] [<u>--color=<COLOR></u>] [-m/--mode <MODE>] [-O <OPT_LEVEL>] [VALUE]
        "#]],
    );
    check_err::<Choices>(
        ["my-cmd", "--mode=medium"],
        expect![[r#"
            <red>error</red>: invalid value '<i><b>medium</b></i>' for argument `<yellow><i>-m/--mode</i></yellow>` <faint>[choices: slow, fast]</faint>

            <b>usage</b>: <b>my-cmd</b> [--help] [--color=<COLOR>] [<u>-m/--mode <MODE></u>] [-O <OPT_LEVEL>] [VALUE]
        "#]],
    );
    check_err::<Choices>(
        ["my-cmd", "d"],
        expect![[r#"
            <red>error</red>: invalid value '<i><b>d</b></i>' for argument `<yellow><i>VALUE</i></yellow>` <faint>[choices: a, b, c]</faint>

            <b>usage</b>: <b>my-cmd</b> [--help] [--color=<COLOR>] [-m/--mode <MODE>] [-O <OPT_LEVEL>] <u>[VALUE]</u>
        "#]],
    );

    // Overly long values should not be copied into the error
    check_err::<Choices>(
        ["my-cmd", &"d".repeat(1000)],
        expect![[r#"
            <red>error</red>: invalid value for argument `<yellow><i>VALUE</i></yellow>` <faint>[choices: a, b, c]</faint>

            <b>usage</b>: <b>my-cmd</b> [--help] [--color=<COLOR>] [-m/--mode <MODE>] [-O <OPT_LEVEL>] <u>[VALUE]</u>
        "#]],
    );

    check_err::<Choices>(
        ["my-cmd", "--help"],
        expect![[r#"
            <b>my-cmd</b> [--help] [--color=<COLOR>] [-m/--mode <MODE>] [-O <OPT_LEVEL>] [VALUE]

            <b>ARGUMENTS</b>:
              <b>VALUE</b>  <faint>[choices: a, b, c]</faint>

            <b>OPTIONS</b>:
              <b>    --color</b>=COLOR  Output color <faint>[choices: never, auto, always]</faint>
              <b>-m, --mode</b>=MODE    Performance mode <faint>[choices: slow, fast]</faint> <faint>[default: slow]</faint>
              <b>-O</b> OPT_LEVEL       <faint>[choices: 0, 1, 2, 3]</faint> <faint>[default: 0]</faint>
              <b>    --help</b>         Print help information.
        "#]],
    );
}

#[derive(Command, PartialEq, Debug)]
#[larpa(crate = "crate", no_generate_tests)]
struct NoTests {
    #[larpa(choices = ["0", "abc"])]
    choices: u8,
}

#[test]
fn no_tests() {
    assert_eq!(
        NoTests::from_iter(["no-tests", "0"]),
        NoTests { choices: 0 },
    );
    assert!(
        NoTests::try_from_iter(["no-tests", "abc"])
            .unwrap_err()
            .to_string()
            .contains("invalid digit")
    );
}

///
#[derive(Command, PartialEq, Debug)]
#[larpa(crate = "crate", no_repository, no_license)]
struct Override {
    #[larpa(choices = ["auto"])]
    color: Color,
}

#[test]
fn attribute_overrides_argvalue() {
    assert_eq!(
        Override::from_iter(["override", "auto"]),
        Override { color: Color::Auto }
    );
    check_err::<Override>(
        ["override", "always"],
        expect![[r#"
            <red>error</red>: invalid value '<i><b>always</b></i>' for argument `<yellow><i>COLOR</i></yellow>` <faint>[choices: auto]</faint>

            <b>usage</b>: <b>override</b> [--help] <u><b><COLOR></b></u>
        "#]],
    );
    check_err::<Override>(
        ["override", "--help"],
        expect![[r#"
            <b>override</b> [--help] <b><COLOR></b>

            <b>ARGUMENTS</b>:
              <b>COLOR</b>  <faint>[choices: auto]</faint>

            <b>OPTIONS</b>:
              <b>    --help</b>  Print help information.
        "#]],
    );
}
