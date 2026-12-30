use std::process::Command;

pub const ENGINE_BINARY: &str = "stockfish";

/// Linux needs no extra setup before the engine starts.
pub fn configure_engine(_command: &mut Command) {}
