install:
    sandbox cargo install --path . --force

check:
    just sandbox-check
    just nix-check
    just rust-check

test:
    just rust-test

run *ARGS='':
    just rust-run {{ARGS}}

watch:
    just rust-watch

fix:
    just nix-fix
    just rust-fix

# ---------------- RUST

rust-build:
    sandbox cargo build --all-targets

rust-cargo-check:
    sandbox cargo check --all-targets

rust-check:
    just rust-cargo-check
    just rust-fmt-check
    just rust-clippy-check
    just rust-test

rust-clippy-check *ARGS='':
    sandbox cargo clippy --all-targets {{ARGS}}

rust-clippy-fix *ARGS='':
    sandbox cargo clippy \
        --fix \
        --all-targets \
        --allow-dirty \
        {{ARGS}}

rust-fix:
    just rust-fmt-fix
    just rust-clippy-fix

rust-fmt-check:
    sandbox cargo fmt --all -- --check

rust-fmt-fix:
    sandbox cargo fmt --all

rust-outdated:
    sandbox cargo outdated

rust-test *FILTER='':
    sandbox cargo nextest run \
        --no-tests=pass \
        {{FILTER}}

rust-run *ARGS='':
    sandbox cargo run -- {{ARGS}}

rust-watch:
    sandbox cargo watch --exec run

rust-upgrade:
    sandbox cargo upgrade --incompatible
    sandbox cargo update

# ---------------- NIX

nix-check:
    nixfmt --check flake.nix
    statix check
    deadnix --fail

nix-fix:
    nixfmt flake.nix
    statix fix
    deadnix --edit

# ---------------- TOML

toml-fmt-check:
    taplo format --check *.toml

toml-fmt-fix:
    taplo format *.toml

# ---------------- SANDBOX

[positional-arguments]
sandbox-check *EXTRA_ALLOWED:
    just sandbox-isolation-check
    just sandbox-allowlist-check "$@"
    just sandbox-tmp-check
    just sandbox-args-check

sandbox-isolation-check:
    sandbox bun scripts/sandbox-isolation-check.ts

[positional-arguments]
sandbox-allowlist-check *EXTRA_ALLOWED:
    sandbox nu scripts/sandbox-isolation-check.nu "$@"

sandbox-tmp-check:
    nu scripts/sandbox-tmp-check.nu

sandbox-args-check:
    nu scripts/sandbox-args-check.nu

# ---------------- CI

ci-lint:
    woodpecker-cli lint .woodpecker/

# ---------------- RELEASE

release-build-linux:
    sandbox bash scripts/release-build.sh unknown-linux-gnu x86_64
    sandbox bash scripts/release-build.sh unknown-linux-gnu aarch64

release-build-macos:
    sandbox bash scripts/release-build.sh apple-darwin x86_64
    sandbox bash scripts/release-build.sh apple-darwin aarch64

release-upload TAG:
    sandbox bun scripts/release-upload.ts {{ TAG }}

release-delete TAG:
    sandbox bun scripts/release-delete.ts {{ TAG }}
