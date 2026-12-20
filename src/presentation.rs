use crate::{Check, Status};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sample {
    pub timestamp: u64,
    pub latency_ms: Option<f64>,
    pub loss_pct: Option<f64>,
    pub state: String,
}
pub fn metrics(checks: &[Check]) -> Sample {
    let ping = checks
        .iter()
        .find(|c| c.name == "packet_loss")
        .map(|c| c.detail.as_str())
        .unwrap_or("");
    let latency_ms = ping
        .lines()
        .find(|l| l.starts_with("rtt "))
        .and_then(|l| l.split_once('='))
        .and_then(|(_, v)| v.trim().split('/').nth(1))
        .and_then(|v| v.parse().ok());
    let loss_pct = ping
        .lines()
        .find(|l| l.contains("packet loss"))
        .and_then(|l| l.split(',').find(|p| p.contains("packet loss")))
        .and_then(|p| p.split_whitespace().next())
        .and_then(|p| p.trim_end_matches('%').parse().ok());
    let state = if checks.iter().any(|c| c.status == Status::Fail) {
        "failure observed"
    } else if checks
        .iter()
        .any(|c| c.name == "https" && c.status == Status::Pass)
    {
        "HTTPS reachable"
    } else {
        "unverified"
    };
    Sample {
        timestamp: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        latency_ms,
        loss_pct,
        state: state.into(),
    }
}
pub use crate::history::{history, history_path, save};
pub fn findings(c: &[Check]) -> Vec<String> {
    let mut notes = crate::analyze(c);
    let route = c
        .iter()
        .find(|x| x.name == "routes" && x.status == Status::Info);
    let ipv6 = c
        .iter()
        .find(|x| x.name == "ipv6_routes" && x.status == Status::Info);
    let unreachable = c
        .iter()
        .any(|x| x.name == "tcp" && x.detail.contains("Network is unreachable"));
    if cfg!(target_os = "linux")
        && !c
            .iter()
            .any(|x| x.name == "https" && x.status == Status::Pass)
        && unreachable
        && route.is_some_and(|x| !x.detail.lines().any(|l| l.starts_with("default ")))
        && ipv6.is_some_and(|x| !x.detail.lines().any(|l| l.starts_with("default ")))
    {
        notes.insert(0,"Likely missing uplink or route: no default IPv4/IPv6 route observed and TCP reports network unreachable. Reconnect Wi-Fi/Ethernet or inspect routing policy.".into());
    }
    if !c
        .iter()
        .any(|x| x.name == "tcp" || x.name == "https" || x.name == "packet_loss")
    {
        notes.insert(0, "Connectivity not tested in this inspection.".into());
    }
    notes
}
pub fn summary(c: &Check) -> String {
    if c.status == Status::Unknown
        || (c.status == Status::Fail && !matches!(c.name.as_str(), "gateway" | "packet_loss"))
    {
        return c.detail.lines().next().unwrap_or("").into();
    }
    if !cfg!(target_os = "linux")
        && ["interfaces", "routes", "ipv6_routes"].contains(&c.name.as_str())
    {
        return "Platform inventory collected; use --verbose".into();
    }
    match c.name.as_str() {
        "interfaces" => format!("{} interfaces listed", c.detail.lines().count()),
        "routes" | "ipv6_routes" => {
            if c.detail.lines().any(|l| l.starts_with("default ")) {
                "Default route observed".into()
            } else {
                "No default route observed".into()
            }
        }
        "dns_config" => "Resolver configuration inspected".into(),
        "tunnel_interfaces" => "Link inventory inspected".into(),
        "dns" if c.status == Status::Pass => "Name resolution succeeded".into(),
        "gateway" | "packet_loss" => c
            .detail
            .lines()
            .filter(|l| l.contains("packet loss") || l.starts_with("rtt "))
            .collect::<Vec<_>>()
            .join(" | "),
        _ => c.detail.lines().next().unwrap_or("").into(),
    }
}
pub fn report(c: &[Check], redact: bool) -> serde_json::Value {
    if redact {
        let checks:Vec<_>=c.iter().map(|x|serde_json::json!({"name":match x.name.as_str(){"dns_1.1.1.1"=>"public_dns_1","dns_8.8.8.8"=>"public_dns_2",n if matches!(n,"interfaces"|"routes"|"ipv6_routes"|"dns_config"|"tunnel_interfaces"|"dns"|"tcp"|"https"|"tunnel_indicators"|"gateway"|"packet_loss"|"portal"|"firewall")=>n,_=>"other"},"status":x.status})).collect();
        serde_json::json!({"schema_version":2,"redacted":true,"checks":checks,"metrics":metrics(c)})
    } else {
        serde_json::json!({"schema_version":2,"checks":c,"findings":findings(c),"metrics":metrics(c)})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redaction() {
        let c = [Check::new("interfaces", Status::Info, "secret 10.0.0.1")];
        assert!(!report(&c, true).to_string().contains("secret"));
    }
    #[test]
    fn parse() {
        let c = [Check::new(
            "packet_loss",
            Status::Pass,
            "4 packets transmitted, 4 received, 0% packet loss\nrtt min/avg/max/mdev = 1/2/3/4 ms",
        )];
        assert_eq!(metrics(&c).latency_ms, Some(2.0));
    }
}
