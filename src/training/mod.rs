//! Repertoire trees, drilling and the review schedule.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use shakmaty::{Chess, Color, Move, Position};

use crate::chess::{plain_san, san_move};

const DATA: &str = include_str!("../../assets/openings.json");

#[derive(Deserialize)]
struct RawOpening {
    name: String,
    color: String,
    #[serde(default)]
    about: String,
    lines: Vec<RawLine>,
}

#[derive(Deserialize)]
struct RawLine {
    group: String,
    name: String,
    moves: String,
}

pub struct Node {
    pub san: String,
    pub note: Option<String>,
    pub children: Vec<usize>, // indexes into the tree
    pub line_ids: Vec<usize>,
}

/// `nodes[0]` is the starting position and has no move.
pub struct Tree {
    pub nodes: Vec<Node>,
}

pub struct Line {
    pub group: String,
    pub name: String,
    pub moves: Vec<Move>,
}

pub struct Opening {
    pub name: String,
    pub color: Color,
    /// One or two sentences for the opening card.
    pub about: String,
    pub lines: Vec<Line>,
    pub tree: Tree,
}

impl Opening {
    /// The moves every line starts with, at most `max` of them; at least one.
    pub fn shared_start(&self, max: usize) -> &[Move] {
        let Some(first) = self.lines.first() else { return &[] };
        let shared = self.lines.iter().fold(first.moves.len().min(max), |n, l| {
            first.moves.iter().zip(&l.moves).take(n).take_while(|(a, b)| a == b).count()
        });
        &first.moves[..shared.max(1).min(first.moves.len())]
    }

    /// Lines drilled without a mistake and not waiting for review.
    pub fn mastered(&self, progress: &OpeningProgress, now: u64) -> usize {
        (0..self.lines.len())
            .map(|l| self.line_key(l))
            .filter(|k| progress.learned.contains(k) && !progress.is_due(k, now))
            .count()
    }

    pub fn line_key(&self, line: usize) -> String {
        format!("{}/{}/{}", self.name, self.lines[line].group, self.lines[line].name)
    }

    /// Node reached by following `sans` from the start, if it is in the tree.
    pub fn node_at(&self, sans: impl IntoIterator<Item = String>) -> Option<usize> {
        sans.into_iter().try_fold(0, |node, san| {
            self.tree.nodes[node].children.iter().copied().find(|&c| self.tree.nodes[c].san == san)
        })
    }
}

/// Splits "e4{note} c6" into (san, note) pairs.
fn tokens(text: &str) -> Result<Vec<(String, Option<String>)>, String> {
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        if let Some(body) = rest.strip_prefix('{') {
            let end = body.find('}').ok_or("unclosed note")?;
            let last = out.last_mut().ok_or("note before first move")?;
            last.1 = Some(body[..end].trim().to_string());
            rest = body[end + 1..].trim_start();
        } else {
            let end = rest.find(|c: char| c.is_whitespace() || c == '{').unwrap_or(rest.len());
            out.push((rest[..end].to_string(), None));
            rest = rest[end..].trim_start();
        }
    }
    Ok(out)
}

pub fn parse(data: &str) -> Result<Vec<Opening>, String> {
    let raw: Vec<RawOpening> = serde_json::from_str(data).map_err(|e| e.to_string())?;
    raw.into_iter()
        .map(|o| {
            let color = match o.color.as_str() {
                "white" => Color::White,
                "black" => Color::Black,
                other => return Err(format!("{}: unknown colour {other}", o.name)),
            };
            let root = Node { san: String::new(), note: None, children: vec![], line_ids: vec![] };
            let mut tree = Tree { nodes: vec![root] };
            let mut lines = Vec::new();
            for (id, l) in o.lines.into_iter().enumerate() {
                let fail = |m: &str| format!("{} / {}: {m}", o.name, l.name);
                let mut pos = Chess::default();
                let (mut moves, mut node) = (vec![], 0);
                tree.nodes[0].line_ids.push(id);
                for (san, note) in tokens(&l.moves).map_err(|e| fail(&e))? {
                    let m = san_move(&pos, &san).ok_or_else(|| fail(&format!("illegal move {san}")))?;
                    let san = plain_san(&pos, m);
                    pos.play_unchecked(m);
                    let found = tree.nodes[node].children.iter().copied().find(|&c| tree.nodes[c].san == san);
                    node = match found {
                        Some(c) => c,
                        None => {
                            let c = tree.nodes.len();
                            tree.nodes.push(Node { san, note: None, children: vec![], line_ids: vec![] });
                            tree.nodes[node].children.push(c);
                            c
                        }
                    };
                    tree.nodes[node].line_ids.push(id);
                    if note.is_some() {
                        tree.nodes[node].note = note.clone();
                    }
                    moves.push(m);
                }
                lines.push(Line { group: l.group.clone(), name: l.name.clone(), moves });
            }
            Ok(Opening { name: o.name, color, about: o.about, lines, tree })
        })
        .collect()
}

