//! Game review: analyse every position, label the moves, compute accuracy.

pub mod book;
pub mod math;
pub mod see;

use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, atomic::{AtomicBool, Ordering}},
    time::{Duration, Instant},
};

use shakmaty::{Chess, Color, Position};

use crate::{
    chess::{Game, plain_san, san_of, uci_move},
    engine::{process::{Engine, WaitError}, uci::{Lines, PvLine}},
};
use book::Book;
use math::{BASE_K, Label, MoveFacts, Score, ep, k_for, len_for, move_score};

#[derive(Debug, thiserror::Error)]
pub enum ReviewError {
    #[error("review cancelled")]
    Cancelled,
    #[error("engine error: {0}")]
    Engine(String),
}

impl From<std::io::Error> for ReviewError {
    fn from(e: std::io::Error) -> Self {
        ReviewError::Engine(e.to_string())
    }
}

pub trait Analyser {
    /// Lines in MultiPV order, scored from the side to move.
    /// `moves` (UCI) lead from `start_fen`, so the engine can see repetitions.
    fn analyse(&mut self, start_fen: &str, moves: &[String], depth: u8) -> Result<Vec<PvLine>, ReviewError>;
}

pub struct EngineAnalyser {
    engine: Engine,
    cancel: Arc<AtomicBool>,
}

impl EngineAnalyser {
    pub fn new(path: &Path, threads: u32, hash_mb: u32, cancel: Arc<AtomicBool>) -> Result<Self, ReviewError> {
        let mut engine = Engine::launch(path, threads, hash_mb)?;
        engine.send("setoption name MultiPV value 2")?;
        engine.ready()?;
        Ok(EngineAnalyser { engine, cancel })
    }
}

impl Analyser for EngineAnalyser {
    fn analyse(&mut self, start_fen: &str, moves: &[String], depth: u8) -> Result<Vec<PvLine>, ReviewError> {
        self.engine.position(start_fen, moves)?;
        self.engine.send(&format!("go depth {depth}"))?;
        let mut lines = Lines::default();
        let mut quiet_since = Instant::now();
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                self.engine.send("stop")?;
                return Err(ReviewError::Cancelled);
            }
            match self.engine.lines.recv_timeout(Duration::from_millis(50)) {
                Ok(text) if text.starts_with("bestmove") => return Ok(lines.collect()),
                Ok(text) => {
                    lines.feed(&text);
                    quiet_since = Instant::now();
                }
                Err(e) => {
                    let e = WaitError::from(e);
                    if matches!(e, WaitError::Exited) || quiet_since.elapsed() > Duration::from_secs(120) {
                        return Err(ReviewError::Engine(e.to_string()));
                    }
                }
            }
        }
    }
}

pub struct GameInput {
    pub game: Game,
    pub white: String,
    pub black: String,
    pub white_elo: u32,
    pub black_elo: u32,
    pub date: String,
    pub result: String,
    /// Chess.com's own accuracy, when the game came from there.
    pub chesscom_accuracy: Option<(f64, f64)>,
}

pub struct MoveReview {
    pub san: String,
    pub white_moved: bool,
    pub label: Label,
    pub loss: f64,
    pub score: f64,
    pub best: Option<String>,
    pub opening: Option<String>,
}

pub struct Review {
    pub input: GameInput,
    pub moves: Vec<MoveReview>,
    /// White's winning chances in percent, one per position.
    pub white_win: Vec<f64>,
    /// Best-line score of each position, for the side to move.
    pub scores: Vec<Score>,
    pub white_accuracy: Option<f64>,
    pub black_accuracy: Option<f64>,
}

enum End {
    Mated,
    Draw,
}

fn finished(pos: &Chess) -> Option<End> {
    if pos.is_checkmate() {
        Some(End::Mated)
    } else if pos.is_stalemate() || pos.is_insufficient_material() || pos.halfmoves() >= 100 {
        Some(End::Draw)
    } else {
        None
    }
}

/// Expected points for the side to move. A finished game overrides the engine.
fn position_ep(pos: &Chess, lines: &[PvLine], k: f64) -> f64 {
    match finished(pos) {
        Some(End::Mated) => 0.0,
        Some(End::Draw) => 0.5,
        None => ep(lines.first().map_or(Score::Cp(0), |l| l.score), k),
    }
}

