use std::{fmt::Display, str::FromStr};

use crate::Command;

#[test]
fn generic_struct() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    struct MyCmd<T = f32>
    where
        T: FromStr,
        T::Err: Display,
    {
        #[larpa(default = "123")]
        value: T,
    }

    assert_eq!(MyCmd::from_iter(["my-cmd"]), MyCmd { value: 123.0 });
    assert_eq!(MyCmd::<u8>::from_iter(["my-cmd"]), MyCmd { value: 123 });
    assert_eq!(
        MyCmd::<u8>::from_iter(["my-cmd", "42"]),
        MyCmd { value: 42 },
    );
    assert_eq!(
        MyCmd::<String>::from_iter(["my-cmd", "hello"]),
        MyCmd {
            value: "hello".into(),
        },
    );
}

#[test]
fn generic_wrapped_args() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    struct MyCmd<T, U = T>
    where
        T: FromStr,
        T::Err: Display,
        U: FromStr,
        U::Err: Display,
    {
        #[larpa(name = "-o")]
        optional: Option<T>,

        #[larpa(name = "-v")]
        many: Vec<U>,
    }

    assert_eq!(
        MyCmd::<u8>::from_iter(["my-cmd", "-o", "1", "-v", "2", "-v", "3"]),
        MyCmd {
            optional: Some(1),
            many: vec![2, 3]
        }
    );
    assert_eq!(
        MyCmd::<i32, f32>::from_iter(["my-cmd"]),
        MyCmd {
            optional: None,
            many: vec![]
        },
    );
    assert_eq!(
        MyCmd::<bool, f32>::from_iter(["my-cmd", "-o", "false", "-v", "2", "-v", "2.5"]),
        MyCmd {
            optional: Some(false),
            many: vec![2.0, 2.5],
        },
    );
}

#[test]
fn generic_enum() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum MyCmd<T>
    where
        T: FromStr,
        T::Err: Display,
    {
        /// Set a value.
        Set { value: T },

        /// Reset everything.
        Reset,
    }

    assert_eq!(
        MyCmd::<u8>::from_iter(["my-cmd", "set", "7"]),
        MyCmd::Set { value: 7 }
    );
    assert_eq!(MyCmd::<u8>::from_iter(["my-cmd", "reset"]), MyCmd::Reset);

    assert_eq!(MyCmd::<u8>::DESC.subcommands().len(), 3);
}

#[test]
fn generic_wrapped_subcommand() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    struct Inner<T>
    where
        T: FromStr,
        T::Err: Display,
    {
        value: T,
    }

    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    enum Outer<T>
    where
        T: FromStr,
        T::Err: Display,
    {
        Inner(Inner<T>),
    }

    assert_eq!(
        Outer::<u8>::from_iter(["my-cmd", "inner", "3"]),
        Outer::Inner(Inner { value: 3 })
    );
}

#[test]
fn const_generic() {
    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    struct MyCmd<const N: usize = 3> {
        #[larpa(flag, name = "-f")]
        force: bool,
    }

    assert_eq!(
        MyCmd::<7>::from_iter(["my-cmd", "-f"]),
        MyCmd::<7> { force: true }
    );
}

#[test]
fn lifetime_generic() {
    fn parse(_s: &str) -> Result<&'static str, std::convert::Infallible> {
        Ok("parsed")
    }

    #[derive(Debug, PartialEq, Command)]
    #[larpa(crate = "crate")]
    struct MyCmd<'a> {
        #[larpa(parse_fn = "parse")]
        value: &'a str,
    }

    assert_eq!(
        MyCmd::from_iter(["my-cmd", "whatever"]),
        MyCmd { value: "parsed" }
    );
}
