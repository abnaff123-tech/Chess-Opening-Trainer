//! The original opening book: known positions and their names.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use shakmaty::{Chess, EnPassantMode, fen::Fen};

const DATA: &str = include_str!("../../assets/book.json");

#[derive(Deserialize)]
pub struct Book {
    #[serde(rename = "n")]
    names: HashMap<String, String>,
    #[serde(rename = "p")]
    positions: HashSet<String>,
}

/// The first four FEN fields, with the en passant square after every double push.
pub fn key(pos: &Chess) -> String {
    let fen = Fen::from_position(pos, EnPassantMode::Always).to_string();
    fen.split(' ').take(4).collect::<Vec<_>>().join(" ")
}

impl Book {
    pub fn load() -> Book {
        serde_json::from_str(DATA).expect("assets/book.json is checked by tests")
    }

    pub fn contains(&self, pos: &Chess) -> bool {
        self.positions.contains(&key(pos))
    }

    pub fn name(&self, pos: &Chess) -> Option<&str> {
        self.names.get(&key(pos)).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chess::san_move;
    use shakmaty::Position;

    #[test]
    fn keys_match_the_original_book() {
        let book = Book::load();
        assert_eq!((book.positions.len(), book.names.len()), (8058, 3865));
        let mut pos = Chess::default();
        for san in ["e4", "c6", "d4", "d5"] {
            pos.play_unchecked(san_move(&pos, san).unwrap());
            assert!(book.contains(&pos), "{san}");
        }
        assert!(book.name(&pos).unwrap().contains("Caro-Kann"));
    }
}
