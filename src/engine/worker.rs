//! Live analysis and bot threads. Each owns its own engine process.

use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel},
    thread,
    time::Duration,
};

use rand::RngExt;

use super::{
    process::{Engine, WaitError},
    uci::{Lines, PvLine},
};
use crate::app::{Msg, ReqId, Sink};

pub enum EngineEvent {
    Lines { depth: u32, lines: Vec<PvLine> },
    BestMove(String),
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Live,
    Bot,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct EngineId {
    pub kind: Kind,
    pub req: ReqId,
}

pub struct Position {
    pub start_fen: String,
    pub moves: Vec<String>,
}

pub enum LiveCommand {
    Analyse { req: ReqId, position: Position, depth: u8 },
    Stop,
}

/// The thread ends, and kills its engine, when the returned sender is dropped.
pub fn spawn_live(path: PathBuf, threads: u32, hash_mb: u32, sink: Sink) -> Sender<LiveCommand> {
    let (tx, rx) = channel();
    thread::spawn(move || {
        let mut current = 0;
        if let Err(e) = live_loop(&path, threads, hash_mb, &rx, &sink, &mut current) {
            let id = EngineId { kind: Kind::Live, req: current };
            sink.send(Msg::Engine { id, event: EngineEvent::Failed(e.to_string()) });
        }
    });
    tx
}

fn live_loop(
    path: &std::path::Path,
    threads: u32,
    hash_mb: u32,
    rx: &Receiver<LiveCommand>,
    sink: &Sink,
    current: &mut ReqId,
) -> std::io::Result<()> {
    let mut engine = Engine::launch(path, threads, hash_mb)?;
    engine.send("setoption name MultiPV value 3")?;
    let mut searching = false;
    let mut lines = Lines::default();
    loop {
        // Only the newest queued command matters.
        let mut next = if searching {
            match rx.try_recv() {
                Ok(c) => Some(c),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        } else {
            match rx.recv() {
                Ok(c) => Some(c),
                Err(_) => return Ok(()),
            }
        };
        while let Ok(c) = rx.try_recv() {
            next = Some(c);
        }
        if let Some(command) = next {
            // Finish the old search so its output is not taken for the new position.
            if searching {
                engine.send("stop")?;
                engine.wait_for("bestmove", Duration::from_secs(10))?;
                searching = false;
            }
            if let LiveCommand::Analyse { req, position, depth } = command {
                *current = req;
                lines = Lines::default();
                engine.position(&position.start_fen, &position.moves)?;
                engine.send(&format!("go depth {depth}"))?;
                searching = true;
            }
        }
        if !searching {
            continue;
        }
        match engine.lines.recv_timeout(Duration::from_millis(20)) {
            Ok(text) => {
                let id = EngineId { kind: Kind::Live, req: *current };
                if text.starts_with("bestmove") {
                    searching = false;
                    let event = EngineEvent::Lines { depth: lines.depth, lines: lines.collect() };
                    sink.send(Msg::Engine { id, event });
                } else if lines.feed(&text) {
                    let event = EngineEvent::Lines { depth: lines.depth, lines: lines.collect() };
                    sink.send(Msg::Engine { id, event });
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(WaitError::Exited.into()),
        }
    }
}

pub struct BotRequest {
    pub req: ReqId,
    pub position: Position,
    pub elo: u32,
}

/// 120 to 1200 ms, linear in Elo.
pub fn bot_movetime(elo: u32) -> u64 {
    120 + (elo.clamp(400, 3200) as u64 - 400) * 1080 / 2800
}

/// Chance of replacing the best move below the engine's lowest rating.
pub fn weaken_chance(elo: u32) -> f64 {
    (1320.0 - elo as f64).max(0.0) / 1320.0
}

pub fn spawn_bot(path: PathBuf, sink: Sink) -> Sender<BotRequest> {
    let (tx, rx) = channel::<BotRequest>();
    thread::spawn(move || {
        let mut engine = None;
        for request in rx {
            let id = EngineId { kind: Kind::Bot, req: request.req };
            let event = match bot_move(&path, &mut engine, &request) {
                Ok(best) => EngineEvent::BestMove(best),
                Err(e) => {
                    engine = None; // restart on the next request
                    EngineEvent::Failed(e.to_string())
                }
            };
            sink.send(Msg::Engine { id, event });
        }
    });
    tx
}

pub fn bot_move(path: &std::path::Path, slot: &mut Option<Engine>, r: &BotRequest) -> std::io::Result<String> {
    if slot.is_none() {
        *slot = Some(Engine::launch(path, 1, 32)?);
    }
    let engine = slot.as_mut().expect("just filled");
    let limit = r.elo < 3100;
    engine.send(&format!("setoption name UCI_LimitStrength value {limit}"))?;
    if limit {
        engine.send(&format!("setoption name UCI_Elo value {}", r.elo.clamp(engine.elo_range.0, engine.elo_range.1)))?;
    }
    let multipv = if r.elo < 1320 { 5 } else { 1 };
    engine.send(&format!("setoption name MultiPV value {multipv}"))?;
    engine.ready()?;
    engine.position(&r.position.start_fen, &r.position.moves)?;
    let movetime = bot_movetime(r.elo);
    engine.send(&format!("go movetime {movetime}"))?;
    let mut lines = Lines::default();
    let best = loop {
        let text = engine
            .lines
            .recv_timeout(Duration::from_millis(movetime + 10_000))
            .map_err(WaitError::from)?;
        if let Some(rest) = text.strip_prefix("bestmove ") {
            break rest.split_whitespace().next().unwrap_or_default().to_string();
        }
        lines.feed(&text);
    };
    let mut rng = rand::rng();
    let others: Vec<String> =
        lines.collect().iter().filter_map(|l| l.pv.first()).filter(|m| **m != best).cloned().collect();
    if !others.is_empty() && rng.random_bool(weaken_chance(r.elo)) {
        return Ok(others[rng.random_range(0..others.len())].clone());
    }
    Ok(best)
}
