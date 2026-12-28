# Chess Opening Trainer (Rust)

A desktop app for learning chess openings, with Stockfish analysis and a bot to play against.
This repository holds two Rust versions.

| | Tauri (`src-tauri/`, `ui/`) | Native (`native/`) |
|---|---|---|
| Interface | The original HTML/CSS/JavaScript | egui, pure Rust |
| Free play, bot, pass and play, Learn, Drill | Yes | Yes (basic) |
| Game review, PGN, Chess.com, Lichess database | Yes | No |
| Full themes and saved progress | Yes | No (colours only, nothing saved) |
| Pawn promotion | Queen only | Queen only |
| Tested | Built and partly exercised on Linux | Compiled on Linux, not run |

Neither version has been tested on Windows or macOS.

- [Building and running](docs/BUILDING.md)
- [How the code is organised](docs/ARCHITECTURE.md)
- [Credits and licences](docs/THIRD_PARTY.md)
- [Changes and roadmap](docs/CHANGELOG.md)
- [Handoff for the next session](HANDOFF.md), [specification](docs/SPEC.md), [acceptance checks](docs/ACCEPTANCE.md)

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).
