use super::*;
pub fn interfaces() -> Check {
    inspect("interfaces", "ip", &["-brief", "address"])
}
pub fn routes() -> Check {
    inspect("routes", "ip", &["route", "show", "table", "all"])
}
pub fn ipv6_routes() -> Check {
    inspect("ipv6_routes", "ip", &["-6", "route", "show"])
}
pub fn vpn() -> Check {
    inspect("tunnel_interfaces", "ip", &["-brief", "link"])
}
pub fn firewall() -> Check {
    inspect("firewall", "nft", &["list", "ruleset"])
}
pub fn dns_config() -> Check {
    match std::fs::read_to_string("/etc/resolv.conf") {
        Ok(s) => Check::new("dns_config", Status::Info, s),
        Err(e) => Check::new("dns_config", Status::Unknown, e.to_string()),
    }
}