pub fn load() -> Vec<Opening> {
    parse(DATA).expect("assets/openings.json is checked by tests")
}

/// Every start of every repertoire line, as space-separated SAN.
pub fn repertoire_prefixes(openings: &[Opening]) -> std::collections::HashSet<String> {
    let mut set = std::collections::HashSet::new();
    for o in openings {
        for line in &o.lines {
            let mut pos = Chess::default();
            let mut prefix = String::new();
            for &m in &line.moves {
                prefix.push_str(&plain_san(&pos, m));
                prefix.push(' ');
                set.insert(prefix.clone());
                pos.play_unchecked(m);
            }
        }
    }
    set
}

pub const INTERVAL_DAYS: [u64; 5] = [1, 3, 7, 14, 30];
const DAY: u64 = 86_400;

#[derive(Clone, Copy, Serialize, Deserialize, Default)]
pub struct Card {
    pub step: usize,
    pub due: u64, // Unix seconds
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OpeningProgress {
    pub queue: BTreeMap<String, Card>,
    /// Lines that have been drilled without a mistake at least once.
    pub learned: BTreeSet<String>,
}

impl OpeningProgress {
    pub fn failed(&mut self, key: &str, now: u64) {
        self.queue.insert(key.to_string(), Card { step: 0, due: now });
    }

    /// A clean run of a due line pushes it out, up to every 30 days.
    pub fn clean(&mut self, key: &str, now: u64) {
        self.learned.insert(key.to_string());
        let Some(card) = self.queue.get_mut(key) else { return };
        if card.due > now {
            return;
        }
        card.due = now + INTERVAL_DAYS[card.step.min(INTERVAL_DAYS.len() - 1)] * DAY;
        card.step = (card.step + 1).min(INTERVAL_DAYS.len() - 1);
    }

    pub fn is_due(&self, key: &str, now: u64) -> bool {
        self.queue.get(key).is_some_and(|c| c.due <= now)
    }
}

/// One run through a line. The app plays the opponent's moves.
pub struct Drill {
    pub opening: usize,
    pub line: usize,
    pub ply: usize,
    pub wrong: u8,
    pub dirty: bool,
}

#[derive(PartialEq, Debug)]
pub enum Attempt {
    Correct,
    Hint,
    Reveal,
}

impl Drill {
    pub fn new(opening: usize, line: usize) -> Self {
        Drill { opening, line, ply: 0, wrong: 0, dirty: false }
    }

    pub fn attempt(&mut self, expected: Move, played: Move) -> Attempt {
        if expected == played {
            self.ply += 1;
            self.wrong = 0;
            Attempt::Correct
        } else {
            self.wrong = self.wrong.saturating_add(1);
            self.dirty = true;
            if self.wrong == 1 { Attempt::Hint } else { Attempt::Reveal }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_repertoire_is_legal() {
        let all = parse(DATA).unwrap();
        assert_eq!(all.len(), 16);
        assert_eq!(all.iter().map(|o| o.lines.len()).sum::<usize>(), 168);
    }

    #[test]
    fn notes_attach_to_previous_move() {
        let t = tokens("e4{Claims the centre.} c6").unwrap();
        assert_eq!(t[0].1.as_deref(), Some("Claims the centre."));
        assert_eq!(t[1], ("c6".to_string(), None));
    }

    #[test]
    fn schedule_steps_out_to_30_days() {
        let mut p = OpeningProgress::default();
        p.clean("a", 0);
        assert!(p.queue.is_empty());
        p.failed("a", 0);
        let mut now = 0;
        for days in INTERVAL_DAYS {
            p.clean("a", now);
            assert_eq!(p.queue["a"].due, now + days * DAY);
            now += days * DAY;
        }
        p.clean("a", now);
        assert_eq!(p.queue["a"].due, now + 30 * DAY);
    }
}
