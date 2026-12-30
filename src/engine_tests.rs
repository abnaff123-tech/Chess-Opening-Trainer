//! Tests against the real engine and a local stand-in for Chess.com.
//! Run with: cargo test --release -- --ignored

use std::{
    collections::HashSet,
    io::{Read, Write},
    net::TcpListener,
    sync::{Arc, atomic::AtomicBool},
    thread,
};

use crate::{
    chess::{pgn::first_game, uci_move},
    engine::{
        process::find_engine,
        worker::{BotRequest, Position, bot_move},
    },
    net,
    review::{self, EngineAnalyser, GameInput, ReviewError, book::Book, math::Label},
};

fn input(pgn: &[u8]) -> GameInput {
    let game = first_game(pgn).unwrap().game;
    GameInput {
        game,
        white: "w".into(),
        black: "b".into(),
        white_elo: 1500,
        black_elo: 1500,
        date: String::new(),
        result: String::new(),
        chesscom_accuracy: None,
    }
}

#[test]
#[ignore = "needs bin/stockfish"]
fn reviews_a_real_game() {
    let path = find_engine().expect("build the engine first");
    let mut a = EngineAnalyser::new(&path, 1, 16, Arc::default()).unwrap();
    let pgn = b"1. e4 e5 2. Nf3 d6 3. Bc4 Bg4 4. Nc3 g6 5. Nxe5 Bxd1 6. Bxf7+ Ke7 7. Nd5# 1-0";
    let r = review::run(&mut a, input(pgn), 12, &Book::load(), &HashSet::new(), |_, _| {}).unwrap();
    print!("{}", r.to_tsv());
    println!("accuracy {:?} {:?}", r.white_accuracy, r.black_accuracy);
    assert_eq!(r.moves[0].label, Label::Book);
    assert_eq!(r.white_win[r.moves.len()], 100.0);
    assert!(matches!(r.moves[9].label, Label::Mistake | Label::Blunder | Label::Inaccuracy));
}

#[test]
#[ignore = "needs bin/stockfish"]
fn cancelling_stops_a_review() {
    let path = find_engine().unwrap();
    let cancel = Arc::new(AtomicBool::new(true));
    let mut a = EngineAnalyser::new(&path, 1, 16, cancel).unwrap();
    let out = review::run(&mut a, input(b"1. e4 e5"), 30, &Book::load(), &HashSet::new(), |_, _| {});
    assert!(matches!(out, Err(ReviewError::Cancelled)));
}

#[test]
#[ignore = "needs bin/stockfish"]
fn bot_plays_legal_moves_at_every_strength() {
    let path = find_engine().unwrap();
    let mut slot = None;
    let start = crate::chess::Game::default();
    for elo in [400, 1319, 1320, 2000, 3100, 3200] {
        let position = Position { start_fen: start.start_fen(), moves: vec![] };
        let best = bot_move(&path, &mut slot, &BotRequest { req: 1, position, elo }).unwrap();
        assert!(uci_move(start.pos(), &best).is_some(), "{elo}: {best}");
    }
}

#[test]
#[ignore = "opens a local port"]
fn imports_games_from_a_chesscom_style_server() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    thread::spawn(move || {
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            let mut buf = [0; 2048];
            let n = stream.read(&mut buf).unwrap();
            let request = String::from_utf8_lossy(&buf[..n]).to_string();
            let body = if request.contains("/games/archives") {
                r#"{"archives":["https://api.chess.com/pub/player/me/games/2026/12"]}"#
            } else {
                r#"{"games":[
                  {"rules":"chess","time_class":"blitz","end_time":1,"pgn":"1. e4 e5 *",
                   "white":{"username":"me","rating":900},"black":{"username":"you","rating":950}},
                  {"rules":"chess960","white":{"username":"a"},"black":{"username":"b"},"pgn":"x"}]}"#
            };
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).unwrap();
        }
    });
    let games = net::chesscom::recent_games(&net::agent(), &base, "Me").unwrap();
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].white_elo, Some(900));
}

#[test]
#[ignore = "needs the network"]
fn https_client_can_start_tls() {
    // Any reply or certificate error shows that the TLS provider is set up.
    let result = net::get(&net::agent(), "https://github.com/", None);
    println!("{:?}", result.map(|body| body.len()));
}
