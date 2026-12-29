//! Parsing of engine output.

use crate::review::math::Score;

#[derive(Clone, Debug, PartialEq)]
pub struct PvLine {
    pub score: Score,
    pub pv: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub struct Info {
    pub multipv: usize,
    pub depth: u32,
    pub line: PvLine,
}

/// Returns None for bound scores and for lines without a score and variation.
pub fn parse_info(text: &str) -> Option<Info> {
    let mut words = text.split_whitespace();
    if words.next()? != "info" {
        return None;
    }
    let (mut multipv, mut depth, mut score, mut pv) = (1, 0, None, Vec::new());
    while let Some(w) = words.next() {
        match w {
            "string" => return None,
            "depth" => depth = words.next()?.parse().ok()?,
            "multipv" => multipv = words.next()?.parse().ok()?,
            "score" => {
                let kind = words.next()?;
                let n: i32 = words.next()?.parse().ok()?;
                score = Some(match kind {
                    "cp" => Score::Cp(n),
                    "mate" => Score::Mate(n),
                    _ => return None,
                });
            }
            "lowerbound" | "upperbound" => return None,
            "pv" => pv = words.by_ref().map(str::to_string).collect(),
            _ => {}
        }
    }
    if pv.is_empty() {
        return None;
    }
    Some(Info { multipv, depth, line: PvLine { score: score?, pv } })
}

/// Latest line per MultiPV index, in MultiPV order.
#[derive(Default)]
pub struct Lines {
    slots: Vec<Option<PvLine>>,
    pub depth: u32,
}

impl Lines {
    /// Returns true if the text changed a line.
    pub fn feed(&mut self, text: &str) -> bool {
        let Some(info) = parse_info(text) else { return false };
        if info.multipv == 0 || info.multipv > 256 {
            return false;
        }
        if self.slots.len() < info.multipv {
            self.slots.resize(info.multipv, None);
        }
        if info.multipv == 1 {
            self.depth = info.depth;
        }
        self.slots[info.multipv - 1] = Some(info.line);
        true
    }

    pub fn collect(&self) -> Vec<PvLine> {
        self.slots.iter().flatten().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Recorded from Stockfish 19.
    const OUTPUT: &[&str] = &[
        "info string Using 1 thread",
        "info depth 10 seldepth 14 multipv 1 score cp 31 nodes 5728 nps 954666 hashfull 1 tbhits 0 time 6 pv e2e4 c7c5",
        "info depth 11 seldepth 14 multipv 2 score mate -3 nodes 5728 pv d2d4",
        "info depth 12 seldepth 14 multipv 1 score cp 80 lowerbound nodes 9000 pv g1f3",
        "bestmove e2e4 ponder c7c5",
    ];

    #[test]
    fn keeps_latest_exact_line_per_index() {
        let mut lines = Lines::default();
        for l in OUTPUT {
            lines.feed(l);
        }
        let got = lines.collect();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].score, Score::Cp(31));
        assert_eq!(got[1].score, Score::Mate(-3));
        assert_eq!(lines.depth, 10);
    }

    #[test]
    fn terminal_positions_have_no_line() {
        assert_eq!(parse_info("info depth 0 score mate 0"), None);
    }
}
