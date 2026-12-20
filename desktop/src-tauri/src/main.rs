#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{sync::{Arc,Mutex},time::Duration};
use netdoctor::{self as engine, presentation as p};
use tauri::State;
#[cfg(target_os="linux")]
#[path="../../../src/repair.rs"] mod repair;
#[cfg(not(target_os="linux"))]
#[path="../../../src/repair_unsupported.rs"] mod repair;
#[derive(Default)] struct Gate(Arc<Mutex<()>>);
#[tauri::command]
async fn scan(offline:bool,external:bool,record:bool,gate:State<'_,Gate>)->Result<serde_json::Value,String>{
 let gate=gate.0.clone();
 tauri::async_runtime::spawn_blocking(move||{
 let _guard=gate.try_lock().map_err(|_|"Another operation is running".to_string())?;
 let t=Duration::from_secs(5); let target="1.1.1.1:443".parse::<std::net::SocketAddr>().unwrap();
 let mut c=engine::diagnose("example.com",target,t,offline,false);
 c.extend(engine::advanced::advanced("example.com",target.ip(),t,offline,external && !offline));
 if record {p::save(&p::metrics(&c)).map_err(|e|e.to_string())?;}
 Ok(serde_json::json!({"full":p::report(&c,false),"redacted":p::report(&c,true),"summaries":c.iter().map(p::summary).collect::<Vec<_>>() }))
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn history()->Result<Vec<p::Sample>,String>{tauri::async_runtime::spawn_blocking(||p::history().map_err(|e|e.to_string())).await.map_err(|e|e.to_string())?}
#[tauri::command] async fn repair_action(action:String,confirm:bool,offline:bool,gate:State<'_,Gate>)->Result<String,String>{
 let gate=gate.0.clone();tauri::async_runtime::spawn_blocking(move||{
 let _guard=gate.try_lock().map_err(|_|"Another operation is running".to_string())?;
 if confirm && offline{return Err("Repair blocked in offline mode".into());}
 if action=="undo" {return repair::undo(confirm);}
 let kind=match action.as_str(){"flush-dns"=>repair::Kind::FlushDns,"enable-wifi"=>repair::Kind::EnableWifi,_=>return Err("Unsupported action".into())};
 if confirm {repair::apply(kind)}else{Ok(repair::preview(kind).into())}
 }).await.map_err(|e|e.to_string())?
}
fn main(){tauri::Builder::default().manage(Gate::default()).invoke_handler(tauri::generate_handler![scan,history,repair_action]).run(tauri::generate_context!()).expect("NetDoctor desktop failed");}
