//! "My PGN file": move statistics indexed from a local file.

use std::{collections::HashMap, fs::File, io::BufReader, path::Path};

use shakmaty::Chess;

use super::lichess::{ExplorerData, MoveStat};
use crate::chess::{key_of, pgn::for_each_game, plain_san};

#[derive(Default)]
pub struct PgnIndex {
    positions: HashMap<u64, HashMap<String, [u64; 3]>>,
    pub games: usize,
}

impl PgnIndex {
    pub fn build(path: &Path, cap: usize) -> std::io::Result<Self> {
        Self::read(BufReader::new(File::open(path)?), cap)
    }

    pub fn read(input: impl std::io::Read, cap: usize) -> std::io::Result<Self> {
        let mut index = PgnIndex::default();
        if cap == 0 {
            return Ok(index);
        }
        for_each_game(input, 30, |g| {
            let slot = match g.tag("Result") {
                Some("1-0") => 0,
                Some("1/2-1/2") => 1,
                Some("0-1") => 2,
                _ => return true,
            };
            // A game with a bad move still contributes the moves before it.
            for (i, ply) in g.game.plies.iter().enumerate() {
                let before = g.game.pos_at(i);
                let moves = index.positions.entry(key_of(before)).or_default();
                moves.entry(plain_san(before, ply.mv)).or_default()[slot] += 1;
            }
            index.games += 1;
            index.games < cap
        })?;
        Ok(index)
    }

    pub fn lookup(&self, pos: &Chess) -> ExplorerData {
        let mut moves: Vec<MoveStat> = self
            .positions
            .get(&key_of(pos))
            .into_iter()
            .flatten()
            .map(|(san, &[white, draws, black])| MoveStat { san: san.clone(), white, draws, black })
            .collect();
        moves.sort_by(|a, b| b.total().cmp(&a.total()).then_with(|| a.san.cmp(&b.san)));
        ExplorerData { moves }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_results_and_respects_cap() {
        let pgn = "[Result \"1-0\"]\n\n1. e4 e5 1-0\n\n[Result \"*\"]\n\n1. d4 *\n\n[Result \"0-1\"]\n\n1. e4 c5 0-1\n";
        let index = PgnIndex::read(pgn.as_bytes(), 10).unwrap();
        let e4 = &index.lookup(&Chess::default()).moves[0];
        assert_eq!((e4.white, e4.black, index.games), (1, 1, 2));
        assert_eq!(PgnIndex::read(pgn.as_bytes(), 1).unwrap().games, 1);
    }
}
