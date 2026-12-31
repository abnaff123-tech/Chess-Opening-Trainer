//! App state, mode switching and messages from worker threads.

use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
    sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{Receiver, Sender, channel}},
    thread,
    time::{Duration, Instant},
};

use rand::RngExt;
use shakmaty::{Color, Move, Position, Square};

use crate::{
    chess::{Game, key_of, pgn, plain_san},
    engine::{
        process::find_engine,
        profile::{self, Settings},
        uci::PvLine,
        worker::{self, BotRequest, EngineEvent, EngineId, Kind, LiveCommand},
    },
    net::{
        self, NetError,
        chesscom::{self, GameSummary},
        database::PgnIndex,
        lichess::{self, Database, ExplorerData},
    },
    review::{self, EngineAnalyser, GameInput, Review, ReviewError, book::Book, math::resolve_elo},
    sound::Sounds,
    store::{self, SaveData},
    training::{self, Attempt, Drill, Opening},
    ui,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Menu,
    FreePlay,
    Bot,
    Review,
    Openings,
    PassAndPlay,
}

pub type ReqId = u64;

/// How long the opponent waits before replying in Learn and Drill.
const REPLY_PAUSE: Duration = Duration::from_millis(450);

#[allow(clippy::large_enum_variant)] // few messages, sent rarely
pub enum Msg {
    Engine { id: EngineId, event: EngineEvent },
    Explorer { id: ReqId, result: Result<ExplorerData, NetError> },
    Games { id: ReqId, result: Result<Vec<GameSummary>, NetError> },
    ReviewProgress { id: ReqId, done: usize, total: usize },
    ReviewDone { id: ReqId, result: Result<Review, ReviewError> },
    PgnIndexed { id: ReqId, result: Result<PgnIndex, String> },
}

/// Sends a message and wakes the UI.
#[derive(Clone)]
pub struct Sink {
    tx: Sender<Msg>,
    ctx: egui::Context,
}

