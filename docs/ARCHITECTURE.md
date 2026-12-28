# How the code is organised

## Tauri version
| Path | Purpose |
|---|---|
| `ui/index.html` | Interface, themes, artwork, opening lines and chess.js in one file |
| `src-tauri/src/main.rs` | Window, engine processes, Lichess and Chess.com requests |
| `src-tauri/src/bridge.js` | Provides `window.native` to the page |
| `native/src/review.rs` | Move classification and accuracy (shared with the native app) |
| `test/compare_review.js` | Compares `review.rs` with the original `review_math.js` |

The page starts an engine and sends it UCI commands. Rust returns each output line as an
`sf:line` event; the line `exit` means the engine died or could not start.

To compare the review maths (needs Node.js, chess.js 0.10.3 and the original repository):

    cd src-tauri && cargo build --release --example classify && cd ..
    CHESSJS=/path/to/node_modules/chess.js node test/compare_review.js /path/to/review_math.js

## Native version
| Path | Purpose |
|---|---|
| `native/src/main.rs` | Whole app: state, engine, board and panels |
| `native/src/analysis.rs` | Runs the engine over a game for review |
| `native/assets/lines.txt` | Opening lines, one per row: `opening\|name\|SAN moves` |
| `native/assets/*.svg` | Piece art |

To add a line, add a row to `lines.txt` and rebuild. A new opening played as Black must also be
added to the list in `App::open` so the board flips. The Tauri version keeps its own copy of the
lines in `ui/index.html`, so update both.
