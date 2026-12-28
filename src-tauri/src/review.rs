//! Game-review maths: Expected Points, move classification and accuracy.
//! A direct port of review_math.js. Engine scores are from the side to move's point of view.

use serde::{Deserialize, Serialize};
use shakmaty::{fen::Fen, uci::UciMove, CastlingMode, Chess, Color, Move, Position as _, Role};

const K: f64 = 0.00368208;
const MATE_EP: f64 = 0.999;
const GREAT: f64 = 0.15;
const MISS: f64 = 0.15;
const EXCELLENT: f64 = 0.02;
const GOOD: f64 = 0.05;
const INACCURACY: f64 = 0.10;
const MISTAKE: f64 = 0.20;

#[derive(Deserialize)]
pub struct Game {
    pub ucis: Vec<String>,
    pub fens: Vec<String>,
    pub positions: Vec<Position>,
    pub book: Vec<Book>,
    #[serde(default)]
    pub elo: Option<Elo>,
}

#[derive(Deserialize, Default)]
pub struct Position {
    pub turn: String,
    pub over: Option<String>,
    pub lines: Vec<Line>,
}

#[derive(Deserialize)]
pub struct Line {
    #[serde(default)]
    pub cp: f64,
    pub mate: Option<i32>,
    #[serde(default)]
    pub pv: Vec<String>,
}

#[derive(Deserialize, Default)]
pub struct Book {
    #[serde(default)]
    pub eco: bool,
    #[serde(default)]
    pub rep: bool,
}

#[derive(Deserialize, Serialize, Default, Clone, Copy)]
pub struct Elo {
    pub w: Option<f64>,
    pub b: Option<f64>,
}

#[derive(Serialize)]
pub struct Review {
    pub moves: Vec<Rated>,
    pub accuracy: Sides,
    pub elo: Ratings,
}

#[derive(Serialize)]
pub struct Ratings {
    pub w: i64,
    pub b: i64,
}

#[derive(Serialize)]
pub struct Sides {
    pub w: Option<Accuracy>,
    pub b: Option<Accuracy>,
}

#[derive(Serialize)]
pub struct Accuracy {
    pub mean: f64,
    pub weighted: f64,
    pub blended: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rated {
    pub mover: char,
    pub ep_before: f64,
    pub ep_after: f64,
    pub ep_loss: f64,
    pub best: Option<String>,
    pub is_best: bool,
    pub std: &'static str,
    pub cls: &'static str,
    pub score: f64,
}

fn elo_or_default(v: Option<f64>) -> i64 {
    v.map(|v| v.trunc() as i64).filter(|v| (100..=3500).contains(v)).unwrap_or(1200)
}

fn k_for(elo: i64) -> f64 {
    K * (0.6 + 0.4 * (elo as f64 - 600.0) / 1800.0).clamp(0.6, 1.0)
}

fn leniency(elo: i64) -> f64 {
    (1.0 + (1800.0 - elo as f64) / 4000.0).clamp(1.0, 1.3)
}

fn ep(line: &Line, k: f64) -> f64 {
    match line.mate {
        Some(m) if m > 0 => MATE_EP,
        Some(_) => 1.0 - MATE_EP,
        None => 1.0 / (1.0 + (-k * line.cp).exp()),
    }
}

fn position_ep(p: &Position, k: f64) -> Result<f64, String> {
    match p.over.as_deref() {
        Some("mate") => Ok(0.0),
        Some("draw") => Ok(0.5),
        _ => p.lines.first().map(|l| ep(l, k)).ok_or_else(|| "missing engine line".into()),
    }
}

fn standard_class(loss: f64, best: bool, l: f64) -> &'static str {
    match loss {
        x if best || x == 0.0 => "best",
        x if x <= EXCELLENT * l => "excellent",
        x if x <= GOOD * l => "good",
        x if x <= INACCURACY * l => "inaccuracy",
        x if x <= MISTAKE * l => "mistake",
        _ => "blunder",
    }
}

fn value(role: Role) -> i32 {
    match role {
        Role::Pawn => 1,
        Role::Knight | Role::Bishop => 3,
        Role::Rook => 5,
        Role::Queen => 9,
        Role::King => 0,
    }
}

fn parse(fen: &str) -> Option<Chess> {
    fen.parse::<Fen>().ok()?.into_position(CastlingMode::Standard).ok()
}

fn material(pos: &Chess, side: Color) -> i32 {
    pos.board()
        .clone()
        .into_iter()
        .map(|(_, p)| if p.color == side { value(p.role) } else { -value(p.role) })
        .sum()
}

fn play_uci(pos: &mut Chess, uci: &str) -> Option<Move> {
    let m = uci.parse::<UciMove>().ok()?.to_move(pos).ok()?;
    pos.play_unchecked(&m);
    Some(m)
}

/// Static exchange evaluation: what the side to move wins by starting captures on the target square.
fn see(pos: &Chess, square: shakmaty::Square, depth: u8) -> i32 {
    if depth == 0 {
        return 0;
    }
    // Cheapest attacker first; ties follow the JavaScript version (a8..h1, queen promotion first).
    let key = |m: &Move| {
        let from = m.from().map_or(0, |s| (7 - s.rank() as u32) * 8 + s.file() as u32);
        let cost = if m.role() == Role::King { 99 } else { value(m.role()) };
        (cost, from, m.promotion().map_or(0, |r| 9 - value(r)), m.promotion() == Some(Role::Knight))
    };
    let capture = pos
        .legal_moves()
        .into_iter()
        .filter(|m| m.to() == square && m.is_capture())
        .min_by_key(key);
    let Some(m) = capture else { return 0 };
    let gain = m.capture().map_or(0, value);
    let mut next = pos.clone();
    next.play_unchecked(&m);
    (gain - see(&next, square, depth - 1)).max(0)
}

