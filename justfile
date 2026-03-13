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

build-linux:
    rustup target add x86_64-unknown-linux-gnu
    rustup target add aarch64-unknown-linux-gnu
    cargo zigbuild --release --target x86_64-unknown-linux-gnu
    cargo zigbuild --release --target aarch64-unknown-linux-gnu
    cp target/x86_64-unknown-linux-gnu/release/git-lines \
        git-lines-linux-x86_64
    cp target/aarch64-unknown-linux-gnu/release/git-lines \
        git-lines-linux-arm64

build-macos:
    rustup target add x86_64-apple-darwin
    rustup target add aarch64-apple-darwin
    cargo zigbuild --release --target x86_64-apple-darwin
    cargo zigbuild --release --target aarch64-apple-darwin
    cp target/x86_64-apple-darwin/release/git-lines \
        git-lines-macos-x86_64
    cp target/aarch64-apple-darwin/release/git-lines \
        git-lines-macos-arm64

release-upload TAG:
    bun scripts/release-upload.ts {{ TAG }}

release-delete TAG:
    bun scripts/release-delete.ts {{ TAG }}