impl Sink {
    pub fn send(&self, msg: Msg) {
        if self.tx.send(msg).is_ok() {
            self.ctx.request_repaint();
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum DbSource {
    Off,
    Masters,
    Players,
    MyPgn,
}

#[derive(Clone, Copy, PartialEq)]
pub enum BotColor {
    White,
    Black,
    Random,
}

#[derive(Default)]
pub struct Analysis {
    pub on: bool,
    pub lines: Vec<PvLine>,
    pub depth: u32,
    /// Position the lines belong to.
    pub key: Option<(u64, usize)>,
    pub error: Option<String>,
    sender: Option<Sender<LiveCommand>>,
    req: ReqId,
}

pub struct BotState {
    pub color_choice: BotColor,
    pub human: Color,
    pub active: bool,
    pub waiting: Option<ReqId>,
    pub error: Option<String>,
    sender: Option<Sender<BotRequest>>,
}

pub struct ReviewState {
    pub result: Option<Box<Review>>,
    pub running: Option<(ReqId, usize, usize)>,
    cancel: Arc<AtomicBool>,
    pub games: Vec<GameSummary>,
    pub games_wait: Option<ReqId>,
    pub status: String,
    /// Cursor for which the best move is drawn on the board.
    pub show_best: Option<usize>,
    /// Names and ratings of the game on the board.
    pub white: String,
    pub black: String,
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
    pub date: String,
    pub result_tag: String,
    pub chesscom_accuracy: Option<(f64, f64)>,
}

pub struct DatabaseState {
    pub source: DbSource,
    pub token: String,
    /// A token has been saved, so its input can be folded away.
    pub token_saved: bool,
    /// The token as it was before editing began.
    pub editing: Option<String>,
    pub key: Option<(DbSource, u64)>,
    pub data: Option<ExplorerData>,
    pub status: String,
    pub index: Option<PgnIndex>,
    req: ReqId,
    index_req: ReqId,
    lichess: Sender<(ReqId, String, String)>,
}

pub enum OpeningView {
    List,
    /// One opening and its lines.
    Course { opening: usize },
    Learn { opening: usize, line: usize },
    Drill(Drill),
}

pub struct OpeningState {
    pub all: Vec<Opening>,
    pub view: OpeningView,
    /// Text in the search box of the opening cards.
    pub search: String,
    /// Only show openings played with this colour.
    pub filter: Option<Color>,
    pub message: String,
    /// Lines still waiting in a "Review due" session.
    pub due_queue: VecDeque<(usize, usize)>,
    pub finished: bool,
    pub opponent_at: Option<Instant>,
    /// Learn mode: the cursor the opponent should reply at, and when.
    pub learn_reply: Option<(usize, Instant)>,
}

pub struct App {
    sounds: Sounds,
    pub mode: Mode,
    pub previous_mode: Mode,
    pub menu_index: usize,
    /// The arrow keys are in use, so `menu_index` is highlighted.
    pub menu_keyboard: bool,
    /// The menu is showing the list of themes.
    pub theme_menu: bool,
    pub save: SaveData,
    save_path: Option<PathBuf>,
    pub dirty: bool,
    pub notice: Option<String>,
    pub settings: Settings,
    pub engine_path: Option<PathBuf>,
    pub game: Game,
    pub board: ui::board::BoardState,
    pub auto_flip: bool,
    pub analysis: Analysis,
    pub bot: BotState,
    pub review: ReviewState,
    pub db: DatabaseState,
    pub openings: OpeningState,
    pub book: Arc<Book>,
    repertoire: Arc<HashSet<String>>,
    chesscom: Sender<(ReqId, String)>,
    sink: Sink,
    rx: Receiver<Msg>,
    next_req: ReqId,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let (tx, rx) = channel();
        let sink = Sink { tx, ctx: cc.egui_ctx.clone() };

        let save_path = store::default_path();
        let (save, notice) = save_path.as_deref().map(store::load).unwrap_or_default();
        ui::theme::install_fonts(&cc.egui_ctx);
        save.theme.apply(&cc.egui_ctx);

        let openings = training::load();
        let repertoire = Arc::new(training::repertoire_prefixes(&openings));

        // One thread per service, so requests to each run one at a time.
        let (lichess_tx, lichess_rx) = channel::<(ReqId, String, String)>();
        let out = sink.clone();
        thread::spawn(move || {
            let agent = net::agent();
            while let Ok(mut request) = lichess_rx.recv() {
                while let Ok(newer) = lichess_rx.try_recv() {
                    request = newer; // only the latest position matters
                }
                let (id, url, token) = request;
                let result = lichess::explorer(&agent, &url, &token);
                out.send(Msg::Explorer { id, result });
            }
        });
        let (chesscom_tx, chesscom_rx) = channel::<(ReqId, String)>();
        let out = sink.clone();
        thread::spawn(move || {
            let agent = net::agent();
            let base = chesscom::base_url();
            for (id, user) in chesscom_rx {
                let result = chesscom::recent_games(&agent, &base, &user);
                out.send(Msg::Games { id, result });
            }
        });

        let settings = profile::detect(save.perf);
        let token = store::load_token().unwrap_or_default();
        App {
            sounds: Sounds::new(),
            mode: Mode::Menu,
            previous_mode: Mode::Menu,
            menu_index: 0,
            menu_keyboard: false,
            theme_menu: false,
            save,
            save_path,
            dirty: false,
            notice,
            settings,
            engine_path: find_engine(),
            game: Game::default(),
            board: Default::default(),
            auto_flip: false,
            analysis: Analysis::default(),
            bot: BotState {
                color_choice: BotColor::White,
                human: Color::White,
                active: false,
                waiting: None,
                error: None,
                sender: None,
            },
            review: ReviewState {
                result: None,
                running: None,
                cancel: Arc::default(),
                games: Vec::new(),
                games_wait: None,
                status: String::new(),
                show_best: None,
                white: "White".into(),
                black: "Black".into(),
                white_elo: None,
                black_elo: None,
                date: String::new(),
                result_tag: String::new(),
                chesscom_accuracy: None,
            },
            db: DatabaseState {
                source: DbSource::Off,
                token_saved: !token.trim().is_empty(),
                editing: None,
                token,
                key: None,
                data: None,
                status: String::new(),
                index: None,
                req: 0,
                index_req: 0,
                lichess: lichess_tx,
            },
            openings: OpeningState {
                all: openings,
                view: OpeningView::List,
                search: String::new(),
                filter: None,
                message: String::new(),
                due_queue: VecDeque::new(),
                finished: false,
                opponent_at: None,
                learn_reply: None,
            },
            book: Arc::new(Book::load()),
            repertoire,
            chesscom: chesscom_tx,
            sink,
            rx,
            next_req: 0,
        }
    }

    fn new_req(&mut self) -> ReqId {
        self.next_req += 1;
        self.next_req
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if mode == Mode::Menu {
            if self.mode != Mode::Menu {
                self.previous_mode = self.mode;
                self.mode = Mode::Menu;
            }
            return;
        }
        // Returning to the same mode keeps its board.
        let resume = mode == self.previous_mode;
        self.mode = mode;
        if resume {
            return;
        }
        self.previous_mode = mode;
        self.cancel_review();
        self.bot.active = false;
        self.bot.waiting = None;
        self.game = Game::default();
        self.board = Default::default();
        self.review.result = None;
        self.review.status.clear();
        self.review.white = "White".into();
        self.review.black = "Black".into();
        self.review.white_elo = None;
        self.review.black_elo = None;
        self.review.date.clear();
        self.review.result_tag.clear();
        self.review.chesscom_accuracy = None;
        self.openings.view = OpeningView::List;
        self.openings.opponent_at = None;
    }

    pub fn set_profile(&mut self, perf: profile::Profile) {
        self.save.perf = perf;
        self.settings = profile::detect(perf);
        self.analysis.sender = None; // restart with the new threads and hash
        self.analysis.key = None;
        self.dirty = true;
    }

    // ---- games and PGN ----

    pub fn new_game(&mut self) {
        self.cancel_review();
        self.game = Game::default();
        self.board.selected = None;
        self.board.promotion = None;
        self.review.result = None;
        self.review.status.clear();
    }

    pub fn play(&mut self, m: Move) {
        self.game.play(m);
        // A changed game no longer matches its review.
        if self.review.result.as_ref().is_some_and(|r| {
            r.input.game.plies.len() < self.game.cursor
                || (self.game.cursor > 0 && r.input.game.plies[self.game.cursor - 1].mv != m)
        }) {
            self.review.result = None;
            self.review.status = "The moves changed; review the game again.".into();
        }
    }

    pub fn load_pgn_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("PGN", &["pgn"]).pick_file() else { return };
        match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| pgn::first_game(&b)) {
            Ok(g) => self.load_game(g, None),
            Err(e) => self.review.status = format!("Could not load PGN: {e}"),
        }
    }

