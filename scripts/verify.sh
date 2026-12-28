#!/usr/bin/env bash
# Automated checks. Needs Rust and Node.js. These do NOT cover the interface: see docs/ACCEPTANCE.md.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -d node_modules/chess.js ] || npm install --no-save --no-package-lock chess.js@0.10.3
node scripts/check_parity.js
(cd native && cargo test --release --quiet)
# Building the example needs the Tauri prerequisites and the engine file (docs/BUILDING.md).
(cd src-tauri && cargo build --release --quiet --example classify)
CHESSJS="$PWD/node_modules/chess.js" N="${N:-100}" node test/compare_review.js reference/review_math.js
echo "ALL AUTOMATED CHECKS PASSED"
