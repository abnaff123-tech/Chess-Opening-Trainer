use std::{collections::HashMap, io, ops::ControlFlow};

use pgn_reader::{RawTag, Reader, SanPlus, Visitor};
use shakmaty::{Chess, Position};

use super::{Game, parse_fen};

pub struct PgnGame {
    pub tags: HashMap<String, String>,
    pub game: Game,
    /// Set when the movetext could not be followed to the end.
    pub error: Option<String>,
}

impl PgnGame {
    pub fn tag(&self, name: &str) -> Option<&str> {
        self.tags.get(name).map(String::as_str)
    }
}

struct Collect {
    max_plies: usize,
}

impl Visitor for Collect {
    type Tags = HashMap<String, String>;
    type Movetext = PgnGame;
    type Output = PgnGame;

    fn begin_tags(&mut self) -> ControlFlow<PgnGame, Self::Tags> {
        ControlFlow::Continue(HashMap::new())
    }

    fn tag(&mut self, tags: &mut Self::Tags, name: &[u8], value: RawTag<'_>) -> ControlFlow<PgnGame> {
        tags.insert(
            String::from_utf8_lossy(name).into_owned(),
            String::from_utf8_lossy(&value.decode()).into_owned(),
        );
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, tags: Self::Tags) -> ControlFlow<PgnGame, PgnGame> {
        let mut error = None;
        let mut start = Chess::default();
        if let Some(v) = tags.get("Variant")
            && !["standard", "from position"].contains(&v.to_ascii_lowercase().as_str())
        {
            error = Some(format!("Unsupported variant: {v}"));
        }
        if let Some(fen) = tags.get("FEN") {
            match parse_fen(fen) {
                Some(p) => start = p,
                None => error = Some("Invalid FEN in PGN".into()),
            }
        }
        ControlFlow::Continue(PgnGame { tags, game: Game::from_start(start), error })
    }

    fn san(&mut self, g: &mut PgnGame, san: SanPlus) -> ControlFlow<PgnGame> {
        if g.error.is_none() && g.game.plies.len() < self.max_plies {
            match san.san.to_move(g.game.pos()) {
                Ok(m) => g.game.play(m),
                Err(_) => {
                    let n = g.game.pos().fullmoves();
                    g.error = Some(format!("Illegal move {san} at move {n}"));
                }
            }
        }
        ControlFlow::Continue(())
    }

    fn end_game(&mut self, g: PgnGame) -> PgnGame {
        g
    }
}

/// Calls `visit` for each game until it returns false. Variations are skipped.
pub fn for_each_game(
    input: impl io::Read,
    max_plies: usize,
    mut visit: impl FnMut(PgnGame) -> bool,
) -> io::Result<()> {
    let mut reader = Reader::new(input);
    let mut collect = Collect { max_plies };
    while let Some(game) = reader.read_game(&mut collect)? {
        if !visit(game) {
            break;
        }
    }
    Ok(())
}

pub fn first_game(text: &[u8]) -> Result<PgnGame, String> {
    let mut found = None;
    for_each_game(text, usize::MAX, |g| {
        found = Some(g);
        false
    })
    .map_err(|e| e.to_string())?;
    match found {
        Some(PgnGame { error: Some(e), .. }) => Err(e),
        Some(g) if g.game.plies.is_empty() => Err("No moves found in PGN".into()),
        Some(g) => Ok(g),
        None => Err("No game found in PGN".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_tags_moves_and_skips_variations() {
        let g = first_game(b"[White \"A\"]\n[WhiteElo \"1500\"]\n\n1. e4 {hi} (1. d4) e5 2. Nf3 *").unwrap();
        assert_eq!(g.tag("White"), Some("A"));
        assert_eq!(g.game.plies.len(), 3);
    }

    #[test]
    fn rejects_illegal_moves() {
        assert!(first_game(b"1. e4 e4 *").is_err());
    }
}