    fn load_game(&mut self, g: pgn::PgnGame, api: Option<(Option<u32>, Option<u32>)>) {
        self.cancel_review();
        let tag = |n: &str, fallback: &str| g.tag(n).unwrap_or(fallback).to_string();
        self.review.white = tag("White", "White");
        self.review.black = tag("Black", "Black");
        let (w, b) = api.unwrap_or_default();
        self.review.white_elo = Some(resolve_elo(w, g.tag("WhiteElo")));
        self.review.black_elo = Some(resolve_elo(b, g.tag("BlackElo")));
        self.review.date = g.tag("Date").unwrap_or_default().to_string();
        self.review.result_tag = g.tag("Result").unwrap_or_default().to_string();
        self.review.chesscom_accuracy = None;
        self.game = g.game;
        self.game.cursor = 0;
        self.review.result = None;
        self.review.status = format!("Loaded {} moves", self.game.plies.len());
        let user = self.save.cc_user.trim();
        self.board.flipped = !user.is_empty() && self.review.black.eq_ignore_ascii_case(user);
        self.board.selected = None;
    }

    // ---- Chess.com ----

    pub fn fetch_games(&mut self) {
        let id = self.new_req();
        self.review.games_wait = Some(id);
        self.review.games.clear();
        self.review.status = "Fetching games...".into();
        self.dirty = true;
        let _ = self.chesscom.send((id, self.save.cc_user.clone()));
    }

