use std::str::FromStr;

#[derive(Debug, PartialEq)]
pub struct ArgNames {
    short: Option<char>,
    long: Option<String>,
}

impl ArgNames {
    pub fn new(
        short: impl Into<Option<char>>,
        long: impl Into<Option<String>>,
    ) -> Result<Self, String> {
        let short = short.into();
        let long = long.into();
        if short.is_none() && long.is_none() {
            return Err("either a short or a long argument name (or both) must be provided".into());
        }

        Ok(Self { short, long })
    }

    pub fn short(&self) -> Option<char> {
        self.short
    }

    pub fn long(&self) -> Option<&str> {
        self.long.as_deref()
    }
}

/// One of the entries in a `name = […]` array.
pub enum ArgName {
    Short(char),
    Long(String),
}

impl FromStr for ArgName {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Some(long) = s.strip_prefix("--") {
            if long.is_empty() {
                return Err("`--` is not allowed as an argument name".into());
            }
            if long.contains('=') {
                return Err("long argument names must not contain `=`".into());
            }
            if long.contains(char::is_whitespace) {
                return Err("long argument names must not contain whitespace".into());
            }
            Ok(Self::Long(long.into()))
        } else if let Some(short) = s.strip_prefix('-') {
            if short.chars().count() != 1 {
                return Err("short argument name must consist of a single character".into());
            }
            let ch = short.chars().next().unwrap();
            if ch.is_whitespace() {
                return Err("short argument name must not be a whitespace character".into());
            }
            Ok(Self::Short(ch))
        } else {
            Err("invalid argument name (format: `-s` or `--long`)".into())
        }
    }
}
