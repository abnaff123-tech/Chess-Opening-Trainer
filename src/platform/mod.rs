//! Everything that differs between operating systems. The compiler picks one file.

#[cfg(target_os = "linux")]
#[path = "linux/linux.rs"]
mod os;

#[cfg(target_os = "windows")]
#[path = "windows/win.rs"]
mod os;

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
compile_error!("Only Linux and Windows are supported.");

pub use os::{ENGINE_BINARY, configure_engine};
