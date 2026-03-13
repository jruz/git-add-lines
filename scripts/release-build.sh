#!/usr/bin/env bash
set -euo pipefail

OS=$1
ARCH=$2
TARGET="${ARCH}-${OS}"

rustup target add "$TARGET"
cargo zigbuild --release --target "$TARGET"
cp "target/${TARGET}/release/git-add-lines" "git-add-lines-${OS}-${ARCH}"
