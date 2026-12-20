use super::*;
pub fn interfaces() -> Check {
    inspect("interfaces", "ifconfig", &["-a"])
}
pub fn routes() -> Check {
    inspect("routes", "netstat", &["-rn", "-f", "inet"])
}
pub fn ipv6_routes() -> Check {
    inspect("ipv6_routes", "netstat", &["-rn", "-f", "inet6"])
}
pub fn vpn() -> Check {
    inspect("tunnel_interfaces", "scutil", &["--nc", "list"])
}
pub fn firewall() -> Check {
    inspect(
        "firewall",
        "/usr/libexec/ApplicationFirewall/socketfilterfw",
        &["--getglobalstate"],
    )
}
pub fn dns_config() -> Check {
    inspect("dns_config", "scutil", &["--dns"])
}