    pub fn open_fetched(&mut self, index: usize) {
        let Some(summary) = self.review.games.get(index).cloned() else { return };
        match pgn::first_game(summary.pgn.as_bytes()) {
            Ok(g) => {
                self.load_game(g, Some((summary.white_elo, summary.black_elo)));
                self.review.chesscom_accuracy = summary.accuracy;
                self.start_review();
            }
            Err(e) => self.review.status = format!("Could not read that game: {e}"),
        }
    }

    // ---- review ----

    pub fn start_review(&mut self) {
        if self.game.plies.is_empty() {
            self.review.status = "There are no moves to review.".into();
            return;
        }
        let Some(path) = self.engine_path.clone() else {
            self.review.status = ui::NO_ENGINE.into();
            return;
        };
        self.cancel_review();
        let id = self.new_req();
        let cancel = Arc::new(AtomicBool::new(false));
        self.review.cancel = cancel.clone();
        self.review.result = None;
        self.review.running = Some((id, 0, self.game.plies.len() + 1));
        self.review.status = "Reviewing...".into();
        let input = GameInput {
            game: self.game.clone(),
            white: self.review.white.clone(),
            black: self.review.black.clone(),
            white_elo: self.review.white_elo.unwrap_or(1200),
            black_elo: self.review.black_elo.unwrap_or(1200),
            date: self.review.date.clone(),
            result: self.review.result_tag.clone(),
            chesscom_accuracy: self.review.chesscom_accuracy,
        };
        let (settings, sink) = (self.settings, self.sink.clone());
        let (book, repertoire) = (self.book.clone(), self.repertoire.clone());
        thread::spawn(move || {
            let result = EngineAnalyser::new(&path, settings.threads, settings.hash_mb, cancel).and_then(|mut a| {
                review::run(&mut a, input, settings.review_depth, &book, &repertoire, |done, total| {
                    sink.send(Msg::ReviewProgress { id, done, total });
                })
            });
            sink.send(Msg::ReviewDone { id, result });
        });
    }

    pub fn cancel_review(&mut self) {
        self.review.cancel.store(true, Ordering::Relaxed);
        if self.review.running.take().is_some() {
            self.review.status = "Review cancelled.".into();
        }
    }

