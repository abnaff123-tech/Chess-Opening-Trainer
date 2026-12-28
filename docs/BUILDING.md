# Building and running

## 1. Prerequisites
- **Rust** (stable), from https://rustup.rs
- **Windows:** Build Tools for Visual Studio with **Desktop development with C++**. Without it the build fails with ``linker `link.exe` not found``. The Tauri version also needs the WebView2 runtime.
- **Linux (Tauri version):** `libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev libssl-dev build-essential`
- **macOS:** Xcode Command Line Tools

## 2. Stockfish 19
**Linux, macOS or Git Bash:** run `./scripts/fetch-engine.sh`.

**Windows Command Prompt:** download `stockfish-windows-x86-64-universal.zip` from
https://github.com/official-stockfish/Stockfish/releases/tag/sf_19, extract it, and copy the
`.exe` to `src-tauri\engine\stockfish.exe`.

## 3a. Tauri version
    cargo install tauri-cli --version "^2" --locked
    cargo tauri build

Installers are written to `src-tauri/target/release/bundle/`.

## 3b. Native version
    cd native
    cargo run --release

`cargo run` finds the engine in `../src-tauri/engine/`. To share the built program, put
`stockfish` (`stockfish.exe` on Windows) in the same folder as the executable.

## Releases
`.github/workflows/release.yml` builds the **Tauri** version when a `v*` tag is pushed. It has not been run yet.

## Common problems
| Message | Fix |
|---|---|
| ``linker `link.exe` not found`` | Install the C++ Build Tools, then open a new terminal. |
| `Stockfish was not found` | Check the engine's file name and folder (step 2). |
