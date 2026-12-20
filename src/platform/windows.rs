use super::*;
pub fn interfaces() -> Check {
    inspect("interfaces", "ipconfig.exe", &["/all"])
}
pub fn routes() -> Check {
    inspect("routes", "route.exe", &["print", "-4"])
}
pub fn ipv6_routes() -> Check {
    inspect("ipv6_routes", "route.exe", &["print", "-6"])
}
pub fn vpn() -> Check {
    inspect(
        "tunnel_interfaces",
        "netsh.exe",
        &["interface", "show", "interface"],
    )
}
pub fn firewall() -> Check {
    inspect(
        "firewall",
        "netsh.exe",
        &["advfirewall", "show", "allprofiles"],
    )
}
pub fn dns_config() -> Check {
    inspect("dns_config", "ipconfig.exe", &["/all"])
}
