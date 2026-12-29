//! Game record, move helpers and PGN import.

pub mod pgn;

use shakmaty::{
    CastlingMode, Chess, Color, EnPassantMode, Move, Position, Role, Square,
    fen::Fen,
    san::{San, SanPlus},
    uci::UciMove,
    zobrist::Zobrist64,
};

/// Validates a FEN before it can reach the engine.
pub fn parse_fen(fen: &str) -> Option<Chess> {
    let fen: Fen = fen.parse().ok()?;
    fen.into_position(CastlingMode::Standard).ok()
}

pub fn fen_of(pos: &Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

pub fn key_of(pos: &Chess) -> u64 {
    pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0
}

pub fn uci_of(m: Move) -> String {
    UciMove::from_standard(m).to_string()
}

pub fn uci_move(pos: &Chess, uci: &str) -> Option<Move> {
    uci.parse::<UciMove>().ok()?.to_move(pos).ok()
}

pub fn san_move(pos: &Chess, san: &str) -> Option<Move> {
    SanPlus::from_ascii(san.as_bytes()).ok()?.san.to_move(pos).ok()
}

pub fn san_of(pos: &Chess, m: Move) -> String {
    SanPlus::from_move(pos.clone(), m).to_string()
}

/// SAN without check or mate marks, used to compare moves.
pub fn plain_san(pos: &Chess, m: Move) -> String {
    San::from_move(pos, m).to_string()
}

/// The square a user clicks for a move: the king's destination for castling.
pub fn target_square(m: Move) -> Square {
    match UciMove::from_standard(m) {
        UciMove::Normal { to, .. } => to,
        _ => m.to(),
    }
}

/// Finds the legal move from `from` to `to`. Promotions need `promotion`.
pub fn find_move(pos: &Chess, from: Square, to: Square, promotion: Option<Role>) -> Option<Move> {
    pos.legal_moves()
        .into_iter()
        .find(|&m| m.from() == Some(from) && target_square(m) == to && m.promotion() == promotion)
}

pub fn is_promotion(pos: &Chess, from: Square, to: Square) -> bool {
    find_move(pos, from, to, Some(Role::Queen)).is_some()
}

#[derive(Clone)]
pub struct Ply {
    pub mv: Move,
    pub san: String,
    pub uci: String,
    pub pos: Chess, // after the move
}

/// A linear game with a cursor. A new move made mid-game replaces what follows.
#[derive(Clone, Default)]
pub struct Game {
    pub start: Chess,
    pub plies: Vec<Ply>,
    pub cursor: usize,
}

impl Game {
    pub fn from_start(start: Chess) -> Self {
        Game { start, plies: Vec::new(), cursor: 0 }
    }

    pub fn pos_at(&self, i: usize) -> &Chess {
        if i == 0 { &self.start } else { &self.plies[i - 1].pos }
    }

    pub fn pos(&self) -> &Chess {
        self.pos_at(self.cursor)
    }

    pub fn last_move(&self) -> Option<Move> {
        self.cursor.checked_sub(1).map(|i| self.plies[i].mv)
    }

    /// `m` must be legal in the current position.
    pub fn play(&mut self, m: Move) {
        if self.plies.get(self.cursor).is_some_and(|p| p.mv == m) {
            self.cursor += 1;
            return;
        }
        let before = self.pos().clone();
        let mut pos = before.clone();
        pos.play_unchecked(m);
        self.plies.truncate(self.cursor);
        self.plies.push(Ply { mv: m, san: san_of(&before, m), uci: uci_of(m), pos });
        self.cursor += 1;
    }

    pub fn back(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn forward(&mut self) {
        self.cursor = (self.cursor + 1).min(self.plies.len());
    }

    pub fn undo(&mut self) {
        self.back();
        self.plies.truncate(self.cursor);
    }

    pub fn start_fen(&self) -> String {
        fen_of(&self.start)
    }

    pub fn ucis_to_cursor(&self) -> Vec<String> {
        self.plies[..self.cursor].iter().map(|p| p.uci.clone()).collect()
    }

    /// Checkmate, stalemate, material, repetition or 50 moves at the cursor.
    pub fn result_text(&self) -> Option<&'static str> {
        let pos = self.pos();
        if pos.is_checkmate() {
            return Some(if pos.turn() == Color::White { "Black wins by checkmate" } else { "White wins by checkmate" });
        }
        if pos.is_stalemate() {
            return Some("Draw by stalemate");
        }
        if pos.is_insufficient_material() {
            return Some("Draw: insufficient material");
        }
        if pos.halfmoves() >= 100 {
            return Some("Draw by the 50-move rule");
        }
        let key = key_of(pos);
        let seen = (0..=self.cursor).filter(|&i| key_of(self.pos_at(i)) == key).count();
        (seen >= 3).then_some("Draw by repetition")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn castling_and_promotion_lookup() {
        let pos = parse_fen("4k3/P7/8/8/8/8/8/4K2R w K - 0 1").unwrap();
        let m = find_move(&pos, Square::E1, Square::G1, None).unwrap();
        assert_eq!(uci_of(m), "e1g1");
        assert!(is_promotion(&pos, Square::A7, Square::A8));
        assert!(find_move(&pos, Square::A7, Square::A8, Some(Role::Knight)).is_some());
    }

    #[test]
    fn repetition_is_detected() {
        let mut g = Game::default();
        for s in ["Nf3", "Nf6", "Ng1", "Ng8", "Nf3", "Nf6", "Ng1", "Ng8"] {
            let m = san_move(g.pos(), s).unwrap();
            g.play(m);
        }
        assert_eq!(g.result_text(), Some("Draw by repetition"));
    }
}
