install:
    cargo install --path . --force

rust-build:
    cargo build --all-targets

rust-cargo-check:
    cargo check --all-targets

rust-clippy *ARGS='':
    cargo clippy --all-targets {{ARGS}}

rust-clippy-fix *ARGS='':
    cargo clippy --fix --all-targets --allow-dirty {{ARGS}}

rust-fmt *FILES='':
    cargo fmt --all -- --check {{FILES}}

rust-fmt-fix:
    cargo fmt --all

rust-lint:
    just rust-fmt
    just rust-clippy

rust-fix:
    just rust-fmt-fix
    just rust-clippy-fix

rust-outdated:
    cargo outdated

rust-test *FILTER='':
    cargo nextest run --no-tests=pass {{FILTER}}

rust-upgrade:
    cargo upgrade --incompatible
    cargo update

toml-fmt:
    taplo format --check *.toml

toml-fmt-fix:
    taplo format *.toml

ci-lint:
    woodpecker-cli lint .woodpecker/

lint:
    just rust-lint
    just ci-lint

fmt:
    just rust-fmt
    just toml-fmt

fix:
    just rust-fix
    just toml-fmt-fix

test:
    just rust-test

check:
    just fix
    just lint
    just fmt
    just test

release-build-linux:
    scripts/release-build.sh unknown-linux-gnu x86_64
    scripts/release-build.sh unknown-linux-gnu aarch64

release-build-macos:
    scripts/release-build.sh apple-darwin x86_64
    scripts/release-build.sh apple-darwin aarch64

release-upload TAG:
    bun scripts/release-upload.ts {{ TAG }}

release-delete TAG:
    bun scripts/release-delete.ts {{ TAG }}
