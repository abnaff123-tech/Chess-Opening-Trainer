use serde::Deserialize;
use url::Url;

use super::{NetError, get};

pub const DEFAULT_BASE: &str = "https://api.chess.com";

pub fn base_url() -> String {
    std::env::var("CHESSCOM_API").unwrap_or_else(|_| DEFAULT_BASE.to_string())
}

pub fn check_path(path: &str) -> Result<(), NetError> {
    let ok = path.starts_with("/pub/player/")
        && !["..", "%", "?", "#", "\\"].iter().any(|bad| path.contains(bad))
        && !path.contains(char::is_whitespace);
    if ok { Ok(()) } else { Err(NetError::Blocked(path.to_string())) }
}

pub fn chesscom(agent: &ureq::Agent, base: &str, path: &str) -> Result<String, NetError> {
    check_path(path)?;
    get(agent, &format!("{}{path}", base.trim_end_matches('/')), None)
}

#[derive(Clone, Debug)]
pub struct GameSummary {
    pub white: String,
    pub black: String,
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
    pub time_class: String,
    pub end_time: u64,
    pub pgn: String,
    /// Chess.com's accuracy for White and Black, if it analysed the game.
    pub accuracy: Option<(f64, f64)>,
}

#[derive(Deserialize)]
struct Archives {
    archives: Vec<String>,
}

#[derive(Deserialize)]
struct Month {
    games: Vec<RawGame>,
}

#[derive(Deserialize)]
struct RawGame {
    pgn: Option<String>,
    #[serde(default)]
    rules: String,
    #[serde(default)]
    time_class: String,
    #[serde(default)]
    end_time: u64,
    white: Player,
    black: Player,
    accuracies: Option<Accuracies>,
}

#[derive(Deserialize)]
struct Accuracies {
    white: f64,
    black: f64,
}

#[derive(Deserialize)]
struct Player {
    username: String,
    rating: Option<u32>,
}

fn json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, NetError> {
    serde_json::from_str(text).map_err(|e| NetError::Data(e.to_string()))
}

/// Up to 30 recent standard games from the last three monthly archives.
pub fn recent_games(agent: &ureq::Agent, base: &str, user: &str) -> Result<Vec<GameSummary>, NetError> {
    let user = user.trim().to_lowercase();
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(NetError::Data("that is not a valid username".into()));
    }
    let list: Archives = json(&chesscom(agent, base, &format!("/pub/player/{user}/games/archives"))?)?;
    let mut games = Vec::new();
    for archive in list.archives.iter().rev().take(3) {
        // Archive links are absolute; keep the path so the base and checks apply.
        let url = Url::parse(archive).map_err(|e| NetError::Data(e.to_string()))?;
        let month: Month = json(&chesscom(agent, base, url.path())?)?;
        games.extend(month.games.into_iter().filter(|g| g.rules == "chess").filter_map(|g| {
            Some(GameSummary {
                white: g.white.username,
                black: g.black.username,
                white_elo: g.white.rating,
                black_elo: g.black.rating,
                time_class: g.time_class,
                end_time: g.end_time,
                pgn: g.pgn?,
                accuracy: g.accuracies.map(|a| (a.white, a.black)),
            })
        }));
        if games.len() >= 30 {
            break;
        }
    }
    games.sort_by_key(|g| std::cmp::Reverse(g.end_time));
    games.truncate(30);
    Ok(games)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_rules() {
        assert!(check_path("/pub/player/abc/games/archives").is_ok());
        for bad in ["/pub/club/x", "/pub/player/../x", "/pub/player/%2e", "/pub/player/a?b", "/pub/player/a#b"] {
            assert!(check_path(bad).is_err(), "{bad}");
        }
    }
}
