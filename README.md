# git-add-lines

Stage specific lines from modified files, independent of hunk boundaries.

## Installation

```bash
cargo install --path .
```

## Usage

```bash
git-add-lines [--dry-run] <file> <lines>...
```

Use `--dry-run` to preview the patch without staging.

### Example

Stage lines 10, 15, and 20 from `src/main.rs`:

```bash
git-add-lines src/main.rs 10 15 20
```

Output:

```
Staged 3 line(s) from src/main.rs
  +10: use std::collections::HashSet;
  +15: use crate::error::Result;
  -20: fn old_function() {
```

## How It Works

`git-add-lines` extracts the diff for a file, filters it to include only the specified line numbers, and stages the result using `git apply --cached`.

Line numbers are 1-indexed and correspond to the current state of the file (the "new" side of the diff).

## License

[0BSD](LICENSE)
