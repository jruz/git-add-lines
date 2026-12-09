# git-add-lines

Rust CLI tool for staging specific lines from git diffs.

## Architecture

- `src/main.rs`: entrypoint, argument parsing, and command dispatch.
- `src/commands/add.rs`: default command that shows or stages diff lines.
- `src/commands/version.rs`: version metadata and the version command.
- `src/core/stage.rs`: orchestrates diff, selection, transform, and apply.
- `src/core/git.rs`: runs `git diff` and `git apply --cached`.
- `src/core/patch.rs`: patch parsing and transformation.
- `src/core/selection.rs`: line and range selection parsing.
- `src/utils/`: small generic helpers.
- `build.rs`: Git revision and build timestamp.
- `tests/commands/`: tests that run the binary, one file per command.

## Layers

- `main.rs` calls `commands` and `utils`.
- `commands` calls `core` and `utils`.
- `core` calls `libs` and `utils`.
- `just rust::architecture-check` enforces these rules.

## Development

- `just check` verifies formatting and lint rules.
- `just test` runs the test suite.
- `just tools::check` validates configuration.
- Run `slop-detector` after changes.

## Release

- `just release bump <patch|minor|major>` starts a Woodpecker release.
- `just release delete <tag>` deletes a published release and its tag.
