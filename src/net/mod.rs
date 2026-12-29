//! HTTP rules shared by Lichess and Chess.com.

pub mod chesscom;
pub mod database;
pub mod lichess;

use std::{thread, time::Duration};

#[derive(Debug, thiserror::Error)]
pub enum NetError {
    #[error("address not allowed: {0}")]
    Blocked(String),
    #[error("not found")]
    NotFound,
    #[error("the Lichess token was rejected or is missing")]
    Unauthorised,
    #[error("too many requests; try again in a minute")]
    RateLimited,
    #[error("server returned HTTP {0}")]
    Status(u16),
    #[error("network error: {0}")]
    Transport(String),
    #[error("unexpected reply: {0}")]
    Data(String),
}

const USER_AGENT: &str = concat!("ChessOpeningTrainer/", env!("CARGO_PKG_VERSION"), " (desktop app)");

pub fn agent() -> ureq::Agent {
    // ring builds with the normal C compiler; the default provider also needs
    // CMake and NASM on Windows. Fails harmlessly if already installed.
    #[allow(deprecated)] // deprecated only for lacking post-quantum key exchange
    let _ = rustls::crypto::ring::default_provider().install_default();
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent(USER_AGENT)
        .build()
        .into()
}

/// One request. After HTTP 429 the calling thread waits, which holds back
/// the next request to the same service, since each service has one thread.
pub fn get(agent: &ureq::Agent, url: &str, token: Option<&str>) -> Result<String, NetError> {
    let mut request = agent.get(url);
    if let Some(t) = token {
        request = request.header("Authorization", &format!("Bearer {t}"));
    }
    let mut response = request.call().map_err(|e| NetError::Transport(e.to_string()))?;
    match response.status().as_u16() {
        200 => response
            .body_mut()
            .with_config()
            .limit(50 * 1024 * 1024)
            .read_to_string()
            .map_err(|e| NetError::Transport(e.to_string())),
        401 | 403 => Err(NetError::Unauthorised),
        404 => Err(NetError::NotFound),
        429 => {
            thread::sleep(Duration::from_secs(60));
            Err(NetError::RateLimited)
        }
        other => Err(NetError::Status(other)),
    }
}
