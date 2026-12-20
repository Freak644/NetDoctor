//! Explicit, narrowly scoped repairs. Never invoke sudo or a shell.
use clap::ValueEnum;
use netdoctor::command;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::PathBuf,
    time::Duration,
};
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Kind {
    FlushDns,
    EnableWifi,
}
fn run(program: &str, args: &[&str]) -> Result<String, String> {
    command(program, args, Duration::from_secs(15))
}
fn wifi() -> Result<String, String> {
    let s = run("nmcli", &["radio", "wifi"])?;
    match s.as_str() {
        "enabled" | "disabled" => Ok(s),
        _ => Err("Unexpected Wi-Fi radio state".into()),
    }
}
// OS advisory lock is released on process exit, including crashes.
fn lock() -> Result<fs::File, String> {
    let path = journal()?.with_file_name("repair.lock");
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|e| e.to_string())?;
    use std::os::fd::AsRawFd;
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("Another repair or undo is running".into());
    }
    Ok(f)
}
fn journal() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .ok_or("No state directory")?;
    if !base.is_absolute() {
        return Err("State directory must be absolute".into());
    }
    let dir = base.join("netdoctor-repair");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let meta = fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err("Unsafe journal directory".into());
    }
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    Ok(dir.join("wifi.pending"))
}
pub fn preview(kind: Kind) -> &'static str {
    match kind {
        Kind::FlushDns => "Flush systemd-resolved DNS cache. No DNS settings are changed. Cache contents cannot be restored. Requires authorization if enforced by the OS.",
        Kind::EnableWifi => "Enable NetworkManager Wi-Fi radio. Saved networks may auto-connect. Undo can disable Wi-Fi again, which may disconnect this machine. No connection profiles are edited."
    }
}
pub fn apply(kind: Kind) -> Result<String, String> {
    let _lock = lock()?;
    match kind {
        Kind::FlushDns => {
            run("resolvectl", &["flush-caches"])?;
            Ok("DNS cache flush accepted. Run diagnose to verify name resolution; no rollback available.".into())
        }
        Kind::EnableWifi => {
            if wifi()? == "enabled" {
                return Ok("Wi-Fi already enabled; no change made.".into());
            }
            let path = journal()?;
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
                .map_err(|e| {
                    format!("Cannot create rollback record (existing record may require undo): {e}")
                })?;
            file.write_all(b"wifi-disabled-v1\n")
                .and_then(|_| file.sync_all())
                .map_err(|e| e.to_string())?;
            drop(file);
            run("nmcli", &["radio", "wifi", "on"])
                .map_err(|e| format!("Repair not confirmed: {e}. Rollback record retained."))?;
            if wifi()? != "enabled" {
                return Err("Wi-Fi enable not verified; rollback record retained".into());
            }
            Ok("Wi-Fi radio enabled and verified. Run diagnose to check connectivity. Undo is available.".into())
        }
    }
}
pub fn undo(confirm: bool) -> Result<String, String> {
    let _lock = lock()?;
    let path = journal()?;
    let meta =
        fs::symlink_metadata(&path).map_err(|e| format!("No accessible rollback record: {e}"))?;
    if !meta.is_file() || meta.len() != 17 {
        return Err("Invalid rollback record".into());
    }
    if fs::read_to_string(&path).map_err(|e| e.to_string())? != "wifi-disabled-v1\n" {
        return Err("Invalid rollback record".into());
    }
    if !confirm {
        return Ok(
            "Undo preview: disable Wi-Fi radio (may disconnect you). Use undo --yes to confirm."
                .into(),
        );
    }
    if wifi()? == "enabled" {
        run("nmcli", &["radio", "wifi", "off"])?;
    }
    if wifi()? != "disabled" {
        return Err("Rollback not verified; record retained".into());
    }
    fs::remove_file(path).map_err(|e| e.to_string())?;
    Ok("Wi-Fi radio restored to disabled state and verified.".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn previews_disclose_risk() {
        assert!(preview(Kind::EnableWifi).contains("disconnect"));
        assert!(preview(Kind::FlushDns).contains("cannot be restored"));
    }
}
