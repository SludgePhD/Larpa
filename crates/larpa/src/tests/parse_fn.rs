use std::num::ParseIntError;

use expect_test::expect;

use crate::{Command, tests::check_err};

fn parse_hex(s: &str) -> Result<u8, ParseIntError> {
    u8::from_str_radix(s, 16)
}

fn parse_upper(s: &str) -> Result<String, String> {
    if s.chars().all(|c| c.is_uppercase()) {
        Ok(s.to_owned())
    } else {
        Err("value must be uppercase".to_string())
    }
}

#[derive(Debug, PartialEq, Command)]
#[larpa(crate = "crate")]
struct MyCmd {
    #[larpa(name = ["-n", "--number"], parse_fn = "parse_hex")]
    number: Option<u8>,

    #[larpa(name = "--upper", parse_fn = "parse_upper")]
    upper: Option<String>,

    // `parse_fn` also applies to default values.
    #[larpa(name = "--defaulted", default = "ff", parse_fn = "parse_hex")]
    defaulted: u8,

    #[larpa(parse_fn = "parse_hex")]
    rest: Vec<u8>,
}

#[test]
fn custom_parser() {
    assert_eq!(
        MyCmd::from_iter(["my-cmd"]),
        MyCmd {
            number: None,
            upper: None,
            defaulted: 0xff,
            rest: vec![],
        }
    );

    assert_eq!(
        MyCmd::from_iter(["my-cmd", "-n", "1f", "--upper", "ABC", "1f"]),
        MyCmd {
            number: Some(0x1f),
            upper: Some("ABC".into()),
            defaulted: 0xff,
            rest: vec![0x1f],
        }
    );

    assert_eq!(
        MyCmd::from_iter(["my-cmd", "--number=ff"]),
        MyCmd {
            number: Some(0xff),
            upper: None,
            defaulted: 0xff,
            rest: vec![],
        }
    );

    // Values for the repeating positional also use the custom parser.
    assert_eq!(
        MyCmd::from_iter(["my-cmd", "1f", "ff"]),
        MyCmd {
            number: None,
            upper: None,
            defaulted: 0xff,
            rest: vec![0x1f, 0xff],
        }
    );

    check_err::<MyCmd>(
        ["my-cmd", "--upper", "abc"],
        expect![[r#"
            <red>error</red>: invalid value '<i><b>abc</b></i>' for argument `<yellow><i>--upper</i></yellow>`: value must be uppercase

            <b>usage</b>: <b>my-cmd</b> [--help] [-n/--number <NUMBER>] [<u>--upper=<UPPER></u>] [--defaulted=<DEFAULTED>] [REST]...
        "#]],
    );
    check_err::<MyCmd>(
        ["my-cmd", "zz"],
        expect![[r#"
            <red>error</red>: invalid value '<i><b>zz</b></i>' for argument `<yellow><i>REST</i></yellow>`: invalid digit found in string

            <b>usage</b>: <b>my-cmd</b> [--help] [-n/--number <NUMBER>] [--upper=<UPPER>] [--defaulted=<DEFAULTED>] <u>[REST]...</u>
        "#]],
    );
}
