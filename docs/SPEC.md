# Behaviour specification (from reference/index.html)

## 1. Menu and navigation
- Items: Free play, Play bot, Openings, Pass and play, Theme, Quit. Each has a subtitle and icon.
- App starts on the menu. **Esc** toggles it; Up/Down move the focus; "☰ Menu" opens it.
- Free play keeps its game, redo stack and review when you visit other sections.
- Leaving Play bot stops the bot. Leaving any section cancels a running review and pending replies.

## 2. Themes
- `default`, `anime` (Sakura Edition), `football` (Matchday Edition), `bleach` (Bleach Edition), `winter` (Frost Edition).
- **Default choice is `bleach`.** The choice is saved. Some themes have moving decorations
  (winter 55 items; anime and football 14).

## 3. Board
- Move by click-click or drag. A dragged piece is enlarged (1.22x) and follows the pointer.
- Shows: legal-move dots, selected square, last move, king in check, coordinates.
- Moves slide in 200 ms (also castling and undo); no animation if reduced motion is requested.
- Promotion is always to a queen. Flip board button.
- Move list shows piece icons and, after a review, rating badges. Clicking a move jumps to it (Free play).
- Left/Right arrow keys go back and forward in Learn and Free play, not while typing.
- Status shows move number, side to move or result (checkmate, stalemate and other draws with a reason).

## 4. Openings
- 168 lines in 16 repertoires. Black repertoires: caro, kid, scan, najd, fren, slav, nimz.
- Line picker: All lines, Review due (n), groups, single lines. Due lines are marked with a dot.
- **Learn:** arrows for the next book moves (orange = this line, blue = other branches). Any book
  branch from the position is accepted and switches the line. A branch tree allows jumping.
  Moves marked ⑂ in the list are forks.
- **Drill:** random line from the pool, due lines first, not the same one twice in a row.
  First wrong move: hint naming the piece (plus capture/check/castle). Second: shows the book move.
  A book move from another line is not counted as wrong. Engine best line and database are hidden.
- Opponent replies after 750 ms. Buttons: Hint, Reveal, Undo, Forward (Learn), New line (Drill), Reset line.
- Back steps to the player's previous turn; in Drill this marks the line as aided.
- Coach notes: text inside `{}` in the `DATA` block, shown as the line is played.
- Stats per opening: accuracy, streak, number due.
- **Spaced repetition:** an error or aid sets box 0, due now. A clean run of a due line moves it
  up a box: next due in 1, 3, 7, 14, then 30 days. "Clear saved progress" needs two clicks.

## 5. Play bot
- Elo slider 400 to 3200, default 1500, with labels (<800 Beginner, <1200 Casual, <1600 Club player,
  <2000 Strong club, <2400 Expert, <2800 Master, else Engine level).
- Colour: White, Black or random. Start and Resign buttons. Undo takes back to the player's turn.
- Engine: 1 thread, 32 MB hash, `UCI_LimitStrength` off at 3100+, `UCI_Elo` clamped to 1320..3190.
- Below 1320: MultiPV 5, and with probability clamp((1320-elo)/700, 0, 0.9) a random non-best line is played.
- Think time: <1320 120 ms, <2000 300 ms, <2800 600 ms, else 1200 ms.

## 6. Pass and play
- Two players. Optional auto-flip 450 ms after each move. Undo, New game, Flip.

## 7. Engine and performance
- Setting: Auto, Low-end PC, Balanced, Maximum (saved). Auto: low if cores<=4 or RAM<=4 GB,
  mid if cores<=8, else high.

| Profile | Threads | Hash MB | Live depth | Review depth | PGN game cap |
|---|---|---|---|---|---|
| low | 1 | 16 | 16 | 14 | 500 |
| mid | min(4, cores/2), at least 1 | 64 | 20 | 18 | 2000 |
| high | min(8, cores-1), at least 1 | 256 | 24 | 20 | 3000 |

- Free play: eval bar, score, depth, best line (8 moves), blue best-move arrow. Updates every 200 ms.
- Engine death or absence must show a message and never leave the app waiting.

## 8. Game review
- Maths: `reference/review_math.js`; Rust port in `src-tauri/src/review.rs`. MultiPV 2.
- Classes: Brilliant, Great, Best, Excellent, Good, Book, Inaccuracy, Mistake, Miss, Blunder.
- Book = position is in the ECO list (`window.BOOK`), or a repertoire move losing <=0.10 expected points;
  book ends at the first non-book move. Opening name comes from `window.BOOK.n`.
- Output: opening name, ratings used (PGN or Chess.com, else 1200), accuracy per side, count table,
  badges, and a sentence about the selected move with the engine's preference.
- Side filter: both, White, Black. Cancel button. Progress "Analysing position i of n".

## 9. Import and database
- Paste a PGN. A custom starting position is refused with a message.
- Chess.com: username (saved); up to 30 standard games from the last 3 monthly archives;
  opening a game loads it, flips for the player, and starts a review of their side.
- Database: Off, Lichess masters, Lichess players (needs token, saved), own PGN file
  (first 30 plies). Up to 8 moves with win/draw/loss bars; repertoire moves ticked; click plays (Free play).

## 10. Saved data
Keys: `theme`, `perf`, `botElo`, `ccUser`, `lichessToken`, `openings`
(`{lines:{id:{box,due}}, stats:{opening:{ok,bad,streak}}}`; id is `opening:group:name`).

## 11. Intentional differences from the original
The four fixes in docs/CHANGELOG.md must stay. A native Stockfish may give different evaluations.
