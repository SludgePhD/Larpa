# Changelog

## Unreleased

### Breaking Changes

- Argument value types now have to implement `fmt::Display` instead of `Into<Box<dyn Error>>`.

### Performance

- `#[derive(Command)]` now emits typed slots and calls a shared, `CommandDesc`-driven parser
  instead of generating a parse loop for every command and subcommand. This substantially reduces
  the amount of generated code for commands with many subcommands.

## v0.1.1

Fix a small bug in the crate documentation.

## v0.1.0

Initial release.
