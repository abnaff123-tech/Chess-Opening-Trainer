//! Move sounds: Lichess's standard set, kept in the `sounds` folder. They are not part
//! of this project; each copy of the app downloads them for itself when they are missing.

use std::{
    fs,
    io::Cursor,
    path::PathBuf,
    sync::{Arc, OnceLock},
    thread,
};

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink};

const SOURCE: &str = "https://raw.githubusercontent.com/lichess-org/lila/\
    afb84c4aa5a4133f671e19d6849b166e9284bd32/public/sound/standard";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Move,
    Capture,
    GameEnd,
}

impl Cue {
    const ALL: [Cue; 3] = [Cue::Move, Cue::Capture, Cue::GameEnd];

    /// Lichess's own file name.
    fn file(self) -> &'static str {
        match self {
            Cue::Move => "Move.mp3",
            Cue::Capture => "Capture.mp3",
            Cue::GameEnd => "GenericNotify.mp3",
        }
    }
}

/// Next to the app, or in the project folder for builds made inside it.
fn folder() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let base = if exe.starts_with(&project) { project } else { exe.parent()?.to_path_buf() };
    Some(base.join("sounds"))
}

fn decodes(bytes: &[u8]) -> bool {
    Decoder::new(Cursor::new(bytes.to_vec())).is_ok()
}

/// In the order of `Cue::ALL`; a slot stays empty until its file has been read.
type Files = Arc<[OnceLock<Vec<u8>>; 3]>;

/// Reads each sound, downloading the missing ones. Offline, the next start tries again.
fn load(files: Files) {
    let dir = folder();
    let agent = crate::net::agent();
    for cue in Cue::ALL {
        let path = dir.as_ref().map(|d| d.join(cue.file()));
        let saved = path.as_ref().and_then(|p| fs::read(p).ok()).filter(|b| decodes(b));
        let bytes = saved.or_else(|| {
            let mut response = agent.get(format!("{SOURCE}/{}", cue.file())).call().ok()?;
            let bytes = response.body_mut().read_to_vec().ok().filter(|b| decodes(b))?;
            // A folder that cannot be written to only means downloading again next time.
            if let (Some(dir), Some(path)) = (&dir, &path) {
                let _ = fs::create_dir_all(dir).and_then(|()| fs::write(path, &bytes));
            }
            Some(bytes)
        });
        if let Some(bytes) = bytes {
            let _ = files[cue as usize].set(bytes);
        }
    }
}

/// Silent if a file is missing or the computer has no usable audio output.
pub struct Sounds {
    device: Option<MixerDeviceSink>,
    files: Files,
}

impl Sounds {
    pub fn new() -> Self {
        let mut device = DeviceSinkBuilder::open_default_sink().ok();
        if let Some(d) = &mut device {
            d.log_on_drop(false);
        }
        let files = Files::default();
        let shared = files.clone();
        // In the background, so a slow connection never delays the window.
        thread::spawn(move || load(shared));
        Sounds { device, files }
    }

    pub fn play(&self, cue: Cue) {
        let (Some(device), Some(bytes)) = (&self.device, self.files[cue as usize].get()) else { return };
        if let Ok(source) = Decoder::new(Cursor::new(bytes.clone())) {
            device.mixer().add(source);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run after the app has downloaded them: `cargo test -- --ignored sounds`.
    #[test]
    #[ignore = "needs the downloaded sound files"]
    fn downloaded_sounds_decode() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("sounds");
        for cue in Cue::ALL {
            let bytes: Arc<[u8]> = fs::read(dir.join(cue.file())).expect(cue.file()).into();
            let samples = Decoder::new(Cursor::new(bytes)).expect(cue.file()).count();
            assert!(samples > 1000, "{cue:?}: {samples}");
        }
    }
}
