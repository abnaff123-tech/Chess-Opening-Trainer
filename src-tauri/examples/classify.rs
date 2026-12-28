// Reads one game per line (JSON) and prints the review, for comparison with review_math.js.
use chess_opening_trainer::review::{classify, Game};
use std::io::BufRead;

fn main() {
    for line in std::io::stdin().lock().lines() {
        let game: Game = serde_json::from_str(&line.unwrap()).unwrap();
        println!("{}", serde_json::to_string(&classify(&game).unwrap()).unwrap());
    }
}
