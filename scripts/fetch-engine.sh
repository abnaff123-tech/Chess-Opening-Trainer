#!/usr/bin/env bash
# Downloads the official Stockfish 19 binary for this OS into src-tauri/engine.
set -euo pipefail
cd "$(dirname "$0")/.."
base=https://github.com/official-stockfish/Stockfish/releases/download/sf_19
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
mkdir -p src-tauri/engine
exe=stockfish
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) file=stockfish-linux-x86-64-universal.tar.gz ;;
  Linux-aarch64) file=stockfish-linux-arm64-universal.tar.gz ;;
  Darwin-*) file=stockfish-macos-universal.tar.gz ;;
  MINGW*|MSYS*) file=stockfish-windows-x86-64-universal.zip; exe=stockfish.exe ;;
  *) echo "Unsupported system" >&2; exit 1 ;;
esac
curl -fL "$base/$file" -o "$tmp/$file"
case "$file" in *.zip) unzip -q "$tmp/$file" -d "$tmp" ;; *) tar xzf "$tmp/$file" -C "$tmp" ;; esac
bin=$(find "$tmp" -type f -name 'stockfish-*-universal*' ! -name '*.gz' ! -name '*.zip' | head -1)
cp "$bin" "src-tauri/engine/$exe"
chmod +x "src-tauri/engine/$exe"
cp "$(find "$tmp" -name Copying.txt | head -1)" src-tauri/engine/
