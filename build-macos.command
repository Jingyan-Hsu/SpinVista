#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ "$(uname -s)" != Darwin || "$(uname -m)" != arm64 ]]; then
    echo "Build on an Apple silicon Mac in a native Terminal session." >&2
    exit 1
fi
export MACOSX_DEPLOYMENT_TARGET=14.0
export CARGO_TARGET_DIR="$PWD/target"
cargo test --locked --release --target aarch64-apple-darwin
cargo build --locked --release --target aarch64-apple-darwin
python3 macos/assemble.py
