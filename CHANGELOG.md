# Changelog

## Unreleased

### Bug Fixes

- `#[derive(Command)]` now generates a working `--help` flag for `enum`s with subcommands,
  instead of only for the individual subcommands.
- `#[larpa(default = "…")]` now converts the default string the same way argument values from the
  command-line are converted instead of always using `FromStr`.

### Breaking Changes

- The argument and subcommand accessors of `CommandDesc` and `SubcommandDesc` now return iterators instead of slices.
- Argument value types now have to implement `fmt::Display` instead of `Into<Box<dyn Error>>`.

### Performance

- `#[derive(Command)]` now emits typed slots and calls a shared, `CommandDesc`-driven parser
  instead of generating a parse loop for every command and subcommand. This substantially reduces
  the amount of generated code for commands with many subcommands.

## v0.1.1

Fix a small bug in the crate documentation.

## v0.1.0

Initial release.
