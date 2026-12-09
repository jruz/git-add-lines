# git-add-lines

Stage specific lines from modified files, independent of hunk boundaries.

## Installation

Download the binary for your platform from [the latest release](https://github.com/jruz/git-add-lines/releases/latest):

| Platform            | Download                                                                                                            |
| ------------------- | ------------------------------------------------------------------------------------------------------------------- |
| Linux x86_64        | [Download](https://github.com/jruz/git-add-lines/releases/latest/download/git-add-lines-unknown-linux-musl-x86_64)  |
| Linux ARM64         | [Download](https://github.com/jruz/git-add-lines/releases/latest/download/git-add-lines-unknown-linux-musl-aarch64) |
| macOS Intel         | [Download](https://github.com/jruz/git-add-lines/releases/latest/download/git-add-lines-apple-darwin-x86_64)        |
| macOS Apple Silicon | [Download](https://github.com/jruz/git-add-lines/releases/latest/download/git-add-lines-apple-darwin-aarch64)       |

Install with Nix:

```bash
nix profile add github:jruz/git-add-lines
```

Build from source:

```bash
nix build github:jruz/git-add-lines#source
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

## Development

- `just run`
- `just check`
- `just test`
- `just install`

## Release

`just release bump <patch|minor|major>` starts a Woodpecker release that builds all targets and publishes them to GitHub.

## License

Licensed under the [EUPL](LICENSE).