/// The engine's reply captures, the exchange is lost on that square, and the material stays down.
fn is_sacrifice(before: &str, after: &str, pv: &[String], side: Color) -> bool {
    let (Some(start), Some(after), Some(first)) = (parse(before), parse(after), pv.first()) else {
        return false;
    };
    let mut reply = after.clone();
    let Some(m) = play_uci(&mut reply, first) else { return false };
    if !m.is_capture() || see(&after, m.to(), 10) < 2 {
        return false;
    }
    let mut line = after;
    for uci in pv.iter().take(8) {
        match play_uci(&mut line, uci) {
            Some(m) if m.is_capture() => {}
            _ => break,
        }
    }
    material(&start, side) - material(&line, side) >= 2
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len().max(1) as f64
}

pub fn classify(g: &Game) -> Result<Review, String> {
    let n = g.ucis.len();
    if g.positions.len() != n + 1 || g.fens.len() != n + 1 {
        return Err("positions do not match moves".into());
    }
    let elo = g.elo.unwrap_or_default();
    let elo = Ratings { w: elo_or_default(elo.w), b: elo_or_default(elo.b) };
    let p = &g.positions;

    let mut moves: Vec<Rated> = Vec::with_capacity(n);
    for i in 0..n {
        let mover = if i % 2 == 0 { 'w' } else { 'b' };
        let rating = if mover == 'w' { elo.w } else { elo.b };
        let (k, l) = (k_for(rating), leniency(rating));
        if !p[i].turn.starts_with(mover) || p[i + 1].turn.starts_with(mover) {
            return Err(format!("side-to-move mismatch at ply {i}"));
        }
        let first = p[i].lines.first();
        let best = first.and_then(|x| x.pv.first()).cloned();
        let is_best = best.as_deref() == Some(g.ucis[i].as_str());
        let ep_before = position_ep(&p[i], k)?;
        let ep_after = 1.0 - position_ep(&p[i + 1], k)?;
        let ep_loss = if is_best { 0.0 } else { (ep_before - ep_after).max(0.0) };
        let std = standard_class(ep_loss, is_best, l);

        let book = g.book.get(i).map_or((false, false), |b| (b.eco, b.rep));
        let book = book.0 || (book.1 && ep_loss <= INACCURACY);
        let finisher = p[i + 1].over.as_deref() == Some("mate")
            || first.is_some_and(|x| x.mate == Some(1));
        let great = is_best
            && !finisher
            && matches!((first, p[i].lines.get(1)), (Some(a), Some(b)) if ep(a, k) - ep(b, k) >= GREAT);
        let brilliant = !book
            && !great
            && ep_loss <= 0.02
            && ep_before < 0.85
            && ep_after >= 0.45
            && !finisher
            && p[i + 1].lines.first().is_some_and(|x| {
                let side = if mover == 'w' { Color::White } else { Color::Black };
                is_sacrifice(&g.fens[i], &g.fens[i + 1], &x.pv, side)
            });
        let miss = i > 0 && matches!(moves[i - 1].std, "mistake" | "blunder") && ep_loss >= MISS;
        let cls = if book {
            "book"
        } else if great {
            "great"
        } else if brilliant {
            "brilliant"
        } else if miss {
            "miss"
        } else {
            std
        };
        let score = (103.1668 * (-0.04354 * (ep_loss * 100.0)).exp() - 3.1669).clamp(0.0, 100.0);
        moves.push(Rated { mover, ep_before, ep_after, ep_loss, best, is_best, std, cls, score });
    }

    // Accuracy: blend of a volatility-weighted mean and the plain mean.
    let mut series = Vec::with_capacity(p.len());
    for x in p {
        let e = position_ep(x, K)?;
        series.push(if x.turn == "w" { e } else { 1.0 - e } * 100.0);
    }
    let window = (n / 10).clamp(2, 8);
    let weight = |i: usize| {
        let w = &series[i..(i + window).min(series.len())];
        let mu = mean(w);
        let squares: Vec<f64> = w.iter().map(|x| (x - mu).powi(2)).collect();
        mean(&squares).sqrt().clamp(0.5, 12.0)
    };
    let side = |colour: char| {
        let (scores, weights): (Vec<f64>, Vec<f64>) = moves
            .iter()
            .enumerate()
            .filter(|(_, m)| m.mover == colour)
            .map(|(i, m)| (m.score, weight(i)))
            .unzip();
        if scores.is_empty() {
            return None;
        }
        let plain = mean(&scores);
        let weighted = scores.iter().zip(&weights).map(|(s, w)| s * w).sum::<f64>()
            / weights.iter().sum::<f64>();
        Some(Accuracy { mean: plain, weighted, blended: (plain + weighted) / 2.0 })
    };
    let accuracy = Sides { w: side('w'), b: side('b') };
    Ok(Review { moves, accuracy, elo })
}
