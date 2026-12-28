#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use eframe::egui::{self, vec2, Color32, Rect, Sense};
use shakmaty::{fen::Fen, san::{San, SanPlus}, uci::UciMove, CastlingMode, Chess, Color, EnPassantMode, Move, Position, Role, Square};
use std::{io::{BufRead, BufReader, Write}, process::{Child, ChildStdin, Command, Stdio}, sync::mpsc, time::{Duration, Instant}};

mod analysis;
mod progress;
#[allow(dead_code)] // some fields are only read by the Tauri build
mod review;
use analysis::Reviewer;
use progress::{now, Saved};

const LINES: &str = include_str!("../assets/lines.txt");
/// name, light square, dark square, background
const THEMES: [(&str, u32, u32, u32); 5] = [("Default", 0xeeeed2, 0x769656, 0x312e2b), ("Sakura", 0xf6dce8, 0x8a5a9e, 0x2b1650),
    ("Matchday", 0xd8ead0, 0x2e7d42, 0x10502a), ("Bleach", 0xd9d5cf, 0x8c2f36, 0x131a1c), ("Frost", 0xdde9f3, 0x4f7fa8, 0x0d2444)];
fn rgb(c: u32) -> Color32 { Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8) }

#[derive(PartialEq, Clone, Copy)]
enum Mode { Menu, Free, Bot, Pass, Learn, Drill }

struct Engine { child: Child, input: ChildStdin, output: mpsc::Receiver<String>, pending: u32 }
impl Engine {
    fn start(ctx: egui::Context) -> Option<Engine> {
        let name = if cfg!(windows) { "stockfish.exe" } else { "stockfish" };
        let beside = std::env::current_exe().ok()?.parent()?.join(name);
        let path = if beside.exists() { beside } else { std::path::Path::new("../src-tauri/engine").join(name) };
        let mut command = Command::new(path);
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        let mut child = command.spawn().ok()?;
        let (tx, output) = mpsc::channel();
        let stdout = child.stdout.take()?;
        std::thread::spawn(move || for line in BufReader::new(stdout).lines().map_while(Result::ok) { let _ = tx.send(line); ctx.request_repaint(); });
        let input = child.stdin.take()?;
        Some(Engine { child, input, output, pending: 0 })
    }
    fn send(&mut self, s: &str) { let _ = writeln!(self.input, "{s}"); }
}
impl Drop for Engine { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }

struct App {
    mode: Mode, saved: Saved, missed: bool, errors: bool, confirm_clear: bool, history: Vec<Move>, redo: Vec<Move>, selected: Option<Square>, flipped: bool,
    engine: Option<Engine>, analyse: bool, eval: String, searched: String, side: Color,
    line: usize, reply_at: Option<Instant>, message: String,
    /// The mode the menu was opened from, and the Free play game kept while elsewhere.
    back: Mode, free: (Vec<Move>, Vec<Move>), reviewer: Option<Reviewer>,
}

fn line_id(i: usize) -> String { let l = lines()[i]; format!("{}:{}", l[0], l[2]) }

