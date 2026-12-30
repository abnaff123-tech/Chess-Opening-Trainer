#!/usr/bin/env bash
# Builds Stockfish from C++ source, then the app, and collects both in dist/.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
engine="$root/bin/stockfish"

fail() { echo "$1" >&2; exit 1; }
need() { command -v "$1" >/dev/null || fail "$1 was not found. See README.md, Build on Linux."; }

[ "$(uname -m)" = x86_64 ] || fail "This script supports x86-64 only."
need cargo

if [ ! -x "$engine" ]; then
    for tool in git make g++ curl hexdump; do need "$tool"; done
    source="$root/third_party/Stockfish"
    [ -d "$source" ] || git clone --branch sf_19 --depth 1 https://github.com/official-stockfish/Stockfish "$source"
    jobs="$(nproc)"
    (
        cd "$source/src"
        if ! make -j"$jobs" profile-build ARCH=x86-64-universal; then
            echo "Profile-guided build failed. Trying a plain build."
            make clean
            make -j"$jobs" build ARCH=x86-64-universal
        fi
    )
    mkdir -p "$root/bin"
    cp "$source/src/stockfish" "$engine"
fi

# An engine built without its neural network starts but cannot search.
if ! "$engine" bench 16 1 4 >/dev/null 2>&1; then
    rm -f "$engine"
    fail "The engine cannot search. Delete third_party/Stockfish and run this script again."
fi

cd "$root"
cargo build --release
mkdir -p dist
cp "${CARGO_TARGET_DIR:-target}/release/chess_opening_trainer" "$engine" LICENSE README.md dist/
echo "Done. Start $root/dist/chess_opening_trainer"
