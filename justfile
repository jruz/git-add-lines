install:
    sandbox cargo install \
        --path . \
        --locked \
        --force \
        --root target/install
    install \
        --mode=755 \
        target/install/bin/git-add-lines \
        "$HOME/.cargo/bin/git-add-lines"

check:
    just sandbox-check
    just nix-check
    just nu-check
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

# ---------------- NUSHELL

[working-directory: 'scripts']
nu-check:
    #!/usr/bin/env nu
    for file in (glob *.nu) {
        if not (nu-check --debug $file) {
            exit 1
        }
    }
    ^nu-lint --config ../nu-lint.toml

# ---------------- CI

ci-lint:
    woodpecker-cli lint .woodpecker/

# ---------------- RELEASE

release-build OS ARCH:
    nu scripts/release-build.nu {{ OS }} {{ ARCH }}

release-build-linux:
    just release-build unknown-linux-gnu x86_64
    just release-build unknown-linux-gnu aarch64

release-build-macos:
    just release-build apple-darwin x86_64
    just release-build apple-darwin aarch64

release-bump VERSION:
    nu scripts/release-bump.nu {{ VERSION }}

release-upload TAG:
    sandbox bun scripts/release-upload.ts {{ TAG }}

release-delete TAG:
    sandbox bun scripts/release-delete.ts {{ TAG }}
