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
    } else if pos.is_stalemate() || pos.is_insufficient_material() {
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
    repertoire: &HashSet<(u64, String)>,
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

        let named = book.name(after);
        if let Some(name) = named.filter(|n| !n.is_empty()) {
            opening = Some(name.to_string());
        }
        let facts = MoveFacts {
            loss,
            ep_before,
            ep_after,
            second_gap,
            is_best,
            gives_mate: after.is_checkmate(),
            sacrifice: see::is_sacrifice(before, ply.mv, &reply),
            known_position: named.is_some(),
            repertoire: repertoire.contains(&(crate::chess::key_of(before), plain_san(before, ply.mv))),
            previous: moves.last().map(|m| m.label),
        };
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
    Ok(Review { input, moves, white_win, white_accuracy, black_accuracy })
}

impl Review {
    fn rows(&self) -> Vec<[String; 7]> {
        let header = ["Ply", "Side", "Move", "Label", "Loss", "White win %", "Best"];
        let mut rows = vec![header.map(str::to_string)];
        rows.extend(self.moves.iter().enumerate().map(|(i, m)| {
            [
                (i + 1).to_string(),
                if m.white_moved { "White" } else { "Black" }.to_string(),
                m.san.clone(),
                m.label.name().to_string(),
                format!("{:.3}", m.loss),
                format!("{:.1}", self.white_win[i + 1]),
                m.best.clone().unwrap_or_default(),
            ]
        }));
        rows
    }

    pub fn to_csv(&self) -> String {
        let mut w = csv::Writer::from_writer(Vec::new());
        for row in self.rows() {
            w.write_record(&row).expect("writing to memory");
        }
        String::from_utf8(w.into_inner().expect("writing to memory")).expect("input is UTF-8")
    }

    pub fn to_tsv(&self) -> String {
        self.rows().iter().map(|r| r.join("\t") + "\n").collect()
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
        let input = GameInput { game, white: "a".into(), black: "b".into(), white_elo: 1200, black_elo: 1200 };
        let book = Book::load();
        let r = run(&mut Flat, input, 1, &book, &HashSet::new(), |_, _| {}).unwrap();
        assert_eq!(r.white_win[4], 0.0);
        assert_eq!(r.moves[3].loss, 0.0);
        assert!(r.black_accuracy.unwrap() > r.white_accuracy.unwrap() - 0.1);
        assert_eq!(r.to_tsv().lines().count(), 5);
        assert!(r.to_csv().starts_with("Ply,Side"));
    }
}
