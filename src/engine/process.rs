use std::{
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, channel},
    thread,
    time::{Duration, Instant},
};

pub const BINARY: &str = if cfg!(windows) { "stockfish.exe" } else { "stockfish" };

/// Looks next to the app, then in `bin/` for development. Never the working directory.
pub fn find_engine() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let mut places = vec![dir.join(BINARY), dir.join("bin").join(BINARY)];
    // Builds inside the project folder also use the project's bin/.
    let project = Path::new(env!("CARGO_MANIFEST_DIR"));
    if exe.starts_with(project) {
        places.push(project.join("bin").join(BINARY));
    }
    places.into_iter().find(|p| p.is_file())
}

pub struct Engine {
    child: Child,
    stdin: ChildStdin,
    pub lines: Receiver<String>,
    /// The `UCI_Elo` limits reported at start-up.
    pub elo_range: (u32, u32),
}

impl Engine {
    pub fn start(path: &Path) -> io::Result<Self> {
        let mut command = Command::new(path);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = command.spawn()?;
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = child.stdout.take().expect("stdout is piped");
        let (tx, lines) = channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self { child, stdin, lines, elo_range: (1320, 3190) })
    }

    /// Starts the engine and completes the UCI handshake with these options.
    pub fn launch(path: &Path, threads: u32, hash_mb: u32) -> io::Result<Self> {
        let mut engine = Self::start(path)?;
        engine.send("uci")?;
        engine.read_options(Duration::from_secs(20))?;
        engine.send(&format!("setoption name Threads value {threads}"))?;
        engine.send(&format!("setoption name Hash value {hash_mb}"))?;
        engine.ready()?;
        Ok(engine)
    }

    /// Reads the reply to `uci`, up to `uciok`.
    fn read_options(&mut self, timeout: Duration) -> Result<(), WaitError> {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self.lines.recv_timeout(left)?;
            if line == "uciok" {
                return Ok(());
            }
            if let Some(range) = elo_range(&line) {
                self.elo_range = range;
            }
        }
    }

    pub fn ready(&mut self) -> io::Result<()> {
        self.send("isready")?;
        Ok(self.wait_for("readyok", Duration::from_secs(60))?)
    }

    pub fn send(&mut self, command: &str) -> io::Result<()> {
        writeln!(self.stdin, "{command}")?;
        self.stdin.flush()
    }

    /// Discards output until a line starts with `word`.
    pub fn wait_for(&mut self, word: &str, timeout: Duration) -> Result<(), WaitError> {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self.lines.recv_timeout(left)?;
            if line.split_whitespace().next() == Some(word) {
                return Ok(());
            }
        }
    }

    /// `start_fen` must already be validated: Stockfish exits on bad input.
    pub fn position(&mut self, start_fen: &str, moves: &[String]) -> io::Result<()> {
        let mut command = format!("position fen {start_fen}");
        if !moves.is_empty() {
            command.push_str(" moves ");
            command.push_str(&moves.join(" "));
        }
        self.send(&command)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum WaitError {
    #[error("the engine stopped responding")]
    Timeout,
    #[error("the engine process exited")]
    Exited,
}

impl From<RecvTimeoutError> for WaitError {
    fn from(e: RecvTimeoutError) -> Self {
        match e {
            RecvTimeoutError::Timeout => WaitError::Timeout,
            RecvTimeoutError::Disconnected => WaitError::Exited,
        }
    }
}

impl From<WaitError> for io::Error {
    fn from(e: WaitError) -> Self {
        io::Error::other(e)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn elo_range(line: &str) -> Option<(u32, u32)> {
    let rest = line.strip_prefix("option name UCI_Elo type spin ")?;
    let words: Vec<&str> = rest.split_whitespace().collect();
    let after = |key| words.iter().position(|&w| w == key).and_then(|i| words.get(i + 1)?.parse().ok());
    let (min, max) = (after("min")?, after("max")?);
    (min <= max).then_some((min, max))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_elo_limits() {
        let line = "option name UCI_Elo type spin default 1320 min 1320 max 3190";
        assert_eq!(elo_range(line), Some((1320, 3190)));
        assert_eq!(elo_range("option name Hash type spin default 16 min 1 max 9"), None);
    }
}
