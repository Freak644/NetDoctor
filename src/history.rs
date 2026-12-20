//! Bounded JSONL storage shared by the CLI, TUI and desktop.
use crate::presentation::Sample;
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const ROWS: usize = 120;
const MAX_READ: u64 = 128 * 1024;

pub fn history_path() -> io::Result<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
    }
    .filter(|p| p.is_absolute())
    .ok_or_else(|| io::Error::other("No absolute state directory"))?;
    Ok(base.join("netdoctor/history.jsonl"))
}

fn read_tail(path: &Path) -> io::Result<Vec<Sample>> {
    let meta = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        result => result?,
    };
    if !meta.is_file() {
        return Err(io::Error::other("Expected a regular history file"));
    }
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(meta.len().saturating_sub(MAX_READ)))?;
    let mut bytes = Vec::new();
    file.take(MAX_READ).read_to_end(&mut bytes)?;
    let mut rows: Vec<Sample> = bytes
        .split(|&x| x == b'\n')
        .rev()
        .filter(|s| s.len() < 1024)
        .filter_map(|s| serde_json::from_slice::<Sample>(s).ok())
        .filter(|r| {
            matches!(
                r.state.as_str(),
                "failure observed" | "HTTPS reachable" | "unverified"
            )
        })
        .take(ROWS)
        .collect();
    rows.reverse();
    Ok(rows)
}

// A transient conflict should not lose a sample, but a stalled writer must
// not freeze the dashboard. Only retry lock acquisition, never the write.
fn acquire_history_lock(file: &File) -> io::Result<()> {
    let start = Instant::now();
    let budget = Duration::from_millis(500);
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(()),
            Err(TryLockError::Error(err)) => return Err(err),
            Err(TryLockError::WouldBlock) => {
                let remaining = budget.saturating_sub(start.elapsed());
                if remaining.is_zero() {
                    return Err(io::Error::new(io::ErrorKind::WouldBlock, "History is busy"));
                }
                std::thread::sleep(remaining.min(Duration::from_millis(10)));
            }
        }
    }
}

fn update(path: &Path, sample: Option<&Sample>) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing state directory"))?;
    fs::create_dir_all(dir)?;
    if !fs::symlink_metadata(dir)?.is_dir() {
        return Err(io::Error::other("Invalid state directory"));
    }
    let mut opts = OpenOptions::new();
    opts.create(true).read(true).write(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
        #[cfg(target_os = "linux")]
        opts.custom_flags(libc::O_NOFOLLOW);
    }
    let lock = opts.open(dir.join("history.lock"))?;
    acquire_history_lock(&lock)?;
    // Release explicitly, even if reading or replacing the history failed.
    // Waiting for the last descriptor to close can delay lock release.
    let result = write_locked(dir, path, sample);
    let released = lock.unlock();
    result.and(released)
}

fn write_locked(dir: &Path, path: &Path, sample: Option<&Sample>) -> io::Result<()> {
    let mut rows = read_tail(path)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    if let Some(s) = sample {
        rows.push(s.clone());
        for row in rows.iter().skip(rows.len().saturating_sub(ROWS)) {
            serde_json::to_writer(&mut tmp, row)?;
            tmp.write_all(b"\n")?;
        }
    }
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}
pub fn save(s: &Sample) -> io::Result<()> {
    update(&history_path()?, Some(s))
}
pub fn clear() -> io::Result<()> {
    update(&history_path()?, None)
}
pub fn history() -> io::Result<Vec<Sample>> {
    read_tail(&history_path()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caps_and_clears_old_samples() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.jsonl");
        fs::write(&path, vec![b'a'; 250000]).unwrap();
        for i in 0..124 {
            let row = Sample {
                timestamp: i,
                latency_ms: Some(1.2),
                loss_pct: Some(0.),
                state: "HTTPS reachable".into(),
            };
            update(&path, Some(&row)).unwrap();
        }
        let rows = read_tail(&path).unwrap();
        assert_eq!(rows.len(), 120);
        assert_eq!(rows[0].timestamp, 4);
        update(&path, None).unwrap();
        assert!(read_tail(&path).unwrap().is_empty());
    }

    #[test]
    fn busy_history_preserves_data_and_recovers_after_unlock() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.jsonl");
        fs::write(&path, b"preserve me").unwrap();
        let owner = File::create(dir.path().join("history.lock")).unwrap();
        owner.try_lock().unwrap();
        let err = update(&path, None).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::WouldBlock);
        assert_eq!(fs::read(&path).unwrap(), b"preserve me");
        owner.unlock().unwrap();
        update(&path, None).unwrap();
        assert!(fs::read(&path).unwrap().is_empty());
    }

    #[test]
    fn failed_update_releases_lock() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.jsonl");
        fs::create_dir(&path).unwrap();
        assert!(update(&path, None).is_err());
        fs::remove_dir(&path).unwrap();
        update(&path, None).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn refuses_redirected_history() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.jsonl");
        std::os::unix::fs::symlink("/dev/null", &path).unwrap();
        assert!(read_tail(&path).is_err());
        assert!(update(&path, None).is_err());
    }
}
