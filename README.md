# git-add-lines

Stage specific lines from modified files, independent of hunk boundaries.

## Installation

```bash
cargo install --path .
```

## Usage

```bash
git-add-lines <file>            # Show numbered diff
git-add-lines <file> <lines>... # Stage specific diff lines
git-add-lines --dry-run <file> <lines>...  # Preview patch without staging
```

### Example

View the numbered diff to see which lines can be staged:

```bash
git-add-lines src/main.rs
```

```
   @@ -1,3 +1,3 @@
    line 1
2  -line 2
3  +line 2 modified
    line 3
```

Stage lines 2 and 3 (the deletion and addition):

```bash
git-add-lines src/main.rs 2 3
```

```
Staged 2 line(s) from src/main.rs
  -2: line 2
  +3: line 2 modified
```

## How It Works

`git-add-lines` extracts the diff for a file, filters it to include only the selected diff lines, and stages the result using `git apply --cached`.

Line numbers are 1-indexed positions within the diff body. Only changed lines (additions and deletions) can be staged.

## License

[0BSD](LICENSE)
