//! Saved settings and progress, plus the Lichess token in the OS keychain.

use std::{fs, io, path::{Path, PathBuf}};

use serde::{Deserialize, Serialize};

use crate::{engine::profile::Profile, training::OpeningProgress, ui::theme::Theme};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveData {
    pub openings: OpeningProgress,
    pub theme: Theme,
    pub perf: Profile,
    pub bot_elo: Option<u32>,
    pub cc_user: String,
}

pub fn default_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "ChessOpeningTrainer").map(|d| d.data_dir().join("save.json"))
}

/// A file that cannot be parsed is renamed so it can be recovered.
pub fn load(path: &Path) -> (SaveData, Option<String>) {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (SaveData::default(), None),
        Err(e) => return (SaveData::default(), Some(format!("Could not read saved data: {e}"))),
    };
    match serde_json::from_str(&text) {
        Ok(data) => (data, None),
        Err(_) => {
            let stamp = crate::now();
            let backup = path.with_extension(format!("corrupt-{stamp}.json"));
            let note = match fs::rename(path, &backup) {
                Ok(()) => format!("Saved data was damaged. It was kept as {}", backup.display()),
                Err(e) => format!("Saved data is damaged and could not be moved: {e}"),
            };
            (SaveData::default(), Some(note))
        }
    }
}

pub fn save(path: &Path, data: &SaveData) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(data)?)?;
    fs::rename(&tmp, path)
}

fn entry() -> Result<keyring::Entry, keyring::Error> {
    keyring::Entry::new("ChessOpeningTrainer", "lichess-token")
}

pub fn load_token() -> Option<String> {
    entry().ok()?.get_password().ok()
}

/// Returns false if there is no keychain; the token then lasts for this session.
pub fn save_token(token: &str) -> bool {
    let Ok(e) = entry() else { return false };
    if token.is_empty() {
        matches!(e.delete_credential(), Ok(()) | Err(keyring::Error::NoEntry))
    } else {
        e.set_password(token).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_corrupt_file() {
        let dir = std::env::temp_dir().join(format!("cot-store-{}", std::process::id()));
        let path = dir.join("save.json");
        let data = SaveData { cc_user: "abc".into(), ..Default::default() };
        save(&path, &data).unwrap();
        save(&path, &data).unwrap(); // overwrite works on every platform
        assert_eq!(load(&path).0.cc_user, "abc");
        fs::write(&path, "{not json").unwrap();
        let (fresh, note) = load(&path);
        assert!(fresh.cc_user.is_empty() && note.is_some() && !path.exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
