//! Static exchange evaluation and real-sacrifice detection.

use shakmaty::{Chess, Color, Move, Position, Role, Square};

pub fn value(role: Role) -> i32 {
    match role {
        Role::Pawn => 1,
        Role::Knight | Role::Bishop => 3,
        Role::Rook => 5,
        Role::Queen => 9,
        Role::King => 100,
    }
}

/// Best material the side to move can win by capturing on `square`, never below 0.
pub fn see(pos: &Chess, square: Square) -> i32 {
    let cheapest = pos
        .legal_moves()
        .into_iter()
        .filter(|m| m.to() == square && m.is_capture())
        .min_by_key(|m| value(m.role()));
    let Some(m) = cheapest else { return 0 };
    let gained = m.capture().map_or(0, value);
    let mut next = pos.clone();
    next.play_unchecked(m);
    (gained - see(&next, square)).max(0)
}

fn balance(pos: &Chess, side: Color) -> i32 {
    let board = pos.board();
    Role::ALL
        .into_iter()
        .filter(|&r| r != Role::King)
        .map(|r| {
            let count = |c: Color| (board.by_role(r) & board.by_color(c)).count() as i32;
            value(r) * (count(side) - count(!side))
        })
        .sum()
}

/// `before` is the position before `played`; `reply_pv` is the engine line after it.
pub fn is_sacrifice(before: &Chess, played: Move, reply_pv: &[Move]) -> bool {
    let mover = before.turn();
    let mut after = before.clone();
    after.play_unchecked(played);
    let Some(&reply) = reply_pv.first() else { return false };
    if !reply.is_capture() || !after.is_legal(reply) {
        return false;
    }
    let mut next = after.clone();
    next.play_unchecked(reply);
    let mut loss = reply.capture().map_or(0, value) - see(&next, reply.to());
    if reply.to() == played.to() {
        loss -= played.capture().map_or(0, value);
    }
    if loss < 2 {
        return false;
    }
    let mut line = after;
    for &m in reply_pv.iter().take(8) {
        if !m.is_capture() || !line.is_legal(m) {
            break;
        }
        line.play_unchecked(m);
    }
    balance(&line, mover) < balance(before, mover)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chess::{parse_fen, uci_move};

    fn check(fen: &str, played: &str, reply: &str) -> bool {
        let pos = parse_fen(fen).unwrap();
        let m = uci_move(&pos, played).unwrap();
        let mut after = pos.clone();
        after.play_unchecked(m);
        let r = uci_move(&after, reply).unwrap();
        is_sacrifice(&pos, m, &[r])
    }

    #[test]
    fn hanging_a_knight_for_a_pawn() {
        // Nxe5 takes a pawn defended by the d6 pawn.
        assert!(check("4k3/8/3p4/4p3/8/5N2/8/4K3 w - - 0 1", "f3e5", "d6e5"));
    }

    #[test]
    fn even_trade_is_not_a_sacrifice() {
        assert!(!check("4k3/8/3p4/4n3/8/5N2/8/4K3 w - - 0 1", "f3e5", "d6e5"));
    }
}
