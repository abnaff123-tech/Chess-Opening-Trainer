//! Runs Stockfish over every position of a game, then rates the moves with review.rs.
use crate::{review::{self, Book, Game, Line, Position as Pos, Review}, Engine};
use eframe::egui;
use shakmaty::{fen::Fen, uci::UciMove, CastlingMode, Chess, Color, EnPassantMode, Move, Position};

pub struct Reviewer { engine: Option<Engine>, pub game: Game, lines: [Option<Line>; 2], sent: bool, pub result: Option<Result<Review, String>> }

impl Reviewer {
    /// `rep[i]` says whether move i is still inside a repertoire line.
    pub fn new(ctx: egui::Context, history: &[Move], rep: Vec<bool>) -> Reviewer {
        let mut position = Chess::default();
        let fen = |p: &Chess| Fen::from_position(p.clone(), EnPassantMode::Legal).to_string();
        let (mut fens, mut ucis) = (vec![fen(&position)], vec![]);
        for m in history {
            ucis.push(m.to_uci(CastlingMode::Standard).to_string());
            position.play_unchecked(m);
            fens.push(fen(&position));
        }
        let book = rep.into_iter().map(|rep| Book { eco: false, rep }).collect();
        let mut engine = Engine::start(ctx);
        if let Some(e) = engine.as_mut() { e.send("setoption name MultiPV value 2"); }
        let result = engine.is_none().then(|| Err("Stockfish was not found.".to_string()));
        Reviewer { engine, game: Game { ucis, fens, positions: vec![], book, elo: None }, lines: [None, None], sent: false, result }
    }

    pub fn done(&self) -> usize { self.game.positions.len() }

    pub fn step(&mut self) {
        use std::sync::mpsc::TryRecvError;
        while self.result.is_none() {
            let Some(fen) = self.game.fens.get(self.done()) else {
                self.result = Some(review::classify(&self.game));
                self.engine = None;
                return;
            };
            let p: Chess = fen.parse::<Fen>().ok().and_then(|f| f.into_position(CastlingMode::Standard).ok()).expect("our own FEN");
            let turn = if p.turn() == Color::White { "w" } else { "b" }.to_string();
            if p.is_game_over() {
                let over = if p.is_checkmate() { "mate" } else { "draw" };
                self.game.positions.push(Pos { turn, over: Some(over.into()), lines: vec![] });
                continue;
            }
            let Some(engine) = self.engine.as_mut() else { return };
            if !self.sent {
                engine.send(&format!("position fen {fen}"));
                engine.send("go depth 16");
                self.sent = true;
            }
            match engine.output.try_recv() {
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.result = Some(Err("The engine stopped.".into())),
                Ok(text) if text.starts_with("bestmove") => {
                    let lines = self.lines.iter_mut().filter_map(Option::take).collect();
                    self.game.positions.push(Pos { turn, over: None, lines });
                    self.sent = false;
                }
                Ok(text) => if let Some((index, line)) = parse(&text) { self.lines[index] = Some(line); },
            }
        }
    }
}

/// Reads one `info` line into (MultiPV index, score and moves).
fn parse(text: &str) -> Option<(usize, Line)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let at = |key: &str| words.iter().position(|w| *w == key);
    let number = |key: &str| words.get(at(key)? + 1)?.parse::<i32>().ok();
    let (cp, mate) = (number("cp"), number("mate"));
    if cp.is_none() && mate.is_none() { return None; }
    let index = (number("multipv").unwrap_or(1) - 1).clamp(0, 1) as usize;
    let pv = words[at("pv")? + 1..].iter().filter(|w| w.parse::<UciMove>().is_ok()).map(|w| w.to_string()).collect();
    Some((index, Line { cp: cp.unwrap_or(0) as f64, mate, pv }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the engine: run scripts/fetch-engine.sh first, then `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn scholars_mate_blunder() {
        let mut p = Chess::default();
        let history: Vec<Move> = "e2e4 e7e5 d1h5 b8c6 f1c4 g8f6 h5f7".split(' ').map(|u| {
            let m = u.parse::<UciMove>().unwrap().to_move(&p).unwrap();
            p.play_unchecked(&m);
            m
        }).collect();
        let mut r = Reviewer::new(egui::Context::default(), &history, vec![false; 7]);
        while r.result.is_none() { r.step(); std::thread::sleep(std::time::Duration::from_millis(5)); }
        let review = r.result.unwrap().unwrap();
        assert_eq!(review.moves[5].cls, "blunder");
    }
}