    pub fn save_csv(&mut self) {
        let Some(review) = &self.review.result else { return };
        let (csv, name) = (review.to_csv(), review.file_name());
        let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() else { return };
        self.review.status = match std::fs::write(&path, csv) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Could not save: {e}"),
        };
    }

    // ---- bot ----

    pub fn start_bot_game(&mut self) {
        self.new_game();
        self.bot.human = match self.bot.color_choice {
            BotColor::White => Color::White,
            BotColor::Black => Color::Black,
            BotColor::Random => {
                if rand::rng().random_bool(0.5) { Color::White } else { Color::Black }
            }
        };
        self.board.flipped = self.bot.human == Color::Black;
        self.bot.active = true;
        self.bot.waiting = None;
        self.bot.error = None;
    }

    /// Takes back to the human's previous turn.
    pub fn undo_bot(&mut self) {
        self.bot.waiting = None;
        self.game.undo();
        while self.game.cursor > 0 && self.game.pos().turn() != self.bot.human {
            self.game.undo();
        }
    }

    fn drive_bot(&mut self) {
        let pos = self.game.pos();
        if self.mode != Mode::Bot
            || !self.bot.active
            || self.bot.waiting.is_some()
            || self.bot.error.is_some()
            || pos.turn() == self.bot.human
            || self.game.result_text().is_some()
        {
            return;
        }
        let Some(path) = self.engine_path.clone() else {
            self.bot.error = Some(ui::NO_ENGINE.into());
            return;
        };
        let id = self.new_req();
        let request = BotRequest {
            req: id,
            position: worker::Position { start_fen: self.game.start_fen(), moves: self.game.ucis_to_cursor() },
            elo: self.save.bot_elo.unwrap_or(1200),
        };
        let sink = self.sink.clone();
        let sender = self.bot.sender.get_or_insert_with(|| worker::spawn_bot(path, sink));
        if sender.send(request).is_ok() {
            self.bot.waiting = Some(id);
        }
    }

    // ---- live analysis and databases ----

    /// Analysis is offered in free play, review and Learn, never while drilling.
    pub fn analysis_allowed(&self) -> bool {
        match self.mode {
            Mode::FreePlay => true,
            Mode::Review => self.review.running.is_none(),
            Mode::Openings => matches!(self.openings.view, OpeningView::Learn { .. }),
            _ => false,
        }
    }

    fn drive_analysis(&mut self) {
        let wanted = self.analysis.on && self.analysis_allowed() && self.game.result_text().is_none();
        if !wanted {
            if self.analysis.key.take().is_some()
                && let Some(s) = &self.analysis.sender
            {
                let _ = s.send(LiveCommand::Stop);
            }
            self.analysis.lines.clear();
            return;
        }
        let key = (key_of(self.game.pos()), self.game.cursor);
        if self.analysis.key == Some(key) {
            return;
        }
        let Some(path) = self.engine_path.clone() else {
            self.analysis.error = Some(ui::NO_ENGINE.into());
            self.analysis.on = false;
            return;
        };
        let req = self.new_req();
        let command = LiveCommand::Analyse {
            req,
            position: worker::Position { start_fen: self.game.start_fen(), moves: self.game.ucis_to_cursor() },
            depth: self.settings.live_depth,
        };
        let (sink, s) = (self.sink.clone(), self.settings);
        let sender = self
            .analysis
            .sender
            .get_or_insert_with(|| worker::spawn_live(path, s.threads, s.hash_mb, sink));
        if sender.send(command).is_err() {
            self.analysis.sender = None;
            return; // try again next frame with a new worker
        }
        self.analysis.req = req;
        self.analysis.key = Some(key);
        self.analysis.lines.clear();
        self.analysis.depth = 0;
        self.analysis.error = None;
    }

    pub fn database_allowed(&self) -> bool {
        self.mode == Mode::Review || self.analysis_allowed()
    }

    fn drive_database(&mut self) {
        if self.db.source == DbSource::Off || !self.database_allowed() {
            return;
        }
        let key = (self.db.source, key_of(self.game.pos()));
        if self.db.key == Some(key) {
            return;
        }
        self.db.key = Some(key);
        self.db.data = None;
        self.db.status.clear();
        self.db.req = self.new_req();
        let database = match self.db.source {
            DbSource::Masters => Database::Masters,
            DbSource::Players => Database::Players,
            DbSource::MyPgn => {
                match &self.db.index {
                    Some(index) => self.db.data = Some(index.lookup(self.game.pos())),
                    None => self.db.status = "Choose a PGN file.".into(),
                }
                return;
            }
            DbSource::Off => return,
        };
        if self.db.token.trim().is_empty() {
            self.db.status = "Add a Lichess API token (no scopes needed).".into();
            return;
        }
        self.db.status = "Loading...".into();
        let url = lichess::explorer_url(database, &crate::chess::fen_of(self.game.pos()));
        let _ = self.db.lichess.send((self.db.req, url, self.db.token.clone()));
    }

    pub fn save_token(&mut self) {
        self.db.token_saved = !self.db.token.trim().is_empty();
        self.db.editing = None;
        self.db.status = if store::save_token(self.db.token.trim()) {
            "Token saved in the system keychain.".into()
        } else {
            "No keychain available: the token is kept for this session only.".into()
        };
        self.db.key = None;
    }

    pub fn choose_pgn_database(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("PGN", &["pgn"]).pick_file() else { return };
        let id = self.new_req();
        self.db.index_req = id;
        self.db.index = None;
        self.db.data = None;
        let (cap, sink) = (self.settings.pgn_cap, self.sink.clone());
        self.db.status = "Indexing...".into();
        thread::spawn(move || {
            let result = PgnIndex::build(&path, cap).map_err(|e| e.to_string());
            sink.send(Msg::PgnIndexed { id, result });
        });
    }

    // ---- openings ----

    pub fn course(&mut self, opening: usize) {
        let o = &self.openings.all[opening];
        self.game = Game::default();
        for &m in o.shared_start(6) {
            self.game.play(m);
        }
        self.board = Default::default();
        self.board.flipped = o.color == Color::Black;
        self.openings.view = OpeningView::Course { opening };
        self.openings.due_queue.clear();
    }

    pub fn all_openings(&mut self) {
        self.openings.view = OpeningView::List;
        self.openings.due_queue.clear();
        self.game = Game::default();
        self.board = Default::default();
    }

    pub fn learn(&mut self, opening: usize, line: usize) {
        self.game = Game::default();
        self.board = Default::default();
        self.board.flipped = self.openings.all[opening].color == Color::Black;
        self.openings.view = OpeningView::Learn { opening, line };
        self.openings.message.clear();
        self.openings.due_queue.clear();
        // Playing Black, White's first move comes by itself.
        self.openings.learn_reply =
            (self.openings.all[opening].color == Color::Black).then(|| (0, Instant::now() + REPLY_PAUSE));
    }

    pub fn drill(&mut self, opening: usize, line: usize) {
        self.game = Game::default();
        self.board = Default::default();
        self.board.flipped = self.openings.all[opening].color == Color::Black;
        self.openings.view = OpeningView::Drill(Drill::new(opening, line));
        self.openings.message = "Your moves. Play the line.".into();
        self.openings.finished = false;
        self.openings.opponent_at = None;
    }

    pub fn start_due(&mut self) {
        let now = crate::now();
        let due = self.openings.all.iter().enumerate().flat_map(|(o, opening)| {
            (0..opening.lines.len()).map(move |l| (o, l, opening.line_key(l)))
        });
        self.openings.due_queue =
            due.filter(|(_, _, k)| self.save.openings.is_due(k, now)).map(|(o, l, _)| (o, l)).collect();
        self.next_due();
    }

    pub fn next_due(&mut self) {
        match self.openings.due_queue.pop_front() {
            Some((o, l)) => self.drill(o, l),
            None => self.all_openings(),
        }
    }

    /// Follows a move in Learn mode, switching line when it leaves the current one.
    pub fn learn_move(&mut self, m: Move) {
        let OpeningView::Learn { opening, line } = self.openings.view else { return };
        let o = &self.openings.all[opening];
        let mut sans: Vec<String> = (0..self.game.cursor)
            .map(|i| plain_san(self.game.pos_at(i), self.game.plies[i].mv))
            .collect();
        sans.push(plain_san(self.game.pos(), m));
        let Some(node) = o.node_at(sans) else {
            self.openings.message = "That move is not in the repertoire.".into();
            return;
        };
        let ids = &o.tree.nodes[node].line_ids;
        let next = if ids.contains(&line) { line } else { ids[0] };
        self.openings.view = OpeningView::Learn { opening, line: next };
        self.openings.message.clear();
        let color = o.color;
        self.game.play(m);
        // After your move the opponent replies; stepping back cancels it.
        self.openings.learn_reply =
            (self.game.pos().turn() != color).then(|| (self.game.cursor, Instant::now() + REPLY_PAUSE));
    }

    fn drive_learn(&mut self, ctx: &egui::Context) {
        if self.mode != Mode::Openings || !matches!(self.openings.view, OpeningView::Learn { .. }) {
            return;
        }
        let Some((cursor, at)) = self.openings.learn_reply else { return };
        if cursor != self.game.cursor {
            self.openings.learn_reply = None;
        } else if Instant::now() >= at {
            self.openings.learn_reply = None;
            self.learn_forward();
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(at - Instant::now());
        }
    }

    pub fn learn_forward(&mut self) {
        let OpeningView::Learn { opening, line } = self.openings.view else { return };
        if let Some(&m) = self.openings.all[opening].lines[line].moves.get(self.game.cursor) {
            self.learn_move(m);
        }
    }

    pub fn expected_move(&self) -> Option<Move> {
        let OpeningView::Drill(d) = &self.openings.view else { return None };
        self.openings.all[d.opening].lines[d.line].moves.get(d.ply).copied()
    }

    fn mark_failed(&mut self) {
        let OpeningView::Drill(d) = &mut self.openings.view else { return };
        d.dirty = true;
        let key = self.openings.all[d.opening].line_key(d.line);
        self.save.openings.failed(&key, crate::now());
        self.dirty = true;
    }

    pub fn drill_move(&mut self, m: Move) {
        let Some(expected) = self.expected_move() else { return };
        let OpeningView::Drill(d) = &mut self.openings.view else { return };
        match d.attempt(expected, m) {
            Attempt::Correct => {
                self.game.play(m);
                self.openings.message = "Correct.".into();
            }
            Attempt::Hint => {
                self.openings.message = "Not that one. The highlighted piece moves.".into();
                self.mark_failed();
            }
            Attempt::Reveal => {
                self.openings.message = "Play the move shown by the arrow.".into();
                self.mark_failed();
            }
        }
    }

    /// `level` 1 highlights the piece, 2 shows the whole move.
    pub fn drill_help(&mut self, level: u8) {
        if let OpeningView::Drill(d) = &mut self.openings.view
            && !self.openings.finished
        {
            d.wrong = d.wrong.max(level);
            self.mark_failed();
        }
    }

    pub fn drill_undo(&mut self) {
        let OpeningView::Drill(d) = &mut self.openings.view else { return };
        if self.openings.finished || d.ply == 0 {
            return;
        }
        let color = self.openings.all[d.opening].color;
        self.game.undo();
        while self.game.cursor > 0 && self.game.pos().turn() != color {
            self.game.undo();
        }
        d.ply = self.game.cursor;
        d.wrong = 0;
        self.openings.opponent_at = None;
        self.mark_failed();
    }

    /// Plays the opponent's moves after a short pause and records finished lines.
    fn drive_drill(&mut self, ctx: &egui::Context) {
        if self.mode != Mode::Openings || self.openings.finished {
            return;
        }
        let OpeningView::Drill(d) = &mut self.openings.view else { return };
        let opening = &self.openings.all[d.opening];
        let Some(&next) = opening.lines[d.line].moves.get(d.ply) else {
            self.openings.finished = true;
            if d.dirty {
                self.openings.message = "Line finished. It stays in your review queue.".into();
            } else {
                self.save.openings.clean(&opening.line_key(d.line), crate::now());
                self.openings.message = "Line finished without mistakes.".into();
                self.dirty = true;
            }
            return;
        };
        if self.game.pos().turn() == opening.color {
            return;
        }
        let at = *self.openings.opponent_at.get_or_insert_with(|| Instant::now() + REPLY_PAUSE);
        if Instant::now() >= at {
            self.game.play(next);
            d.ply += 1;
            self.openings.opponent_at = None;
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(at - Instant::now());
        }
    }

    // ---- input from the board and keyboard ----

    pub fn board_move(&mut self, from: Square, to: Square, promotion: Option<shakmaty::Role>) {
        let Some(m) = crate::chess::find_move(self.game.pos(), from, to, promotion) else { return };
        match self.mode {
            Mode::Openings => match self.openings.view {
                OpeningView::Learn { .. } => self.learn_move(m),
                OpeningView::Drill(_) => self.drill_move(m),
                OpeningView::List | OpeningView::Course { .. } => {}
            },
            _ => self.play(m),
        }
    }

    fn receive(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Engine { id, event } => self.engine_message(id, event),
                Msg::Explorer { id, result } if id == self.db.req => match result {
                    Ok(data) => {
                        self.db.data = Some(data);
                        self.db.status.clear();
                    }
                    Err(e) => self.db.status = e.to_string(),
                },
                Msg::Games { id, result } if self.review.games_wait == Some(id) => {
                    self.review.games_wait = None;
                    match result {
                        Ok(games) => {
                            self.review.status = format!("Games found: {}", games.len());
                            self.review.games = games;
                        }
                        Err(e) => self.review.status = e.to_string(),
                    }
                }
                Msg::ReviewProgress { id, done, total } => {
                    if self.review.running.is_some_and(|r| r.0 == id) {
                        self.review.running = Some((id, done, total));
                    }
                }
                Msg::ReviewDone { id, result } if self.review.running.is_some_and(|r| r.0 == id) => {
                    self.review.running = None;
                    match result {
                        Ok(r) => {
                            self.review.status = "Review finished.".into();
                            self.game = r.input.game.clone();
                            self.game.cursor = 0;
                            self.review.result = Some(Box::new(r));
                        }
                        Err(e) => self.review.status = e.to_string(),
                    }
                }
                Msg::PgnIndexed { id, result } if id == self.db.index_req => match result {
                    Ok(index) => {
                        self.db.status = format!("Indexed {} games", index.games);
                        self.db.index = Some(index);
                        self.db.key = None;
                    }
                    Err(e) => self.db.status = e,
                },
                _ => {} // a reply to a request that is no longer current
            }
        }
    }

    fn engine_message(&mut self, id: EngineId, event: EngineEvent) {
        match (id.kind, event) {
            (Kind::Live, EngineEvent::Lines { depth, lines }) if id.req == self.analysis.req => {
                self.analysis.depth = depth;
                self.analysis.lines = lines;
            }
            (Kind::Live, EngineEvent::Failed(e)) => {
                self.analysis.error = Some(format!("Engine stopped: {e}"));
                self.analysis.on = false;
                self.analysis.sender = None;
            }
            (Kind::Bot, EngineEvent::BestMove(best)) if self.bot.waiting == Some(id.req) => {
                self.bot.waiting = None;
                match crate::chess::uci_move(self.game.pos(), &best) {
                    Some(m) if self.mode == Mode::Bot || self.previous_mode == Mode::Bot => self.game.play(m),
                    _ => self.bot.error = Some(format!("Engine sent an unusable move: {best}")),
                }
            }
            (Kind::Bot, EngineEvent::Failed(e)) if self.bot.waiting == Some(id.req) => {
                self.bot.waiting = None;
                self.bot.error = Some(format!("Engine stopped: {e}"));
            }
            _ => {}
        }
    }

    fn persist(&mut self) {
        if std::mem::take(&mut self.dirty)
            && let Some(path) = &self.save_path
            && let Err(e) = store::save(path, &self.save)
        {
            self.notice = Some(format!("Could not save progress: {e}"));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.receive();
        ui::keyboard(self, &ctx);
        ui::draw(self, ui);
        if let Some(cue) = self.board.cue.take() {
            self.sounds.play(cue);
        }
        self.drive_bot();
        self.drive_drill(&ctx);
        self.drive_learn(&ctx);
        self.drive_analysis();
        self.drive_database();
        self.persist();
    }

    fn on_exit(&mut self) {
        self.cancel_review();
        self.dirty = true;
        self.persist();
    }
}
