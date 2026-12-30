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
   powershell -ExecutionPolicy Bypass -File scripts\windows\setup.ps1
   ```

The first run downloads Stockfish and its network (about 100 MB) and compiles both
programs, so expect it to take a while. The result is in `dist\`. Keep
`stockfish.exe` next to the app.

The Windows script has not been run on Windows. If it stops, the last lines of its
output show which step failed.

## Build on Linux (x86-64)

1. Install the tools once. On Debian or Ubuntu:

   ```bash
   sudo apt install git make g++ curl bsdextrautils
   ```

   Install Rust 1.95 or newer from https://rustup.rs.

2. In the project folder:

   ```bash
   ./scripts/linux/setup.sh
   ```

The result is in `dist/`. Keep `stockfish` next to the app. The Lichess token is
kept between runs only if a Secret Service keyring (GNOME Keyring, KWallet) is running.

## OS-specific code

`src/platform/` holds everything that differs: `linux/linux.rs` and `windows/win.rs`.
Cargo compiles the one that matches the target. The only exception is the
`windows_subsystem` attribute, which Rust requires at the top of `src/main.rs`.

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

Windows: `%APPDATA%\ChessOpeningTrainer\data\save.json`, with the Lichess token in
Credential Manager.

Linux: `~/.local/share/chessopeningtrainer/save.json`, with the token in the
Secret Service keyring.

## Licences

The app is GPL-3.0-or-later (`LICENSE`). Stockfish is GPLv3: if you share the
program, include this licence and offer the matching Stockfish source.
The Cburnett pieces (`assets/pieces`) are GPLv2+.
The Bleach wallpaper and title font came from your original app. Check that you
have the right to use them before sharing the program.
