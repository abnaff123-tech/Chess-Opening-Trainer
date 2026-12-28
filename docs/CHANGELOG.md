# Changes and roadmap

## 2.0.0 (Tauri, unreleased)
- Replaced Electron and Node.js with Rust; native Stockfish 19 replaces the WebAssembly build.
- Ported the review maths to Rust.
- Fixed: opening replies leaking into other modes; a finishing review overwriting the screen;
  custom-position PGNs loading wrongly (now refused); review freezing when the engine dies.
- Saved data from the Electron app is not migrated.

## Native 0.1.0 (unreleased)
- First egui version: Free play, bot, pass and play, Learn and Drill.

## Roadmap for the native version
1. Game review (reuse `review.rs`)
2. PGN and Chess.com import
3. Saved progress
4. Theme artwork
5. Underpromotion
