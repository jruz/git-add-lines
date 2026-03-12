# git-add-lines

Rust CLI tool for staging specific lines from git diffs.

## Build & Test

```bash
cargo build
cargo test
cargo clippy
```

## Architecture

- `src/main.rs` - CLI entry point using clap, orchestrates git diff and apply
- `src/error.rs` - Custom error types using thiserror
- `src/patch.rs` - Patch parsing and transformation logic

## How It Works

1. Runs `git diff` on the specified file
2. Parses the diff into hunks and lines
3. Maps user-provided line numbers (1-indexed) to patch indices
4. Transforms the patch to include only selected lines
5. Pipes the transformed patch to `git apply --cached`
