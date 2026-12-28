//! Where the Stockfish program is on disk.
use std::path::PathBuf;

/// Unpacks the built-in engine on first use.
#[cfg(bundled)]
pub fn path() -> Option<PathBuf> {
    const BYTES: &[u8] = include_bytes!(env!("ENGINE"));
    let folder = eframe::storage_dir(crate::APP_ID)?;
    let file = folder.join(format!("stockfish-{}{}", BYTES.len(), std::env::consts::EXE_SUFFIX));
    if std::fs::metadata(&file).map_or(true, |m| m.len() != BYTES.len() as u64) {
        std::fs::create_dir_all(&folder).ok()?;
        // Write under another name so an interrupted copy is never run.
        let partial = file.with_extension("partial");
        std::fs::write(&partial, BYTES).ok()?;
        #[cfg(unix)]
        std::fs::set_permissions(&partial, std::os::unix::fs::PermissionsExt::from_mode(0o755)).ok()?;
        std::fs::rename(&partial, &file).ok()?;
    }
    Some(file)
}

/// Development builds without the engine packed in look for it on the PATH.
#[cfg(not(bundled))]
pub fn path() -> Option<PathBuf> {
    Some(PathBuf::from("stockfish"))
}
