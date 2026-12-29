//! Opening names by position, built from the lichess-org/chess-openings list (CC0).

use std::collections::HashMap;

use shakmaty::{Chess, Position};

use crate::chess::{key_of, san_move};

const DATA: &str = include_str!("../../assets/book.tsv");

pub struct Book {
    names: HashMap<u64, &'static str>,
}

impl Book {
    pub fn load() -> Book {
        let mut names = HashMap::new();
        for row in DATA.lines() {
            let mut columns = row.splitn(3, '\t');
            let (Some(_eco), Some(name), Some(moves)) = (columns.next(), columns.next(), columns.next()) else {
                continue;
            };
            let mut pos = Chess::default();
            let complete = moves.split_whitespace().filter(|w| !w.ends_with('.')).all(|san| {
                let Some(m) = san_move(&pos, san) else { return false };
                pos.play_unchecked(m);
                // Every position on the way to a named opening is a book position.
                names.entry(key_of(&pos)).or_insert("");
                true
            });
            if complete {
                names.insert(key_of(&pos), name);
            }
        }
        Book { names }
    }

    /// Some("") is a known position that has no name of its own.
    pub fn name(&self, pos: &Chess) -> Option<&'static str> {
        self.names.get(&key_of(pos)).copied()
    }
}
