use std::{env, fs, path::Path};

use crate::desc::{CommandDesc, DiscoveredSubcommand};

/// The default subcommand discovery method, used by `#[larpa(discover)]`.
pub fn discover_subcommands(desc: &CommandDesc) -> Vec<DiscoveredSubcommand> {
    let Some(path) = env::var_os("PATH") else {
        return Vec::new();
    };

    discover_subcommands_with_path(desc, path.as_ref())
}

fn discover_subcommands_with_path(desc: &CommandDesc, path: &Path) -> Vec<DiscoveredSubcommand> {
    // Avoid `format!` here to reduce binary size overhead.
    let mut start = desc.canonical_name().to_string();
    start.push_str("-");

    // Not using a `BTreeMap` here due to code size impact.
    let mut out: Vec<DiscoveredSubcommand> = Vec::new();
    for dir in env::split_paths(&path) {
        let Ok(iter) = fs::read_dir(dir) else {
            continue;
        };
        for res in iter {
            let Ok(entry) = res else {
                continue;
            };

            let path = entry.path();
            let Ok(real_path) = path.canonicalize() else {
                continue;
            };
            let Ok(meta) = fs::metadata(&real_path) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            // (note that we don't test for executability, since that's non-trivial and also
            // unnecessary, since dirs in `$PATH` usually exclusively contain executable files)

            let Some(name) = path.file_prefix() else {
                continue;
            };
            // Convert to `&str` since `OsStr` has no `strip_prefix`.
            // This means that non-UTF-8 subcommand names will be skipped on Unix
            // (not that that matters much).
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some(subcmd) = name.strip_prefix(&start) else {
                continue;
            };
            if subcmd.is_empty() {
                // `git-` is invalid
                continue;
            }

            // Don't add external subcommands that shadow built-in subcommands, since the built-in
            // ones take precedence.
            if desc
                .subcommands()
                .iter()
                .any(|sc| sc.canonical_name() == subcmd)
            {
                continue;
            }

            let subcmd = DiscoveredSubcommand::new(subcmd).with_path(real_path);
            match out.binary_search_by_key(&subcmd.name(), |a| a.name()) {
                Ok(_) => {}
                Err(i) => out.insert(i, subcmd),
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use std::{
        env,
        ffi::{OsStr, OsString},
    };

    use crate::Command;

    use super::*;

    #[derive(Command)]
    #[larpa(crate = "crate", name = "cmd")] // `cmd-` subcommands
    #[allow(dead_code)]
    enum TestCmd {
        Builtin,
        #[larpa(fallback, discover)]
        Other(Vec<OsString>),
    }

    #[test]
    fn discovery_fixtures() {
        let subcommand_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/private/discovery-fixtures")
            .canonicalize()
            .unwrap();
        assert!(subcommand_dir.exists());

        let subcommands = discover_subcommands_with_path(&TestCmd::DESC, &subcommand_dir);

        let expected = &[
            ("symlink", subcommand_dir.join("cmd-valid")),
            ("valid", subcommand_dir.join("cmd-valid")),
            ("valid2", subcommand_dir.join("cmd-valid2.pl")),
        ];

        assert_eq!(subcommands.len(), expected.len(), "{subcommands:?}");
        for ((expected_name, expected_path), actual) in expected.iter().zip(subcommands.iter()) {
            assert_eq!(actual.description(), None);
            assert_eq!(actual.name(), OsStr::new(expected_name));
            assert_eq!(actual.path(), Some(expected_path.as_path()));
        }
    }
}
