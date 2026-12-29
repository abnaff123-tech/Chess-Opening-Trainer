# Chess Opening Trainer

A native Rust desktop app (egui) that drives the C++ Stockfish 19 engine over UCI.

## Build on Windows 10 (PowerShell)

1. Install the tools once. `winget` comes with "App Installer" from the Microsoft Store.

   ```powershell
   winget install Git.Git
   winget install MSYS2.MSYS2
   winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
   winget install Rustlang.Rustup
   ```

2. Close PowerShell, open it again, and go to the project folder.
3. Build:

   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1
   ```

The first run downloads Stockfish and its network (about 100 MB) and compiles both
programs, so expect it to take a while. The result is in `dist\`. Keep
`stockfish.exe` next to the app.

The Windows script has not been run on Windows. If it stops, the last lines of its
output show which step failed.

## Build on Linux

```bash
git clone --branch sf_19 --depth 1 https://github.com/official-stockfish/Stockfish third_party/Stockfish
make -C third_party/Stockfish/src -j profile-build ARCH=x86-64-universal
mkdir -p bin && cp third_party/Stockfish/src/stockfish bin/
cargo run --release
```

With GCC older than 15, install `hexdump` (package `bsdextrautils`) first. Without
it the build succeeds but the engine has no network. Check with `bin/stockfish bench 16 1 4`.

## Your repertoire

`assets/openings.json` holds **20 sample lines** across the 16 openings, not the
original 168. Replace it with your own `DATA` export and rebuild:

```json
[{ "name": "Caro-Kann", "color": "black", "lines": [
  { "group": "Advance", "name": "My line",
    "moves": "e4{Claims the centre.} c6 d4 d5 e5 Bf5" } ] }]
```

Run `cargo test` afterwards: it reports illegal moves by opening and line.
If you change the number of openings, update the count in that test
(`src/training/mod.rs`).

## Tests

```
cargo test
cargo test --release -- --ignored --test-threads=1
```

The second command needs `bin/stockfish`, and one test needs internet access.

## Differences from the design document

- Sample repertoire (see above).
- The opening book is built at start-up from the lichess-org/chess-openings list
  (`assets/book.tsv`, CC0), not from `window.BOOK`, so some Book labels may differ.
- Themes change colours only: no custom fonts, wallpapers or animations.
- Learn mode shows the current line and its branches, not a full tree diagram.
- `anyhow` is not used. TLS uses `ring`, which avoids needing CMake and NASM.
- The review math has not been compared with `review_math.js`, which was not supplied.

## Saved data

`%APPDATA%\ChessOpeningTrainer\data\save.json`. The Lichess token is kept in
Windows Credential Manager.

## Licences

The app is GPL-3.0-or-later (`LICENSE`). Stockfish is GPLv3: if you share the
program, include this licence and offer the matching Stockfish source.
The Cburnett pieces (`assets/pieces`) are GPLv2+.
