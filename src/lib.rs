pub mod presentation;
pub mod advanced;
use serde::Serialize;
use std::{process::{Command, Stdio}, io::Read, net::{SocketAddr, TcpStream}, time::{Duration, Instant}, thread};

#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status { Pass, Fail, Unknown, Info }
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Check { pub name: String, pub status: Status, pub detail: String }
impl Check { pub fn new(name: &str, status: Status, detail: impl Into<String>) -> Self { Self { name: name.into(), status, detail: detail.into() } } }

// Drain output concurrently, with a bounded capture size and execution deadline.
pub fn command_status(program: &str, args: &[&str], timeout: Duration) -> Result<(i32, String), String> {
    let mut child = Command::new(program).args(args).env("LC_ALL", "C").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let mut stdout = child.stdout.take().ok_or("missing stdout")?;
    let reader = thread::spawn(move || { let mut kept = Vec::new(); let mut buf = [0u8; 4096]; loop { match stdout.read(&mut buf) { Ok(0) | Err(_) => break, Ok(n) => { let room = 65536usize.saturating_sub(kept.len()); kept.extend_from_slice(&buf[..n.min(room)]); } } } String::from_utf8_lossy(&kept).into_owned() });
    let start = Instant::now();
    loop { match child.try_wait() {
        Ok(Some(status)) => { let output = reader.join().map_err(|_| "output reader failed")?; return Ok((status.code().unwrap_or(-1), output.trim().into())); },
        Ok(None) if start.elapsed() < timeout => thread::sleep(Duration::from_millis(20)),
        _ => { let _ = child.kill(); let _ = child.wait(); return Err(format!("{} timed out or wait failed", program)); }
    } }
}
pub fn command(program: &str, args: &[&str], timeout: Duration) -> Result<String, String> {
    let (code, output) = command_status(program, args, timeout)?;
    if code == 0 { Ok(output) } else { Err(format!("{program} exited with {code}")) }
}
pub mod platform;
pub use platform::{interfaces,routes,ipv6_routes,vpn,firewall,dns_config};
#[cfg(target_os="linux")]
pub fn dns(host: &str, timeout: Duration) -> Check {
    match command("getent", &["ahosts",host],timeout) { Ok(s) if !s.is_empty() => Check::new("dns",Status::Pass,s), Ok(_) => Check::new("dns",Status::Fail,"No addresses returned"), Err(e) => Check::new("dns",Status::Unknown,format!("Name lookup did not complete successfully: {e}")) }
}
#[cfg(target_os="macos")]
pub fn dns(host:&str, timeout:Duration)->Check { match command("dscacheutil", &["-q","host","-a","name",host],timeout){Ok(s) if s.contains("ip_address:") || s.contains("ipv6_address:")=>Check::new("dns",Status::Pass,s),Ok(s)=>Check::new("dns",Status::Unknown,s),Err(e)=>Check::new("dns",Status::Unknown,e)} }
#[cfg(target_os="windows")]
pub fn dns(host:&str, timeout:Duration)->Check { let script=format!("$ErrorActionPreference='Stop'; [System.Net.Dns]::GetHostAddresses('{}') | ForEach-Object {{ $_.IPAddressToString }}",host); if !host.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'.'||b==b'-'){return Check::new("dns",Status::Unknown,"Invalid hostname");} match command("powershell.exe", &["-NoProfile","-NonInteractive","-Command",&script],timeout){Ok(s) if s.lines().any(|l|l.trim().parse::<std::net::IpAddr>().is_ok())=>Check::new("dns",Status::Pass,s),Ok(s)=>Check::new("dns",Status::Unknown,s),Err(e)=>Check::new("dns",Status::Unknown,e)} }
pub fn tcp(name: &str, addr: SocketAddr, timeout: Duration) -> Check { let start = Instant::now(); match TcpStream::connect_timeout(&addr,timeout) { Ok(_) => Check::new(name,Status::Pass,format!("TCP {addr} reachable in {} ms",start.elapsed().as_millis())), Err(e) => Check::new(name,Status::Fail,format!("TCP {addr}: {e}")) } }
pub fn https(host: &str, timeout: Duration) -> Check {
    let url = format!("https://{host}/"); let seconds = timeout.as_secs().max(1).to_string();
    match command(platform::CURL, &["--disable","--silent","--show-error","--output",platform::NULL_DEVICE,"--write-out","%{http_code}","--max-time",&seconds,"--",&url],timeout+Duration::from_secs(1)) { Ok(s) => Check::new("https",Status::Pass,format!("HTTP status {s}; TLS request completed")), Err(e) => Check::new("https",Status::Unknown,e) }
}
pub fn diagnose(host: &str, target: SocketAddr, timeout: Duration, offline: bool, quick: bool) -> Vec<Check> {
    let mut checks = vec![interfaces(),routes()];
    if !quick { checks.extend([ipv6_routes(),dns_config(),vpn()]); }
    if !offline { thread::scope(|s| { let a=s.spawn(|| dns(host,timeout)); let b=s.spawn(|| tcp("tcp",target,timeout)); let c=s.spawn(|| https(host,timeout)); for h in [a,b,c] { checks.push(h.join().unwrap_or_else(|_| Check::new("worker",Status::Unknown,"Worker panicked"))); } }); }
    checks
}
pub fn analyze(checks: &[Check]) -> Vec<String> {
    let status = |name: &str| checks.iter().find(|c| c.name==name).map(|c| &c.status);
    let mut notes = Vec::new();
    if status("tcp")==Some(&Status::Pass) && matches!(status("dns"),Some(Status::Fail | Status::Unknown)) { notes.push("Direct TCP works but name lookup did not succeed. Inspect DNS configuration, NSS, VPN and resolver services.".into()); }
    if status("tcp")==Some(&Status::Fail) { notes.push("The selected TCP endpoint is unreachable. This alone does not prove an internet outage; firewall, VPN or endpoint policy may explain it.".into()); }
    if status("https")==Some(&Status::Unknown) { notes.push("HTTPS was not verified. Check curl availability, proxy settings, DNS and TLS certificates.".into()); }
    if status("gateway")==Some(&Status::Fail) { notes.push("Gateway ICMP loss detected. Check local Wi-Fi/Ethernet; some routers intentionally ignore ping.".into()); }
    if status("packet_loss")==Some(&Status::Fail) { notes.push("ICMP packet loss observed at selected endpoint. Repeat against another endpoint before attributing loss to your ISP.".into()); }
    if matches!(status("dns"),Some(Status::Fail | Status::Unknown)) && (status("dns_1.1.1.1")==Some(&Status::Pass) || status("dns_8.8.8.8")==Some(&Status::Pass)) { notes.push("Public DNS answered while system resolution was not verified. Inspect local resolver configuration and VPN DNS policy.".into()); }
    if status("portal")==Some(&Status::Unknown) { notes.push("Captive portal probe inconclusive. Check browser login prompts, proxy or endpoint restrictions.".into()); }
    if notes.is_empty() { notes.push("No specific fault inferred from available checks. Untested paths may still have problems.".into()); }
    notes
}
#[cfg(test)] mod tests { use super::*; #[test] fn dns_hint() { let c=[Check::new("tcp",Status::Pass,"ok"),Check::new("dns",Status::Unknown,"timeout")]; assert!(analyze(&c)[0].contains("DNS")); } #[test] fn offline_no_probes() { assert!(!diagnose("example.com","1.1.1.1:443".parse().unwrap(),Duration::from_secs(1),true,true).iter().any(|c| c.name=="tcp")); } }
