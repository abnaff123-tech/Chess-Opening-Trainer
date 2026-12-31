//! The board, drawn with egui's painter.

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};
use shakmaty::{Board, Chess, Color, File, Piece, Position, Rank, Role, Square};

use super::theme::{Palette, hex};
use crate::{
    sound::Cue,
    chess::{find_move, is_promotion},
    review::math::Label,
};

#[derive(Default)]
pub struct BoardState {
    /// The sound for the change just drawn, taken by the app.
    pub cue: Option<Cue>,
    pub flipped: bool,
    pub selected: Option<Square>,
    pub promotion: Option<(Square, Square)>,
    dragging: Option<Square>,
    /// Pieces as last drawn, to spot what moved.
    shown: Option<Board>,
    slide: Option<Slide>,
    /// A dragged piece is already in place, so it does not slide again.
    dropped: Option<(Square, Square)>,
}

const SLIDE_SECONDS: f64 = 0.18;

struct Slide {
    start: f64,
    change: Change,
}

/// The difference between two positions that are about one move apart.
struct Change {
    moves: Vec<(Square, Square, Piece)>,
    /// Captured pieces, still drawn until the capturing piece arrives.
    taken: Vec<(Square, Piece)>,
}

/// `None` if nothing moved or the board jumped to an unrelated position.
fn diff(old: &Board, new: &Board) -> Option<Change> {
    let changed = |s: &Square| old.piece_at(*s) != new.piece_at(*s);
    let mut left: Vec<(Square, Piece)> =
        Square::ALL.into_iter().filter(changed).filter_map(|s| Some((s, old.piece_at(s)?))).collect();
    let arrived: Vec<(Square, Piece)> =
        Square::ALL.into_iter().filter(changed).filter_map(|s| Some((s, new.piece_at(s)?))).collect();
    if arrived.len() > 2 {
        return None;
    }
    let mut moves = Vec::new();
    for &(to, piece) in &arrived {
        // The same piece, or else a pawn promoting (or a promotion being undone).
        let source = left.iter().position(|&(_, p)| p == piece).or_else(|| {
            left.iter().position(|&(_, p)| p.color == piece.color && (p.role == Role::Pawn || piece.role == Role::Pawn))
        });
        if let Some(i) = source {
            moves.push((left.remove(i).0, to, piece));
        }
    }
    if moves.is_empty() {
        return None;
    }
    // Whatever disappeared, including the pawn taken en passant.
    let mut taken = left;
    for &(_, to, piece) in &moves {
        if let Some(victim) = old.piece_at(to)
            && victim.color != piece.color
            && !taken.iter().any(|&(s, _)| s == to)
        {
            taken.push((to, victim));
        }
    }
    Some(Change { moves, taken })
}

fn cue_for(old: &Board, pos: &Chess) -> Cue {
    if pos.is_game_over() {
        Cue::GameEnd
    } else if pos.board().occupied().count() < old.occupied().count() {
        Cue::Capture
    } else {
        Cue::Move
    }
}

pub struct Arrow {
    pub from: Square,
    pub to: Square,
    pub color: Color32,
}

pub const ORANGE: Color32 = Color32::from_rgba_premultiplied(190, 110, 20, 200);
pub const BLUE: Color32 = Color32::from_rgba_premultiplied(30, 90, 170, 190);
/// The engine's other candidates; its best move is orange.
pub const OTHER: Color32 = Color32::from_rgba_premultiplied(20, 60, 110, 125);

pub struct Scene<'a> {
    pub pos: &'a Chess,
    pub last: Option<(Square, Square)>,
    pub arrows: Vec<Arrow>,
    pub hint: Option<Square>,
    /// Review annotation shown on a square.
    pub badge: Option<(Square, Label)>,
    pub interactive: bool,
}

pub fn piece_image(piece: Piece) -> egui::Image<'static> {
    macro_rules! svg {
        ($name:literal) => {
            egui::Image::from_bytes(
                concat!("bytes://", $name, ".svg"),
                include_bytes!(concat!("../../assets/pieces/", $name, ".svg")),
            )
        };
    }
    use Role::*;
    match (piece.color, piece.role) {
        (Color::White, Pawn) => svg!("wP"),
        (Color::White, Knight) => svg!("wN"),
        (Color::White, Bishop) => svg!("wB"),
        (Color::White, Rook) => svg!("wR"),
        (Color::White, Queen) => svg!("wQ"),
        (Color::White, King) => svg!("wK"),
        (Color::Black, Pawn) => svg!("bP"),
        (Color::Black, Knight) => svg!("bN"),
        (Color::Black, Bishop) => svg!("bB"),
        (Color::Black, Rook) => svg!("bR"),
        (Color::Black, Queen) => svg!("bQ"),
        (Color::Black, King) => svg!("bK"),
    }
}

/// Screen column and row of a square.
fn cell(square: Square, flipped: bool) -> (u32, u32) {
    let (f, r) = (square.file().to_u32(), square.rank().to_u32());
    if flipped { (7 - f, r) } else { (f, 7 - r) }
}

