# Start here

**Goal:** finish the pure-Rust app in `native/` (egui, no HTML, JavaScript or webview) until a user
cannot tell it apart from the original in behaviour, and can barely tell in appearance.

## Prompt for the new session
Upload this zip, then paste:

> Read HANDOFF.md, docs/SPEC.md and docs/ACCEPTANCE.md. Continue the native Rust app in `native/`.
> Work on one milestone at a time. Run `./scripts/verify.sh` before and after. Mark an acceptance
> item PASS only when you have run a test or looked at the running app, and say how you checked.

## Sources of truth, in order
1. `reference/index.html`: the original app (commit 13b6659). If a document disagrees with it, it wins.
2. `docs/SPEC.md`: the behaviour, summarised from that file.
3. `reference/screenshots/`: the original rendered in Chromium at the menu, all five themes.
   `review_screen_tauri.png` shows the board screen (from the Tauri port, not the original).

## Current state
- `native/`: compiles on Linux. **Never run.** Basic Free, Bot, Pass and play, Learn, Drill.
- `src-tauri/` + `ui/`: the Tauri port. Partly exercised on Linux. Keep it as the fallback.
- Not tested anywhere: Windows, macOS, installers, release workflow, live Lichess and Chess.com calls.
- The owner builds on Windows (needs Visual Studio C++ Build Tools).

## Milestones
1. Run it; fix what breaks. Split `main.rs` into engine, board, modes and panels. Add tests.
2. Close the gaps in current modes (SPEC sections 3 to 6).
3. Game review, reusing `src-tauri/src/review.rs` (move it to a shared crate).
4. Saved progress and settings.
5. PGN, Chess.com, Lichess database.
6. Themes, artwork, animation, menu.
7. Windows build, packaging, release workflow for the native app.

## Decisions for the owner
- Migrate saved data from the Electron app, or start fresh?
- Keep queen-only promotion, or add a choice?
- The coach's AI features never worked in the desktop app. Drop them? (Spec assumes: keep notes, drop AI.)
- Do you have the right to distribute the theme artwork and fonts (see docs/THIRD_PARTY.md)?
