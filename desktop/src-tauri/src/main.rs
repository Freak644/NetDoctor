#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use netdoctor::{self as engine, presentation as p};
use std::{
    fs::OpenOptions,
    io::Write,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{Manager, State};

#[cfg(target_os = "linux")]
#[path = "../../../src/repair.rs"]
mod repair;
#[cfg(not(target_os = "linux"))]
#[path = "../../../src/repair_unsupported.rs"]
mod repair;

#[derive(Default)]
struct Session {
    pending: Option<(String, Instant)>,
    last: Vec<engine::Check>,
    online: bool,
}
#[derive(Default)]
struct Gate(Arc<Mutex<Session>>);

// Serialize blocking system work off the UI thread. Never queue overlapping scans.
async fn operation<T: Send + 'static>(
    gate: State<'_, Gate>,
    task: impl FnOnce(&mut Session) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let gate = gate.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut session = gate
            .try_lock()
            .map_err(|_| "Another operation is running".to_owned())?;
        task(&mut session)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn scan(
    offline: bool,
    external: bool,
    record: bool,
    gate: State<'_, Gate>,
) -> Result<serde_json::Value, String> {
    operation(gate, move |session| {
        session.pending = None;
        let t = Duration::from_secs(5);
        let target = "1.1.1.1:443".parse().unwrap();
        let checks = engine::scan("example.com", target, t, offline, external);
        let warning = if record {
            p::save(&p::metrics(&checks)).err().map(|e| e.to_string())
        } else {
            None
        };
        session.online = !offline;
        session.last = checks;
        let c = &session.last;
        Ok(serde_json::json!({
            "full":p::report(c,false),
            "summaries":c.iter().map(p::summary).collect::<Vec<_>>(),
            "warning":warning,
            "linux":cfg!(target_os="linux")
        }))
    })
    .await
}

#[tauri::command]
async fn history() -> Result<Vec<p::Sample>, String> {
    tauri::async_runtime::spawn_blocking(|| p::history().map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn clear_history(gate: State<'_, Gate>) -> Result<(), String> {
    operation(gate, |_| {
        engine::history::clear().map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn export_report(
    app: tauri::AppHandle,
    redacted: bool,
    gate: State<'_, Gate>,
) -> Result<String, String> {
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    operation(gate, move |session| {
        if session.last.is_empty() {
            return Err("Run a scan first.".into());
        }
        let kind = if redacted { "redacted" } else { "private" };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let name = format!("netdoctor-{kind}-{now}.json");
        let mut opts = OpenOptions::new();
        opts.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let path = dir.join(&name);
        let mut f = opts.open(&path).map_err(|e| e.to_string())?;
        let report = p::report(&session.last, redacted);
        let bytes = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
        f.write_all(&bytes)
            .and_then(|()| f.sync_all())
            .map_err(|e| e.to_string())?;
        Ok(format!("Saved {name} in Downloads."))
    })
    .await
}

#[tauri::command]
async fn repair_action(
    action: String,
    confirm: bool,
    offline: bool,
    gate: State<'_, Gate>,
) -> Result<String, String> {
    operation(gate, move |session| {
        let pending = session.pending.take();
        if confirm {
            if offline || !session.online {
                return Err("Run an online check before applying repairs.".into());
            }
            if !pending.is_some_and(|(name, when)| {
                name == action && when.elapsed() < Duration::from_secs(60)
            }) {
                return Err("Preview expired. Review the operation again.".into());
            }
        }
        let result = match action.as_str() {
            "undo" => repair::undo(confirm),
            "flush-dns" | "enable-wifi" => {
                let kind = if action == "flush-dns" {
                    repair::Kind::FlushDns
                } else {
                    repair::Kind::EnableWifi
                };
                if confirm {
                    repair::apply(kind)
                } else {
                    Ok(repair::preview(kind).into())
                }
            }
            _ => return Err("Unsupported action".into()),
        }?;
        if !confirm {
            session.pending = Some((action, Instant::now()))
        }
        Ok(result)
    })
    .await
}
fn main() {
    tauri::Builder::default()
        .manage(Gate::default())
        .invoke_handler(tauri::generate_handler![
            scan,
            history,
            clear_history,
            export_report,
            repair_action
        ])
        .run(tauri::generate_context!())
        .expect("NetDoctor desktop failed");
}