fn square_at(point: Pos2, board: Rect, flipped: bool) -> Option<Square> {
    if !board.contains(point) {
        return None;
    }
    let size = board.width() / 8.0;
    let col = ((point.x - board.left()) / size).floor().clamp(0.0, 7.0) as u32;
    let row = ((point.y - board.top()) / size).floor().clamp(0.0, 7.0) as u32;
    let (f, r) = if flipped { (7 - col, row) } else { (col, 7 - row) };
    Some(Square::from_coords(File::new(f), Rank::new(r)))
}

/// Draws the board and returns a completed move.
pub fn show(
    ui: &mut egui::Ui,
    state: &mut BoardState,
    scene: Scene<'_>,
    palette: &Palette,
) -> Option<(Square, Square, Option<Role>)> {
    let side = ui.available_width().min(ui.available_height()).max(160.0).floor();
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
    let size = side / 8.0;
    let flipped = state.flipped;
    let rect_of = |s: Square| {
        let (c, r) = cell(s, flipped);
        Rect::from_min_size(rect.min + vec2(c as f32 * size, r as f32 * size), Vec2::splat(size))
    };
    let painter = ui.painter().clone();
    if let Some((width, color)) = palette.frame {
        painter.rect_filled(rect.expand(width), 6.0, color);
    }

    for square in Square::ALL {
        let r = rect_of(square);
        let light = square.is_light();
        painter.rect_filled(r, 0.0, if light { palette.light_square } else { palette.dark_square });
        if scene.last.is_some_and(|(a, b)| a == square || b == square) {
            painter.rect_filled(r, 0.0, hex(0xffff3373));
        }
        if state.selected == Some(square) {
            painter.rect_filled(r, 0.0, hex(0xffff3380));
        }
        if scene.hint == Some(square) {
            painter.circle_stroke(r.center(), size * 0.46, Stroke::new(size * 0.07, ORANGE));
        }
        let text_color = if light { palette.dark_square } else { palette.light_square };
        let (col, row) = cell(square, flipped);
        let font = FontId::proportional(size * 0.17);
        if col == 0 {
            let at = r.left_top() + vec2(2.0, 1.0);
            painter.text(at, Align2::LEFT_TOP, square.rank().char(), font.clone(), text_color);
        }
        if row == 7 {
            let at = r.right_bottom() - vec2(2.0, 1.0);
            painter.text(at, Align2::RIGHT_BOTTOM, square.file().char(), font, text_color);
        }
    }

    // Red glow under a king in check.
    if scene.pos.is_check()
        && let Some(king) = scene.pos.board().king_of(scene.pos.turn())
    {
        let r = rect_of(king);
        super::background::glow(&painter, r.center(), Vec2::splat(size * 0.55), hex(0xff2a2aee), hex(0xe0101000));
    }

    let pointer = response.interact_pointer_pos();

    // Start a slide and pick a sound when the position changes.
    let now = ui.input(|i| i.time);
    if state.shown.as_ref() != Some(scene.pos.board()) {
        state.slide = None;
        if let Some(old) = &state.shown
            && let Some(mut change) = diff(old, scene.pos.board())
        {
            state.cue = Some(cue_for(old, scene.pos));
            if let Some(dropped) = state.dropped.take() {
                change.moves.retain(|&(from, to, _)| (from, to) != dropped);
            }
            if !change.moves.is_empty() {
                state.slide = Some(Slide { start: now, change });
            }
        }
        state.shown = Some(scene.pos.board().clone());
    }
    if state.slide.as_ref().is_some_and(|s| now - s.start >= SLIDE_SECONDS) {
        state.slide = None;
    }

    let slide = state.slide.as_ref();
    for square in Square::ALL {
        if let Some(piece) = scene.pos.board().piece_at(square)
            && state.dragging != Some(square)
            && !slide.is_some_and(|s| s.change.moves.iter().any(|m| m.1 == square))
        {
            piece_image(piece).paint_at(ui, rect_of(square));
        }
    }
    if let Some(s) = slide {
        let t = ((now - s.start) / SLIDE_SECONDS).clamp(0.0, 1.0) as f32;
        let eased = t * t * (3.0 - 2.0 * t);
        for &(square, piece) in &s.change.taken {
            // A square refilled by an undo already shows its new piece.
            if scene.pos.board().piece_at(square).is_none() || s.change.moves.iter().any(|m| m.1 == square) {
                piece_image(piece).paint_at(ui, rect_of(square));
            }
        }
        for &(from, to, piece) in &s.change.moves {
            let (a, b) = (rect_of(from), rect_of(to));
            piece_image(piece).paint_at(ui, a.translate((b.min - a.min) * eased));
        }
        ui.ctx().request_repaint();
    }

    // Legal destinations of the selected piece.
    if let Some(from) = state.selected {
        for m in scene.pos.legal_moves() {
            if m.from() == Some(from) {
                let to = crate::chess::target_square(m);
                painter.circle_filled(rect_of(to).center(), size * 0.13, Color32::from_black_alpha(46));
            }
        }
    }

    for a in &scene.arrows {
        let (from, to) = (rect_of(a.from).center(), rect_of(a.to).center());
        let dir = (to - from).normalized();
        let normal = vec2(-dir.y, dir.x);
        let neck = to - dir * size * 0.42;
        painter.line_segment([from, neck], Stroke::new(size * 0.14, a.color));
        painter.add(egui::Shape::convex_polygon(
            vec![to - dir * size * 0.08, neck + normal * size * 0.22, neck - normal * size * 0.22],
            a.color,
            Stroke::NONE,
        ));
    }

    if let Some((square, label)) = scene.badge {
        let radius = size * 0.2;
        let corner = rect_of(square).right_top().clamp(rect.min + Vec2::splat(radius), rect.max - Vec2::splat(radius));
        super::review::badge(&painter, corner, radius, label);
    }

    let mut result = None;
    if !scene.interactive {
        state.selected = None;
        state.dragging = None;
        state.promotion = None;
        return None;
    }

    let mut attempt = |state: &mut BoardState, from: Square, to: Square| {
        if is_promotion(scene.pos, from, to) {
            state.promotion = Some((from, to));
            true
        } else if find_move(scene.pos, from, to, None).is_some() {
            result = Some((from, to, None));
            true
        } else {
            false
        }
    };
    let own = |s: Square| scene.pos.board().piece_at(s).is_some_and(|p| p.color == scene.pos.turn());
    let under = pointer.and_then(|p| square_at(p, rect, flipped));

    if state.promotion.is_none() {
        if response.drag_started()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin()).and_then(|p| square_at(p, rect, flipped))
            && own(origin)
        {
            state.dragging = Some(origin);
            state.selected = Some(origin);
        }
        if response.drag_stopped()
            && let Some(from) = state.dragging.take()
            && let Some(to) = under
            && attempt(state, from, to)
        {
            state.dropped = Some((from, to));
            state.selected = None;
        }
        if response.clicked()
            && let Some(to) = under
        {
            let selected = state.selected;
            match selected {
                Some(from) if from != to && attempt(state, from, to) => state.selected = None,
                Some(from) if from == to => state.selected = None,
                _ => state.selected = own(to).then_some(to),
            }
        }
    }

    if let Some(from) = state.dragging
        && let Some(p) = pointer
        && let Some(piece) = scene.pos.board().piece_at(from)
    {
        piece_image(piece).paint_at(ui, Rect::from_center_size(pos2(p.x, p.y), Vec2::splat(size)));
    }

    if let Some((from, to)) = state.promotion {
        let mut open = true;
        egui::Window::new("Promote to")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    for role in [Role::Queen, Role::Rook, Role::Bishop, Role::Knight] {
                        let image = piece_image(role.of(scene.pos.turn())).fit_to_exact_size(Vec2::splat(56.0));
                        if ui.add(egui::Button::image(image)).clicked() {
                            result = Some((from, to, Some(role)));
                        }
                    }
                });
            });
        if !open || result.is_some() {
            state.promotion = None;
            state.selected = None;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(fen: &str, uci: &str) -> Change {
        let old = crate::chess::parse_fen(fen).unwrap();
        let mut new = old.clone();
        new.play_unchecked(crate::chess::uci_move(&old, uci).unwrap());
        diff(old.board(), new.board()).unwrap()
    }

    #[test]
    fn moves_are_recognised_for_sliding() {
        let castle = change("4k3/8/8/8/8/8/8/4K2R w K - 0 1", "e1g1");
        assert_eq!(castle.moves.len(), 2);
        let en_passant = change("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "e5d6");
        assert_eq!(en_passant.taken[0].0, Square::D5);
        let promotion = change("4k3/P7/8/8/8/8/8/4K3 w - - 0 1", "a7a8q");
        assert_eq!((promotion.moves[0].0, promotion.moves[0].1), (Square::A7, Square::A8));
    }

    #[test]
    fn moves_get_the_right_sound() {
        let cue = |fen: &str, uci: &str| {
            let old = crate::chess::parse_fen(fen).unwrap();
            let mut new = old.clone();
            new.play_unchecked(crate::chess::uci_move(&old, uci).unwrap());
            cue_for(old.board(), &new)
        };
        assert_eq!(cue("4k3/8/8/8/8/8/8/4K2R w K - 0 1", "e1g1"), Cue::Move);
        assert_eq!(cue("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "e5d6"), Cue::Capture);
        assert_eq!(cue("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", "a1a8"), Cue::GameEnd);
    }

    #[test]
    fn screen_cells_map_back_to_squares() {
        let board = Rect::from_min_size(pos2(10.0, 10.0), Vec2::splat(400.0));
        for flipped in [false, true] {
            for s in Square::ALL {
                let (c, r) = cell(s, flipped);
                let point = board.min + vec2(c as f32 * 50.0 + 25.0, r as f32 * 50.0 + 25.0);
                assert_eq!(square_at(point, board, flipped), Some(s));
            }
        }
    }
}