pub fn run(
    analyser: &mut dyn Analyser,
    input: GameInput,
    depth: u8,
    book: &Book,
    repertoire: &HashSet<String>,
    mut progress: impl FnMut(usize, usize),
) -> Result<Review, ReviewError> {
    let game = &input.game;
    let n = game.plies.len();
    let start_fen = game.start_fen();
    let ucis: Vec<String> = game.plies.iter().map(|p| p.uci.clone()).collect();

    let mut analysis = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let lines = if finished(game.pos_at(i)).is_some() {
            Vec::new()
        } else {
            analyser.analyse(&start_fen, &ucis[..i], depth)?
        };
        if lines.is_empty() && finished(game.pos_at(i)).is_none() {
            return Err(ReviewError::Engine(format!("no evaluation for position {}", i + 1)));
        }
        analysis.push(lines);
        progress(i + 1, n + 1);
    }

    let white_win: Vec<f64> = (0..=n)
        .map(|i| {
            let pos = game.pos_at(i);
            let p = position_ep(pos, &analysis[i], BASE_K);
            100.0 * if pos.turn() == Color::White { p } else { 1.0 - p }
        })
        .collect();

    let mut moves: Vec<MoveReview> = Vec::with_capacity(n);
    let mut opening = None;
    let (mut prefix, mut out_of_book, mut previous) = (String::new(), false, None);
    for i in 0..n {
        let before = game.pos_at(i);
        let after = game.pos_at(i + 1);
        let ply = &game.plies[i];
        let white_moved = before.turn() == Color::White;
        let elo = if white_moved { input.white_elo } else { input.black_elo };
        let k = k_for(elo);
        let lines = &analysis[i];
        let best = lines.first().and_then(|l| uci_move(before, l.pv.first()?));
        let is_best = best == Some(ply.mv);
        let ep_before = position_ep(before, lines, k);
        let ep_after = 1.0 - position_ep(after, &analysis[i + 1], k);
        let loss = if is_best { 0.0 } else { (ep_before - ep_after).max(0.0) };
        let second_gap = (lines.len() > 1).then(|| ep(lines[0].score, k) - ep(lines[1].score, k));

        // Convert the reply line to legal moves before looking for a sacrifice.
        let mut reply = Vec::new();
        let mut cursor = after.clone();
        for uci in analysis[i + 1].first().map_or(&[][..], |l| &l.pv[..]).iter().take(8) {
            let Some(m) = uci_move(&cursor, uci) else { break };
            cursor.play_unchecked(m);
            reply.push(m);
        }

        // Book lasts until the first move that is in neither the book nor the repertoire.
        prefix.push_str(&plain_san(before, ply.mv));
        prefix.push(' ');
        let known = !out_of_book && book.contains(after);
        let in_repertoire =
            !out_of_book && game.start == Chess::default() && repertoire.contains(&prefix);
        if !known && !in_repertoire {
            out_of_book = true;
        } else if let Some(name) = book.name(after) {
            opening = Some(name.to_string());
        }
        let facts = MoveFacts {
            loss,
            ep_before,
            ep_after,
            second_gap,
            is_best,
            gives_mate: after.is_checkmate()
                || lines.first().is_some_and(|l| l.score == Score::Mate(1)),
            sacrifice: see::is_sacrifice(before, ply.mv, &reply),
            known_position: known,
            repertoire: in_repertoire,
            previous,
        };
        previous = Some(math::std_class(loss, is_best, len_for(elo)));
        moves.push(MoveReview {
            san: ply.san.clone(),
            white_moved,
            label: math::label(&facts, len_for(elo)),
            loss,
            score: move_score(loss),
            best: best.map(|m| san_of(before, m)),
            opening: opening.clone(),
        });
    }

    let movers: Vec<bool> = moves.iter().map(|m| m.white_moved).collect();
    let scores: Vec<f64> = moves.iter().map(|m| m.score).collect();
    let (white_accuracy, black_accuracy) = math::accuracy(&white_win, &movers, &scores);
    let scores = analysis.iter().map(|l| l.first().map_or(Score::Cp(0), |l| l.score)).collect();
    Ok(Review { input, moves, white_win, scores, white_accuracy, black_accuracy })
}

impl Review {
    /// Evaluation after move `i`, from White's side.
    pub fn evaluation(&self, i: usize) -> String {
        let pos = self.input.game.pos_at(i + 1);
        match finished(pos) {
            Some(End::Mated) if pos.turn() == Color::White => return "0-1".into(),
            Some(End::Mated) => return "1-0".into(),
            Some(End::Draw) => return "draw".into(),
            None => {}
        }
        let sign = if pos.turn() == Color::White { 1 } else { -1 };
        match self.scores[i + 1] {
            Score::Mate(m) => format!("{}M{}", if m * sign > 0 { "+" } else { "-" }, m.abs()),
            Score::Cp(cp) if cp * sign > 0 => format!("+{:.2}", f64::from(cp * sign) / 100.0),
            Score::Cp(cp) => format!("{:.2}", f64::from(cp * sign) / 100.0),
        }
    }

