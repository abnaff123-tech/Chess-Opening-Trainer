use serde::Deserialize;
use url::Url;

use super::{NetError, get};

#[derive(Clone, Copy, PartialEq)]
pub enum Database {
    Masters,
    Players,
}

#[derive(Clone, Debug)]
pub struct MoveStat {
    pub san: String,
    pub white: u64,
    pub draws: u64,
    pub black: u64,
}

impl MoveStat {
    pub fn total(&self) -> u64 {
        self.white + self.draws + self.black
    }
}

#[derive(Clone, Debug, Default)]
pub struct ExplorerData {
    pub moves: Vec<MoveStat>,
}

#[derive(Deserialize)]
struct Raw {
    moves: Vec<RawMove>,
}

#[derive(Deserialize)]
struct RawMove {
    san: String,
    white: u64,
    draws: u64,
    black: u64,
}

/// Only https://explorer.lichess.org may receive the token.
pub fn check_url(text: &str) -> Result<Url, NetError> {
    let blocked = || NetError::Blocked(text.to_string());
    let url = Url::parse(text).map_err(|_| blocked())?;
    let ok = url.scheme() == "https"
        && url.host_str() == Some("explorer.lichess.org")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    if ok { Ok(url) } else { Err(blocked()) }
}

pub fn explorer_url(db: Database, fen: &str) -> String {
    let path = match db {
        Database::Masters => "masters",
        Database::Players => "lichess",
    };
    let mut url = Url::parse("https://explorer.lichess.org/").expect("constant URL");
    url.set_path(path);
    url.query_pairs_mut().append_pair("fen", fen);
    url.into()
}

pub fn explorer(agent: &ureq::Agent, url: &str, token: &str) -> Result<ExplorerData, NetError> {
    let url = check_url(url)?;
    let token = token.trim();
    if token.is_empty() {
        return Err(NetError::Unauthorised);
    }
    let text = get(agent, url.as_str(), Some(token))?;
    let raw: Raw = serde_json::from_str(&text).map_err(|e| NetError::Data(e.to_string()))?;
    let moves = raw
        .moves
        .into_iter()
        .map(|m| MoveStat { san: m.san, white: m.white, draws: m.draws, black: m.black })
        .collect();
    Ok(ExplorerData { moves })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_explorer_host_is_accepted() {
        assert!(check_url(&explorer_url(Database::Masters, "8/8/8/8/8/8/8/8 w - - 0 1")).is_ok());
        for bad in [
            "http://explorer.lichess.org/masters",
            "https://explorer.lichess.org.evil.example/",
            "https://explorer.lichess.org@evil.example/",
            "https://evil.example/https://explorer.lichess.org",
            "https://explorer.lichess.org:8443/",
        ] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
    }
}
