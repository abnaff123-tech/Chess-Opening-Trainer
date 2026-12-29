use std::{os::windows::process::CommandExt, process::Command};

pub const ENGINE_BINARY: &str = "stockfish.exe";

/// Stops a console window opening alongside the engine.
pub fn configure_engine(command: &mut Command) {
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}