    /// The original's export layout: game details, a blank row, then the moves.
    fn rows(&self) -> Vec<Vec<String>> {
        let i = &self.input;
        let one = |a: Option<f64>| a.map_or(String::new(), |a| format!("{a:.1}"));
        let opening = self.moves.last().and_then(|m| m.opening.clone()).unwrap_or_default();
        let info = [
            ("White", i.white.clone()),
            ("Black", i.black.clone()),
            ("Date", i.date.clone()),
            ("Result", i.result.clone()),
            ("Opening", opening),
            ("White rating used", i.white_elo.to_string()),
            ("Black rating used", i.black_elo.to_string()),
            ("White accuracy (this app)", one(self.white_accuracy)),
            ("Black accuracy (this app)", one(self.black_accuracy)),
            ("White accuracy (Chess.com)", one(i.chesscom_accuracy.map(|a| a.0))),
            ("Black accuracy (Chess.com)", one(i.chesscom_accuracy.map(|a| a.1))),
        ];
        let mut rows: Vec<Vec<String>> = info
            .into_iter()
            .map(|(k, v)| {
                // Stop a spreadsheet reading a name from a PGN as a formula.
                let v = if v.starts_with(['=', '+', '-', '@']) { format!("'{v}") } else { v };
                vec![k.to_string(), v]
            })
            .collect();
        rows.push(Vec::new());
        let head = ["Move", "Side", "Played", "Label", "Engine best", "Evaluation after", "Expected points lost"];
        rows.push(head.map(str::to_string).to_vec());
        rows.extend(self.moves.iter().enumerate().map(|(n, m)| {
            vec![
                i.game.pos_at(n).fullmoves().to_string(),
                if m.white_moved { "White" } else { "Black" }.to_string(),
                m.san.clone(),
                m.label.name().to_string(),
                m.best.clone().unwrap_or_else(|| m.san.clone()),
                self.evaluation(n),
                format!("{:.3}", m.loss),
            ]
        }));
        rows
    }

    /// Starts with a byte order mark so that Excel reads it as UTF-8.
    pub fn to_csv(&self) -> String {
        let mut w = csv::WriterBuilder::new()
            .flexible(true)
            .terminator(csv::Terminator::CRLF)
            .from_writer("\u{feff}".as_bytes().to_vec());
        for row in self.rows() {
            if row.is_empty() {
                w.write_record([""]).expect("writing to memory");
            } else {
                w.write_record(&row).expect("writing to memory");
            }
        }
        String::from_utf8(w.into_inner().expect("writing to memory")).expect("input is UTF-8")
    }

    pub fn to_tsv(&self) -> String {
        self.rows()
            .iter()
            .map(|r| r.iter().map(|c| c.replace(['\t', '\n'], " ")).collect::<Vec<_>>().join("\t"))
            .collect::<Vec<_>>()
            .join("\r\n")
    }

    pub fn file_name(&self) -> String {
        let name = format!("{} vs {}", self.input.white, self.input.black);
        let clean: String = name
            .chars()
            .filter(|c| c.is_alphanumeric() || " ._-".contains(*c))
            .take(80)
            .collect();
        format!("{clean}.csv")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chess::pgn::first_game;

    struct Flat;
    impl Analyser for Flat {
        fn analyse(&mut self, _: &str, moves: &[String], _: u8) -> Result<Vec<PvLine>, ReviewError> {
            let pv = if moves.len().is_multiple_of(2) { "a2a3" } else { "a7a6" };
            Ok(vec![PvLine { score: Score::Cp(0), pv: vec![pv.into()] }])
        }
    }

    #[test]
    fn mate_ends_the_game_without_the_engine() {
        let game = first_game(b"1. f3 e5 2. g4 Qh4# 0-1").unwrap().game;
        let input = GameInput {
            game,
            white: "=a".into(),
            black: "b".into(),
            white_elo: 1200,
            black_elo: 1200,
            date: String::new(),
            result: "0-1".into(),
            chesscom_accuracy: None,
        };
        let book = Book::load();
        let r = run(&mut Flat, input, 1, &book, &HashSet::new(), |_, _| {}).unwrap();
        assert_eq!(r.white_win[4], 0.0);
        assert_eq!(r.moves[3].loss, 0.0);
        assert!(r.black_accuracy.unwrap() > r.white_accuracy.unwrap() - 0.1);
        assert_eq!(r.to_tsv().lines().count(), 17);
        assert!(r.to_tsv().contains("Qh4#\tBook\ta6\t0-1"), "{}", r.to_tsv());
        assert!(r.to_csv().starts_with("\u{feff}White,'=a\r\n"));
    }
}
