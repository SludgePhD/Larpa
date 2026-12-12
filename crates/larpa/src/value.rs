/*

Argument value parsing. We try these in order, using autoref specialization:

ArgValue        (covers larpa's built-in types)
TryFrom<&OsStr> (covers lossless conversion to `PathBuf`/`OsString`)
TryFrom<&str>   (covers `Box<str>`, `(A)Rc<str>`, `Vec<u8>`(?))
FromStr

All user error types must implement `Display`.

*/

use std::{ffi::OsStr, fmt, marker::PhantomData, str::FromStr};

use crate::private::Context;

pub type ValueError = String;

pub trait ArgValue: Sized {
    const CHOICES: &[&str] = &[];
    type Error: fmt::Display;
    fn parse(s: &OsStr, cx: &mut Context) -> Result<Self, Self::Error>;
}

pub struct Converter<T> {
    _p: PhantomData<T>,
}

impl<T> Converter<T> {
    #[inline]
    pub fn new() -> Self {
        Self { _p: PhantomData }
    }
}

impl<T> Copy for Converter<T> {}
impl<T> Clone for Converter<T> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Default for Converter<T> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

pub trait ViaArgValue<T> {
    fn convert(self, s: &OsStr, cx: &mut Context) -> Result<T, ValueError>;
}
pub trait ViaTryFromOsStr<T> {
    fn convert(self, s: &OsStr, cx: &mut Context) -> Result<T, ValueError>;
}
pub trait ViaTryFromStr<T> {
    fn convert(self, s: &OsStr, cx: &mut Context) -> Result<T, ValueError>;
}
pub trait ViaFromStr<T> {
    fn convert(self, s: &OsStr, cx: &mut Context) -> Result<T, ValueError>;
}

/// A helper for retrieving a type's `ArgValue::CHOICES`, or an empty slice if it does not
/// implement `ArgValue`.
pub trait ViaArgValueChoices {
    fn choices(self) -> &'static [&'static str];
}

// ArgValue
impl<T> ViaArgValue<T> for &&&&Converter<T>
where
    T: ArgValue<Error: fmt::Display>,
{
    fn convert(self, s: &OsStr, cx: &mut Context) -> Result<T, ValueError> {
        hit!(via_arg_value);
        T::parse(s, cx).map_err(|e| e.to_string())
    }
}

impl<T: ArgValue> ViaArgValueChoices for &&&&Converter<T> {
    #[inline]
    fn choices(self) -> &'static [&'static str] {
        T::CHOICES
    }
}

impl<T> ViaArgValueChoices for &Converter<T> {
    #[inline]
    fn choices(self) -> &'static [&'static str] {
        &[]
    }
}

// TryFrom<&OsStr>
impl<T> ViaTryFromOsStr<T> for &&&Converter<T>
where
    T: for<'a> TryFrom<&'a OsStr, Error: fmt::Display>,
{
    fn convert(self, s: &OsStr, _cx: &mut Context) -> Result<T, ValueError> {
        hit!(via_try_from_osstr);
        T::try_from(s).map_err(|e| e.to_string())
    }
}

// TryFrom<&str>
impl<T> ViaTryFromStr<T> for &&Converter<T>
where
    T: for<'a> TryFrom<&'a str, Error: fmt::Display>,
{
    fn convert(self, s: &OsStr, _cx: &mut Context) -> Result<T, ValueError> {
        hit!(via_try_from_str);
        let s = str::from_utf8(s.as_encoded_bytes()).map_err(|e| e.to_string())?;
        T::try_from(s).map_err(|e| e.to_string())
    }
}

// FromStr
impl<T> ViaFromStr<T> for &Converter<T>
where
    T: FromStr<Err: fmt::Display>,
{
    fn convert(self, s: &OsStr, _cx: &mut Context) -> Result<T, ValueError> {
        hit!(via_from_str);
        let s = str::from_utf8(s.as_encoded_bytes()).map_err(|e| e.to_string())?;
        T::from_str(s).map_err(|e| e.to_string())
    }
}

/// Converts an argument value using a user-provided parse function.
///
/// Used by [`#[larpa(parse_fn = "…")]`][parse_fn], which overrides the regular
/// [`Converter`]-based value conversion (including for default values).
///
/// [parse_fn]: crate::private::attrs::field::parse_fn
#[inline]
pub fn parse_with<T, E>(s: &OsStr, parse: fn(&str) -> Result<T, E>) -> Result<T, ValueError>
where
    E: fmt::Display,
{
    let s = str::from_utf8(s.as_encoded_bytes()).map_err(|e| e.to_string())?;
    parse(s).map_err(|e| e.to_string())
}

impl<T> Converter<T> {
    // This fallback method exists for diagnostic purposes only. It is called when none of the
    // specialization traits above apply, and uses `#[on_unimplemented]` to provide better diagnostics.
    pub fn convert(self, _: &OsStr, _: &mut Context) -> Result<T, ValueError>
    where
        T: NoArgValue,
    {
        unimplemented!()
    }
}

#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be used as an argument value",
    note = "argument value types must implement `TryFrom<&OsStr>`, `TryFrom<&str>`, or `FromStr` \
        (and the error type must implement `Display`)"
)]
pub trait NoArgValue {}

#[cfg(test)]
mod tests {
    use std::{ffi::OsString, path::PathBuf};

    use cov_mark::check;

    use crate::types::Color;

    use super::*;

    macro_rules! convert {
        ($s:expr => $ty:ty) => {{
            let mut cx = Context::dummy();
            (&&&&Converter::<$ty>::new()).convert(OsStr::new($s), &mut cx)
        }};
    }
    macro_rules! choices {
        ($ty:ty) => {{ (&&&&Converter::<$ty>::new()).choices() }};
    }

    #[derive(Debug, PartialEq, Eq)]
    struct ArgVal;
    impl ArgValue for ArgVal {
        type Error = String;
        fn parse(_s: &OsStr, _cx: &mut Context) -> Result<Self, Self::Error> {
            Ok(ArgVal)
        }
    }

    #[test]
    fn smoke() {
        {
            check!(via_arg_value);
            assert_eq!(convert!("123" => ArgVal).unwrap(), ArgVal);
        }

        {
            check!(via_try_from_osstr);
            assert_eq!(convert!("123" => OsString).unwrap(), OsString::from("123"));
        }

        {
            check!(via_try_from_osstr);
            assert_eq!(convert!("123" => PathBuf).unwrap(), PathBuf::from("123"));
        }

        {
            check!(via_try_from_str);
            assert_eq!(convert!("123" => String).unwrap(), String::from("123"));
        }
        {
            // This one's a bit questionable, but `Vec<u8>` implements `From<&str>`.
            check!(via_try_from_str);
            assert_eq!(convert!("123" => Vec<u8>).unwrap(), b"123".to_vec());
        }

        {
            check!(via_from_str);
            assert_eq!(convert!("123" => u8).unwrap(), 123);
        }
    }

    #[test]
    fn fetch_choices() {
        assert_eq!(choices!(&str), &[] as &[&str]);
        assert_eq!(choices!(String), &[] as &[&str]);
        assert_eq!(choices!(Color), &["never", "auto", "always"]);
    }
}
