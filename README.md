# git-add-lines

Stage specific lines from modified files, independent of hunk boundaries.

## Installation

```bash
cargo install --path .
```

## Usage

```bash
git-add-lines <file>            # Show numbered diff
git-add-lines <file> <lines>... # Stage specific diff lines or inclusive ranges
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

### Ranges

```bash
git-add-lines src/main.rs 2-5
git-add-lines src/main.rs 2-5 8 12-15
```

- Ranges include both endpoints.
- Context lines inside ranges are skipped.
- Overlapping selections are staged once.
- Invalid selections fail without staging anything.
- Explicit line numbers must refer to changed lines.
- Selections containing no changed lines fail.

## How It Works

`git-add-lines` extracts the diff for a file, filters it to include only the selected diff lines, and stages the result using `git apply --cached`.

Line numbers are 1-indexed positions within the diff body. Only changed lines (additions and deletions) can be staged.

## Release Builds

`just release-build-all` builds all targets in `scripts/release-build.nu` using rootless Podman. Intel macOS is included.

`just release-build x86_64-unknown-linux-musl` builds only the specified target.

Linux release binaries use static musl linking to avoid depending on the host's glibc version.

Toolchains and build caches persist in named volumes derived from the Git origin repository name. Target caches are isolated by compiler and container image. CI uses the same build recipe in `.woodpecker/release.yml`.

## License

[0BSD](LICENSE)
