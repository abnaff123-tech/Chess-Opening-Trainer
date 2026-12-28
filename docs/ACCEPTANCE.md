# Acceptance checklist (native app)
Status: **TODO** (missing or differs), **UNVERIFIED** (code exists, never exercised), **PASS** (checked; say how).

| ID | Given / when | Expected | Status |
|---|---|---|---|
| M1 | Start the app | Menu with 6 items; Bleach theme | TODO |
| M2 | Press Esc twice | Menu opens and closes | TODO |
| M3 | Free play, leave, return | Same game and redo stack | TODO |
| B1 | Click or drag a legal move | Piece moves; illegal moves do nothing | UNVERIFIED |
| B2 | Select a piece | Dots on legal squares; last move and check shown | TODO |
| O1 | Each of 168 lines | All moves legal | PASS (`cargo test`) |
| O2 | Learn, play another book branch | Accepted; line switches | TODO |
| O3 | Drill, wrong move twice | Hint, then book move | TODO |
| O4 | Finish a due line cleanly | Next due date advances | TODO |
| O5 | Choose a Black repertoire | Board flipped; White moves first | UNVERIFIED |
| T1 | Bot at 400 and at 3200 | Both accepted; 400 plays weaker moves | TODO |
| T2 | Start bot as Black | Bot moves first | UNVERIFIED |
| T3 | Switch to another mode during a reply | No move appears there | UNVERIFIED |
| E1 | Engine on in Free play | Bar, score, depth, line, arrow | TODO |
| E2 | Remove or kill Stockfish | Message; app stays usable | TODO |
| R1 | Review 1.e4 e5 2.Qh5 Nc6 3.Bc4 Nf6 4.Qxf7# | 3...Nf6 is a Blunder | TODO |
| R2 | Random games | Rust matches review_math.js | PASS for the maths (`verify.sh`); no UI |
| R3 | Change screen during review | Review cancels | TODO |
| I1 | PGN with a FEN header | Refused with a message | TODO |
| I2 | Chess.com name | Up to 30 games; opening one reviews it | TODO |
| D1 | Each database source | As SPEC section 9 | TODO |
| S1 | Restart the app | Theme, settings and progress kept | TODO |
| V1 | Each theme beside its screenshot | Colours, background, fonts, icons match | TODO |
| P1 | Build on Windows | Runs on a clean PC with engine included | TODO |

R1 reference: the Tauri port rated 3...Nf6 as Blunder, with accuracy White 91%, Black 41%
(native Stockfish, one run; percentages can vary).