fn lines() -> Vec<[&'static str; 3]> { LINES.lines().filter_map(|l| { let mut p = l.split('|'); Some([p.next()?, p.next()?, p.next()?]) }).collect() }

impl App {
    fn position(&self) -> Chess {
        let mut p = Chess::default();
        for m in &self.history { p.play_unchecked(m); }
        p
    }
    fn new() -> App {
        App { mode: Mode::Menu, saved: Saved::default(), missed: false, errors: false, confirm_clear: false, history: vec![], redo: vec![], selected: None, flipped: false, engine: None,
            analyse: false, eval: String::new(), searched: String::new(), side: Color::White, line: 0,
            reply_at: None, message: String::new(), back: Mode::Menu, free: (vec![], vec![]), reviewer: None }
    }
    /// Show the menu without disturbing the game underneath.
    fn menu(&mut self) { if self.mode != Mode::Menu { self.back = self.mode; self.mode = Mode::Menu; self.selected = None; }
        if self.reviewer.as_ref().is_some_and(|r| r.result.is_none()) { self.reviewer = None; } }
    /// Leave the menu: resume the same section, or open another one.
    fn go(&mut self, mode: Mode) {
        if mode == self.back { self.mode = mode; } else { self.mode = self.back; self.open(mode); self.back = mode; }
    }
    fn new_game(&mut self) {
        if self.mode == Mode::Free { self.history.clear(); self.redo.clear(); self.reviewer = None; }
        self.open(self.mode);
    }
    fn open(&mut self, mode: Mode) {
        if self.mode == Mode::Free { self.free = (std::mem::take(&mut self.history), std::mem::take(&mut self.redo)); }
        self.mode = mode; self.history.clear(); self.redo.clear(); self.selected = None; self.reply_at = None; self.missed = false; self.errors = false; self.confirm_clear = false;
        self.analyse = false; self.eval.clear(); self.searched.clear(); self.message.clear(); self.engine = None;
        self.flipped = mode == Mode::Bot && self.side == Color::Black;
        if mode == Mode::Free { (self.history, self.redo) = std::mem::take(&mut self.free); }
        if matches!(mode, Mode::Learn | Mode::Drill) {
            let opening = lines()[self.line][0];
            self.flipped = ["caro", "kid", "scan", "najd", "fren", "slav", "nimz"].contains(&opening);
            if self.flipped { self.reply_at = Some(Instant::now() + Duration::from_millis(600)); }
        }
    }
    /// The next move of the chosen opening line, if we are still on it.
    fn book(&self) -> Option<Move> {
        let san = lines()[self.line][2].split(' ').nth(self.history.len())?;
        san.trim_end_matches(['+', '#']).parse::<San>().ok()?.to_move(&self.position()).ok()
    }
    fn play(&mut self, m: Move) {
        self.history.push(m); self.redo.clear(); self.selected = None; self.message.clear();
        if self.mode == Mode::Drill && self.book().is_none() && !self.errors { self.saved.clean(&line_id(self.line), now()); }
    }
    /// Is this move played at this point by any line of the current opening?
    fn other_book_move(&self, m: &Move) -> bool {
        let mut p = self.position();
        let san = SanPlus::from_move_and_play_unchecked(&mut p, m).to_string();
        let mut p = Chess::default();
        let mut wanted: Vec<String> = self.history.iter().map(|m| SanPlus::from_move_and_play_unchecked(&mut p, m).to_string()).collect();
        wanted.push(san);
        let all = lines();
        all.iter().filter(|l| l[0] == all[self.line][0]).any(|l| {
            let mut book = l[2].split(' ');
            wanted.iter().all(|m| book.next().is_some_and(|b| b.trim_end_matches(['+', '#']) == m.trim_end_matches(['+', '#'])))
        })
    }
    fn attempt(&mut self, from: Square, to: Square) {
        let pos = self.position();
        if self.mode == Mode::Bot && pos.turn() != self.side { return; }
        let found = pos.legal_moves().into_iter().find(|m| {
            let UciMove::Normal { from: f, to: t, promotion } = m.to_uci(CastlingMode::Standard) else { return false };
            f == from && t == to && matches!(promotion, None | Some(Role::Queen))
        });
        let Some(m) = found else { return };
        if matches!(self.mode, Mode::Learn | Mode::Drill) {
            let opening = lines()[self.line][0];
            if self.book().as_ref() != Some(&m) {
                let other = self.other_book_move(&m);
                if self.mode == Mode::Drill && !other {
                    self.saved.wrong(opening, &line_id(self.line), now());
                    self.missed = true; self.errors = true;
                }
                self.message = if other { "That is a book move from another line.".into() } else { "Not the book move. Try again.".into() };
                self.selected = None; return;
            }
            if self.mode == Mode::Drill && !self.missed { self.saved.right(opening); }
            self.missed = false;
            self.reply_at = Some(Instant::now() + Duration::from_millis(600));
        }
        self.play(m);
    }
    /// For each move played: is the game still inside one of the opening lines?
    fn in_repertoire(&self) -> Vec<bool> {
        let mut p = Chess::default();
        let played: Vec<String> = self.history.iter().map(|m| SanPlus::from_move_and_play_unchecked(&mut p, m).to_string()).collect();
        let all = lines();
        (1..=played.len()).map(|n| all.iter().any(|l| {
            let mut book = l[2].split(' ');
            played[..n].iter().all(|m| book.next().is_some_and(|b| b.trim_end_matches(['+', '#']) == m.trim_end_matches(['+', '#'])))
        })).collect()
    }
    fn progress_panel(&mut self, ui: &mut egui::Ui) {
        let (all, time) = (lines(), now());
        let stat = self.saved.stats.get(all[self.line][0]).copied().unwrap_or_default();
        let accuracy = if stat.ok + stat.bad == 0 { "-".into() } else { format!("{}%", 100 * stat.ok / (stat.ok + stat.bad)) };
        let due: Vec<usize> = (0..all.len()).filter(|&i| all[i][0] == all[self.line][0] && self.saved.is_due(&line_id(i), time)).collect();
        ui.label(format!("Accuracy {accuracy} | Streak {} | Review due {}", stat.streak, due.len()));
        if let Some(&next) = due.iter().find(|&&i| i != self.line).or(due.first()) {
            if ui.button("Drill a due line").clicked() { self.line = next; self.open(Mode::Drill); }
        }
        if ui.button(if self.confirm_clear { "Click again to clear" } else { "Clear saved progress" }).clicked() {
            if self.confirm_clear { self.saved.cards.clear(); self.saved.stats.clear(); }
            self.confirm_clear = !self.confirm_clear;
        }
    }
    fn review_panel(&mut self, ui: &mut egui::Ui) {
        let Some(r) = &self.reviewer else {
            if !self.history.is_empty() && ui.button("Review game").clicked() {
                self.analyse = false;
                self.reviewer = Some(Reviewer::new(ui.ctx().clone(), &self.history, self.in_repertoire()));
            }
            return;
        };
        match &r.result {
            None => { ui.label(format!("Analysing position {} of {}", r.done() + 1, r.game.fens.len())); }
            Some(Err(e)) => { ui.label(e); }
            Some(Ok(review)) => {
                let show = |a: &Option<review::Accuracy>| a.as_ref().map_or("-".into(), |a| format!("{:.0}%", a.blended));
                ui.label(format!("Accuracy: White {}, Black {}", show(&review.accuracy.w), show(&review.accuracy.b)));
            }
        }
        if ui.button(if r.result.is_none() { "Cancel review" } else { "Clear review" }).clicked() { self.reviewer = None; }
    }
    fn drive_engine(&mut self, ctx: &egui::Context) {
        let pos = self.position();
        let bot = self.mode == Mode::Bot && pos.turn() != self.side && !pos.is_game_over();
        if !(bot || (self.mode == Mode::Free && self.analyse)) { return; }
        if self.engine.is_none() {
            self.engine = Engine::start(ctx.clone());
            if self.engine.is_none() { self.message = "Stockfish was not found.".into(); return; }
        }
        let fen = Fen::from_position(pos.clone(), EnPassantMode::Legal).to_string();
        let engine = self.engine.as_mut().unwrap();
        if fen != self.searched {
            if engine.pending > 0 { engine.send("stop"); }
            engine.send(&format!("setoption name UCI_LimitStrength value {bot}"));
            engine.send(&format!("setoption name UCI_Elo value {}", self.saved.elo));
            engine.send(&format!("position fen {fen}"));
            engine.send(if bot { "go movetime 800" } else { "go depth 18" });
            engine.pending += 1; self.searched = fen; self.eval.clear();
        }
        let mut reply = None;
        while let Ok(line) = engine.output.try_recv() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let after = |key| words.iter().position(|w| *w == key).and_then(|i| words.get(i + 1));
            if words.first() == Some(&"bestmove") {
                engine.pending = engine.pending.saturating_sub(1);
                if engine.pending == 0 && bot { reply = words.get(1).map(|s| s.to_string()); }
            } else if engine.pending == 1 {
                let sign = if pos.turn() == Color::White { 1 } else { -1 };
                let number = |key| after(key).and_then(|v| v.parse::<i32>().ok()).map(|v| v * sign);
                if let Some(d) = after("depth") {
                    if let Some(cp) = number("cp") { self.eval = format!("{:+.2}  depth {d}", cp as f32 / 100.0); }
                    if let Some(n) = number("mate") { self.eval = format!("Mate in {n}  depth {d}"); }
                }
            }
        }
        if let Some(m) = reply.and_then(|s| s.parse::<UciMove>().ok()).and_then(|u| u.to_move(&pos).ok()) { self.play(m); ctx.request_repaint(); }
    }
    fn board(&mut self, ui: &mut egui::Ui) {
        let size = ui.available_width().min(ui.available_height()).max(240.0);
        let (area, response) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
        let cell = size / 8.0;
        let square_at = |p: egui::Pos2| {
            if !area.contains(p) { return None; }
            let (x, y) = (((p.x - area.left()) / cell).min(7.0) as u32, ((p.y - area.top()) / cell).min(7.0) as u32);
            let (file, rank) = if self.flipped { (7 - x, y) } else { (x, 7 - y) };
            Some(Square::new(rank * 8 + file))
        };
        let pointer = response.interact_pointer_pos().and_then(square_at);
        let pos = self.position();
        let hint = if self.mode == Mode::Learn && self.reply_at.is_none() { self.book() } else { None };
        for i in 0..64u32 {
            let square = Square::new(i);
            let (mut x, mut y) = (i % 8, 7 - i / 8);
            if self.flipped { x = 7 - x; y = 7 - y; }
            let rect = Rect::from_min_size(area.min + vec2(x as f32, y as f32) * cell, vec2(cell, cell));
            let theme = THEMES[self.saved.theme];
            ui.painter().rect_filled(rect, 0.0, rgb(if (i % 8 + i / 8) % 2 == 1 { theme.1 } else { theme.2 }));
            if self.selected == Some(square) || hint.as_ref().is_some_and(|m| m.from() == Some(square) || m.to() == square) {
                ui.painter().rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(255, 230, 60, 130));
            }
            if let Some(piece) = pos.board().piece_at(square) {
                macro_rules! art { ($n:literal) => { egui::include_image!(concat!("../assets/", $n, ".svg")) }; }
                let source = match (piece.color, piece.role) {
                    (Color::White, Role::Pawn) => art!("wp"), (Color::White, Role::Knight) => art!("wn"), (Color::White, Role::Bishop) => art!("wb"),
                    (Color::White, Role::Rook) => art!("wr"), (Color::White, Role::Queen) => art!("wq"), (Color::White, Role::King) => art!("wk"),
                    (Color::Black, Role::Pawn) => art!("bp"), (Color::Black, Role::Knight) => art!("bn"), (Color::Black, Role::Bishop) => art!("bb"),
                    (Color::Black, Role::Rook) => art!("br"), (Color::Black, Role::Queen) => art!("bq"), (Color::Black, Role::King) => art!("bk"),
                };
                egui::Image::new(source).paint_at(ui, rect);
            }
        }
        // Click a piece then a square, or drag it there.
        if let Some(square) = pointer {
            let own = pos.board().color_at(square) == Some(pos.turn());
            if response.drag_started() || response.clicked() {
                if own { self.selected = Some(square); } else if let Some(from) = self.selected { self.attempt(from, square); }
            } else if response.drag_stopped() {
                if let Some(from) = self.selected.filter(|f| *f != square) { self.attempt(from, square); }
            }
        }
    }
    fn panel(&mut self, ui: &mut egui::Ui) {
        if ui.button("☰ Menu").clicked() { self.menu(); return; }
        let pos = self.position();
        ui.heading(if pos.is_checkmate() { "Checkmate" } else if pos.is_game_over() { "Draw" } else if pos.turn() == Color::White { "White to move" } else { "Black to move" });
        ui.label(&self.message);
        match self.mode {
            Mode::Free => { self.review_panel(ui); ui.checkbox(&mut self.analyse, "Engine on"); if self.analyse { ui.label(&self.eval); } else { self.searched.clear(); } }
            Mode::Bot => {
                ui.add(egui::Slider::new(&mut self.saved.elo, 1320..=3190).text("Elo"));
                if ui.button("Switch sides (new game)").clicked() { self.side = !self.side; self.open(Mode::Bot); }
            }
            Mode::Learn | Mode::Drill => {
                let all = lines();
                let mut chosen = self.line;
                egui::ComboBox::from_id_salt("line").width(230.0).selected_text(format!("{} · {}", all[chosen][0], all[chosen][1]))
                    .show_ui(ui, |ui| for (i, l) in all.iter().enumerate() { ui.selectable_value(&mut chosen, i, format!("{} · {}", l[0], l[1])); });
                if chosen != self.line { self.line = chosen; self.open(self.mode); }
                ui.horizontal(|ui| {
                    if ui.selectable_label(self.mode == Mode::Learn, "Learn").clicked() { self.open(Mode::Learn); }
                    if ui.selectable_label(self.mode == Mode::Drill, "Drill").clicked() { self.open(Mode::Drill); }
                });
                if self.book().is_none() { ui.label("Line complete."); }
                self.progress_panel(ui);
            }
            _ => {}
        }
        ui.horizontal(|ui| {
            if ui.button("New game").clicked() { self.new_game(); }
            if ui.button("Flip board").clicked() { self.flipped = !self.flipped; }
            if matches!(self.mode, Mode::Free | Mode::Pass) {
                if ui.button("Undo").clicked() { if let Some(m) = self.history.pop() { self.redo.push(m); } }
                if ui.button("Forward").clicked() { if let Some(m) = self.redo.pop() { self.history.push(m); } }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut p = Chess::default();
            let mut text = String::new();
            for (i, m) in self.history.iter().enumerate() {
                if i % 2 == 0 { text += &format!("\n{}. ", i / 2 + 1); }
                text += &format!("{}", SanPlus::from_move_and_play_unchecked(&mut p, m));
                // Ratings show only while the moves match the reviewed game.
                if let Some(Reviewer { game, result: Some(Ok(review)), .. }) = self.reviewer.as_ref().filter(|_| self.mode == Mode::Free) {
                    let same = game.ucis.get(..=i).is_some_and(|u| u.iter().zip(&self.history).all(|(u, m)| *u == m.to_uci(CastlingMode::Standard).to_string()));
                    if let Some(rated) = review.moves.get(i).filter(|_| same) { text += &format!(" ({})", rated.cls); }
                }
                text += "  ";
            }
            ui.label(text.trim_start());
        });
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) { eframe::set_value(storage, eframe::APP_KEY, &self.saved); }
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = rgb(THEMES[self.saved.theme].3);
        ctx.set_visuals(visuals);
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.mode != Mode::Menu { self.menu(); } else if self.back != Mode::Menu { self.mode = self.back; }
        }
        if let Some(at) = self.reply_at.filter(|_| self.mode != Mode::Menu) {
            if Instant::now() >= at { self.reply_at = None; if let Some(m) = self.book() { self.play(m); } }
            else { ctx.request_repaint_after(at - Instant::now()); }
        }
        self.drive_engine(ctx);
        if let Some(r) = self.reviewer.as_mut().filter(|r| r.result.is_none()) {
            r.step();
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.mode == Mode::Menu {
            egui::CentralPanel::default().show(ctx, |ui| ui.vertical_centered(|ui| {
                ui.add_space(60.0);
                ui.heading("Chess Opening Trainer");
                ui.add_space(20.0);
                for (label, mode) in [("Free play", Mode::Free), ("Play bot", Mode::Bot), ("Openings", Mode::Learn), ("Pass and play", Mode::Pass)] {
                    if ui.add_sized([280.0, 46.0], egui::Button::new(label)).clicked() { self.go(mode); }
                }
                ui.add_space(12.0);
                ui.label("Theme");
                for (i, t) in THEMES.iter().enumerate() { ui.radio_value(&mut self.saved.theme, i, t.0); }
                if ui.button("Quit").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
            }));
        } else {
            egui::SidePanel::right("side").exact_width(320.0).show(ctx, |ui| self.panel(ui));
            egui::CentralPanel::default().show(ctx, |ui| self.board(ui));
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 800.0]), ..Default::default() };
    eframe::run_native("Chess Opening Trainer", options, Box::new(|cc| {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let mut app = App::new();
        if let Some(saved) = cc.storage.and_then(|s| eframe::get_value(s, eframe::APP_KEY)) { app.saved = saved; }
        app.saved.theme = app.saved.theme.min(THEMES.len() - 1);
        Ok(Box::new(app))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_ids_are_unique() {
        let ids: std::collections::HashSet<String> = (0..lines().len()).map(line_id).collect();
        assert_eq!(ids.len(), lines().len());
    }

    #[test]
    fn every_opening_line_is_legal() {
        assert_eq!(lines().len(), 168);
        for [opening, name, moves] in lines() {
            let mut position = Chess::default();
            for san in moves.split(' ') {
                let m = san.trim_end_matches(['+', '#']).parse::<San>().ok().and_then(|s| s.to_move(&position).ok());
                position.play_unchecked(&m.unwrap_or_else(|| panic!("{opening} {name}: {san}")));
            }
        }
    }

    #[test]
    fn free_play_survives_menu_and_other_modes() {
        let mut app = App::new();
        app.go(Mode::Free);
        let m = app.position().legal_moves()[0].clone();
        app.play(m);
        app.menu(); app.go(Mode::Pass);
        assert!(app.history.is_empty());
        app.menu(); app.go(Mode::Free);
        assert_eq!(app.history.len(), 1);
        app.new_game();
        assert!(app.history.is_empty());
    }
}
