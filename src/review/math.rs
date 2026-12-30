//! Expected points, move scores and labels. Pure functions.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Score {
    Cp(i32),
    Mate(i32),
} // from the side to move

pub const BASE_K: f64 = 0.00368208;

pub fn k_for(elo: u32) -> f64 {
    let t = ((elo as f64 - 600.0) / 1800.0).clamp(0.0, 1.0);
    BASE_K * (0.6 + 0.4 * t)
}

pub fn len_for(elo: u32) -> f64 {
    (1.0 + (1800.0 - elo as f64) / 4000.0).clamp(1.0, 1.3)
}

pub fn ep(score: Score, k: f64) -> f64 {
    match score {
        Score::Cp(cp) => 1.0 / (1.0 + (-k * cp as f64).exp()),
        Score::Mate(n) if n > 0 => 0.999,
        Score::Mate(_) => 0.001,
    }
}

pub fn resolve_elo(api: Option<u32>, header: Option<&str>) -> u32 {
    let valid = |e: &u32| (100..=3500).contains(e);
    api.filter(valid)
        .or_else(|| header.and_then(|h| h.trim().parse().ok()).filter(valid))
        .unwrap_or(1200)
}

pub fn move_score(loss: f64) -> f64 {
    (103.1668 * (-0.04354 * loss * 100.0).exp() - 3.1669).clamp(0.0, 100.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Label {
    Book,
    Great,
    Brilliant,
    Miss,
    Best,
    Excellent,
    Good,
    Inaccuracy,
    Mistake,
    Blunder,
}

impl Label {
    pub fn name(self) -> &'static str {
        match self {
            Label::Book => "Book",
            Label::Great => "Great",
            Label::Brilliant => "Brilliant",
            Label::Miss => "Miss",
            Label::Best => "Best",
            Label::Excellent => "Excellent",
            Label::Good => "Good",
            Label::Inaccuracy => "Inaccuracy",
            Label::Mistake => "Mistake",
            Label::Blunder => "Blunder",
        }
    }
}

pub struct MoveFacts {
    pub loss: f64,
    pub ep_before: f64,
    pub ep_after: f64,
    pub second_gap: Option<f64>, // best EP minus second-best EP
    pub is_best: bool,
    pub gives_mate: bool,
    pub sacrifice: bool,
    pub known_position: bool,
    pub repertoire: bool,
    /// The previous move's class from its loss alone.
    pub previous: Option<Label>,
}

pub fn label(m: &MoveFacts, width: f64) -> Label {
    use Label::*;
    if m.known_position || (m.repertoire && m.loss <= 0.10) {
        return Book;
    }
    if m.is_best && !m.gives_mate && m.second_gap.is_some_and(|g| g >= 0.15) {
        return Great;
    }
    if m.loss <= 0.02 && m.ep_before < 0.85 && m.ep_after >= 0.45 && !m.gives_mate && m.sacrifice {
        return Brilliant;
    }
    if matches!(m.previous, Some(Label::Mistake | Label::Blunder)) && m.loss >= 0.15 {
        return Miss;
    }
    std_class(m.loss, m.is_best, width)
}

/// The class from the expected points lost, before the special labels.
pub fn std_class(loss: f64, is_best: bool, width: f64) -> Label {
    use Label::*;
    match loss {
        l if is_best || l <= 0.0 => Best,
        l if l <= 0.02 * width => Excellent,
        l if l <= 0.05 * width => Good,
        l if l <= 0.10 * width => Inaccuracy,
        l if l <= 0.20 * width => Mistake,
        _ => Blunder,
    }
}

/// `white_win` holds White's winning chances in percent, one per position.
/// Returns accuracy for (White, Black). `movers[i]` is true if White made move i.
pub fn accuracy(white_win: &[f64], movers: &[bool], scores: &[f64]) -> (Option<f64>, Option<f64>) {
    let positions = white_win.len();
    if positions == 0 {
        return (None, None);
    }
    // The window starts at the move and is cut short at the end of the game.
    let window = (scores.len() / 10).clamp(2, 8);
    let weights: Vec<f64> = (0..scores.len())
        .map(|i| {
            let w = &white_win[i.min(positions - 1)..(i + window).min(positions)];
            let mean = w.iter().sum::<f64>() / w.len() as f64;
            let var = w.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / w.len() as f64;
            var.sqrt().clamp(0.5, 12.0)
        })
        .collect();
    let side = |white: bool| {
        let idx: Vec<usize> = (0..scores.len()).filter(|&i| movers[i] == white).collect();
        if idx.is_empty() {
            return None;
        }
        let plain = idx.iter().map(|&i| scores[i]).sum::<f64>() / idx.len() as f64;
        let total: f64 = idx.iter().map(|&i| weights[i]).sum();
        let weighted = idx.iter().map(|&i| scores[i] * weights[i]).sum::<f64>() / total;
        Some((plain + weighted) / 2.0)
    };
    (side(true), side(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_checks_from_design() {
        assert!((k_for(1200) - 0.00270).abs() < 0.00001);
        assert!((len_for(1200) - 1.15).abs() < 1e-9);
        assert!((move_score(0.0) - 100.0).abs() < 0.01);
    }

    #[test]
    fn elo_fallbacks() {
        assert_eq!(resolve_elo(Some(1500), Some("900")), 1500);
        assert_eq!(resolve_elo(Some(5), Some(" 900 ")), 900);
        assert_eq!(resolve_elo(None, Some("?")), 1200);
    }

    fn facts(loss: f64) -> MoveFacts {
        MoveFacts {
            loss,
            ep_before: 0.5,
            ep_after: 0.5 - loss,
            second_gap: None,
            is_best: false,
            gives_mate: false,
            sacrifice: false,
            known_position: false,
            repertoire: false,
            previous: None,
        }
    }

    #[test]
    fn label_bands() {
        assert_eq!(label(&facts(0.0), 1.0), Label::Best);
        assert_eq!(label(&facts(0.02), 1.0), Label::Excellent);
        assert_eq!(label(&facts(0.08), 1.0), Label::Inaccuracy);
        assert_eq!(label(&facts(0.5), 1.0), Label::Blunder);
        let mut m = facts(0.3);
        m.previous = Some(Label::Blunder);
        assert_eq!(label(&m, 1.0), Label::Miss);
    }

    #[test]
    fn perfect_game_is_100() {
        let (w, b) = accuracy(&[50.0, 50.0, 50.0], &[true, false], &[100.0, 100.0]);
        assert_eq!((w, b), (Some(100.0), Some(100.0)));
    }
}
