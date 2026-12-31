# Chess Opening Trainer

A native Rust desktop app (egui) that drives the C++ Stockfish 19 engine over UCI.

## Build on Windows 10 (PowerShell)

1. Install the tools once. `winget` comes with "App Installer" from the Microsoft Store.

   ```powershell
   winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
   winget install Rustlang.Rustup
   ```

2. Close PowerShell, open it again, and go to the project folder.
3. Build:

   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1
   ```

The first run downloads the official Stockfish 19 program (about 80 MB) and compiles
the app. The result is in `dist\`. Keep `stockfish.exe` next to the app.

If you use `cargo run` instead, fetch the engine once with
`scripts\get-stockfish.ps1`.

The Windows script has not been run on Windows. If it stops, the last lines of its
output show which step failed.

## Sounds

The app plays Lichess's standard move sounds. They are not included: each copy
downloads them into `sounds/` the first time it runs. Lichess does not publish them
under a free licence, so do not pack that folder into a release. Offline, the app is
silent until a later start.

## Release for Windows

```powershell
powershell -ExecutionPolicy Bypass -File scripts\make-release.ps1
```

This builds the app and writes a zip that users only need to unzip and run.

## Build on Linux

```bash
git clone --branch sf_19 --depth 1 https://github.com/official-stockfish/Stockfish third_party/Stockfish
make -C third_party/Stockfish/src -j profile-build ARCH=x86-64-universal
mkdir -p bin && cp third_party/Stockfish/src/stockfish bin/
cargo run --release
```

Sound needs the ALSA headers (Debian/Ubuntu: `sudo apt install libasound2-dev pkg-config`).

With GCC older than 15, install `hexdump` (package `bsdextrautils`) first. Without
it the build succeeds but the engine has no network. Check with `bin/stockfish bench 16 1 4`.

## Data taken from the original app

- `assets/openings.json`: the 16 openings and 168 lines, with their notes. To change
  lines, edit this file, rebuild, and run `cargo test`, which reports illegal moves.
  If you change the number of openings or lines, update the counts in that test
  (`src/training/mod.rs`).
- `assets/book.json`: the original opening book.
- `assets/pieces` and `assets/themes`: the original pieces, icons, font and wallpaper.

## Tests

```
cargo test
cargo test --release -- --ignored --test-threads=1
```

The second command needs `bin/stockfish`, and one test needs internet access.

## Differences from the original app

- The five themes use the original colours and artwork. CSS effects and animations
  are redrawn in egui, so they are close but not identical.
- Falling petals, footballs and snow are hidden on the low-performance profile.
- Learn mode shows the current line and its branches, not a full tree diagram.
- The AI coach explanations are not included.
- The review maths was compared with the original JavaScript on 78,995 generated
  moves: one label differed (Best / Excellent, a rounding edge case).
- `anyhow` is not used. TLS uses `ring`, which avoids needing CMake and NASM.

## Saved data

`%APPDATA%\ChessOpeningTrainer\data\save.json`. The Lichess token is kept in
Windows Credential Manager.

## Licences

The app is GPL-3.0-or-later (`LICENSE`). Stockfish is GPLv3: if you share the
program, include this licence and offer the matching Stockfish source.
The Cburnett pieces (`assets/pieces`) are GPLv2+.
The Bleach wallpaper and title font came from your original app. Check that you
have the right to use them before sharing the program.
