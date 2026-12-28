//! Settings and spaced-repetition progress, saved between restarts.
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, time::{SystemTime, UNIX_EPOCH}};

const DAY: u64 = 86_400;

#[derive(Serialize, Deserialize, Default, Clone, Copy)]
pub struct Card { pub level: u32, pub due: u64 }

#[derive(Serialize, Deserialize, Default, Clone, Copy)]
pub struct Stat { pub ok: u32, pub bad: u32, pub streak: u32 }

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Saved { pub theme: usize, pub elo: u32, pub cards: HashMap<String, Card>, pub stats: HashMap<String, Stat> }

impl Default for Saved {
    fn default() -> Self { Saved { theme: 3, elo: 1500, cards: HashMap::new(), stats: HashMap::new() } }
}

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

impl Saved {
    pub fn is_due(&self, id: &str, now: u64) -> bool { self.cards.get(id).is_some_and(|c| c.due <= now) }

    pub fn right(&mut self, opening: &str) {
        let s = self.stats.entry(opening.into()).or_default();
        s.ok += 1;
        s.streak += 1;
    }

    /// A mistake queues the line for review at once.
    pub fn wrong(&mut self, opening: &str, id: &str, now: u64) {
        let s = self.stats.entry(opening.into()).or_default();
        s.bad += 1;
        s.streak = 0;
        self.cards.insert(id.into(), Card { level: 0, due: now });
    }

    /// A clean run moves a due line up one step. Lines never missed stay unscheduled.
    pub fn clean(&mut self, id: &str, now: u64) {
        if let Some(c) = self.cards.get_mut(id).filter(|c| c.due <= now) {
            c.level += 1;
            c.due = now + [1, 3, 7, 14, 30][(c.level as usize - 1).min(4)] * DAY;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule() {
        let mut s = Saved::default();
        s.clean("a", 0);
        assert!(!s.is_due("a", 0));
        s.wrong("o", "a", 100);
        assert!(s.is_due("a", 100));
        s.clean("a", 100);
        assert_eq!(s.cards["a"].due, 100 + DAY);
        s.clean("a", 101); // not due yet, so unchanged
        assert_eq!(s.cards["a"].level, 1);
        s.clean("a", 100 + DAY);
        assert_eq!(s.cards["a"].due, 100 + 4 * DAY);
    }
}
