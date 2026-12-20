//! Platform-specific read-only command adapters. No shell interpolation.
use crate::{command, Check, Status};
use std::time::Duration;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(target_os = "macos")]
pub use macos::*;
#[cfg(target_os = "windows")]
pub use windows::*;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
compile_error!("NetDoctor supports Linux, Windows and macOS targets");
pub fn inspect(name: &str, program: &str, args: &[&str]) -> Check {
    match command(program, args, Duration::from_secs(5)) {
        Ok(s) => Check::new(
            name,
            Status::Info,
            if s.is_empty() { "No entries".into() } else { s },
        ),
        Err(e) => Check::new(name, Status::Unknown, e),
    }
}
pub fn unsupported(name: &str) -> Check {
    Check::new(name, Status::Unknown, "Unsupported on this platform")
}
pub const NULL_DEVICE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };
pub const CURL: &str = if cfg!(windows) { "curl.exe" } else { "curl" };
