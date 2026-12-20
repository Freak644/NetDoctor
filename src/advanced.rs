use crate::{command, Check, Status};
use std::{net::IpAddr, time::Duration};

#[cfg(target_os = "linux")]
pub fn gateway(timeout: Duration) -> Check {
    gateway_for("1.1.1.1".parse().unwrap(), timeout)
}
#[cfg(target_os = "linux")]
fn gateway_for(target: IpAddr, timeout: Duration) -> Check {
    match command(
        "ip",
        &[
            if target.is_ipv4() { "-4" } else { "-6" },
            "route",
            "get",
            &target.to_string(),
        ],
        timeout,
    ) {
        Ok(route) => {
            let words: Vec<_> = route.split_whitespace().collect();
            match words.windows(2).find(|w| w[0] == "via").and_then(|w| w[1].parse::<IpAddr>().ok()) {
                Some(ip) => ping_check("gateway", &ip.to_string(), timeout),
                None => Check::new("gateway", Status::Unknown, format!("No next-hop gateway in selected route (possibly on-link or tunnel): {route}")),
            }
        }
        Err(e) => Check::new("gateway", Status::Unknown, e),
    }
}

#[cfg(target_os = "linux")]
pub fn ping_check(name: &str, target: &str, timeout: Duration) -> Check {
    let deadline = timeout.as_secs().max(3).to_string();
    // ping exits 1 on total loss; preserve its summary using a dedicated runner.
    match crate::command_status(
        "ping",
        &["-n", "-c", "4", "-i", "0.2", "-w", &deadline, "--", target],
        Duration::from_secs(timeout.as_secs().max(3) + 2),
    ) {
        Ok((code, output)) if code == 0 || code == 1 => {
            let loss = output
                .lines()
                .find(|l| l.contains("packet loss"))
                .and_then(|l| l.split(',').find(|p| p.contains("packet loss")))
                .and_then(|p| p.split_whitespace().next())
                .and_then(|p| p.trim_end_matches('%').parse::<f64>().ok());
            let status = match loss {
                Some(0.0) => Status::Pass,
                Some(x) if x > 0.0 => Status::Fail,
                _ => Status::Unknown,
            };
            Check::new(name, status, format!("{output}\nRTT mdev is a latency variability estimate, not one-way jitter. ICMP may be filtered."))
        }
        Ok((code, output)) => Check::new(
            name,
            Status::Unknown,
            format!("ping exited {code}: {output}"),
        ),
        Err(e) => Check::new(name, Status::Unknown, e),
    }
}

#[cfg(target_os = "linux")]
pub fn public_dns(host: &str, server: &str, timeout: Duration) -> Check {
    let name = format!("dns_{server}");
    let server = format!("@{server}");
    let limit = format!("+time={}", timeout.as_secs().max(1));
    match command(
        "dig",
        &[
            &server,
            host,
            "A",
            &limit,
            "+tries=1",
            "+noall",
            "+comments",
            "+answer",
        ],
        timeout + Duration::from_secs(2),
    ) {
        Ok(s) => {
            let status = if s.contains("status: NOERROR")
                && s.lines()
                    .any(|l| !l.starts_with(';') && l.split_whitespace().any(|w| w == "A"))
            {
                Status::Pass
            } else {
                Status::Unknown
            };
            Check::new(&name, status, s)
        }
        Err(e) => Check::new(&name, Status::Unknown, e),
    }
}

pub fn portal(timeout: Duration) -> Check {
    let seconds = timeout.as_secs().max(1).to_string();
    match command(
        crate::platform::CURL,
        &[
            "--disable",
            "--silent",
            "--output",
            crate::platform::NULL_DEVICE,
            "--write-out",
            "%{http_code}",
            "--max-time",
            &seconds,
            "--",
            "http://connectivitycheck.gstatic.com/generate_204",
        ],
        timeout + Duration::from_secs(1),
    ) {
        Ok(s) if s == "204" => Check::new(
            "portal",
            Status::Pass,
            "Expected HTTP 204 received; no portal indicated on this path",
        ),
        Ok(s) => Check::new(
            "portal",
            Status::Unknown,
            format!("Unexpected HTTP {s}; possible captive portal, proxy or endpoint filtering"),
        ),
        Err(e) => Check::new("portal", Status::Unknown, e),
    }
}

#[cfg(target_os = "linux")]
pub fn tunnel_indicators() -> Check {
    let links = command(
        "ip",
        &["-details", "-brief", "link"],
        Duration::from_secs(3),
    );
    let processes = command("ps", &["-eo", "comm="], Duration::from_secs(3));
    let mut hints = Vec::new();
    if let Ok(ref s) = links {
        for line in s.lines() {
            let n = line.split_whitespace().next().unwrap_or("");
            if ["tun", "tap", "wg", "tailscale", "zt", "ppp"]
                .iter()
                .any(|p| n.starts_with(*p))
            {
                hints.push(format!("Possible tunnel: {n}"));
            }
        }
    }
    if let Ok(ref s) = processes {
        for n in s.lines().map(str::trim) {
            if ["tor", "openvpn", "tailscaled", "wireguard-go"].contains(&n) {
                hints.push(format!("Process present: {n}"));
            }
        }
    }
    if let Ok(s) = command("ss", &["-lntH"], Duration::from_secs(3)) {
        if s.lines().any(|l| {
            l.split_whitespace()
                .any(|w| w.ends_with(":9050") || w.ends_with(":9150"))
        }) {
            hints.push("Common Tor SOCKS port listening; ownership and routing unverified".into());
        }
    }
    if hints.is_empty() {
        hints.push("No common tunnel indicators found; this does not rule out VPN or Tor".into());
    }
    if links.is_err() || processes.is_err() {
        hints.push("Some local inspection commands failed".into());
    }
    Check::new("tunnel_indicators", Status::Info, hints.join("\n"))
}

pub fn advanced(
    host: &str,
    target: IpAddr,
    timeout: Duration,
    offline: bool,
    external: bool,
) -> Vec<Check> {
    let mut checks = vec![tunnel_indicators()];
    if offline {
        return checks;
    }
    std::thread::scope(|s| {
        #[cfg(target_os = "linux")]
        let a = s.spawn(|| gateway_for(target, timeout));
        #[cfg(not(target_os = "linux"))]
        let a = s.spawn(|| gateway(timeout));
        let b = s.spawn(|| ping_check("packet_loss", &target.to_string(), timeout));
        for h in [a, b] {
            checks.push(
                h.join()
                    .unwrap_or_else(|_| Check::new("worker", Status::Unknown, "Worker panicked")),
            );
        }
        if external {
            let a = s.spawn(|| public_dns(host, "1.1.1.1", timeout));
            let b = s.spawn(|| public_dns(host, "8.8.8.8", timeout));
            let c = s.spawn(|| portal(timeout));
            for h in [a, b, c] {
                checks.push(
                    h.join().unwrap_or_else(|_| {
                        Check::new("worker", Status::Unknown, "Worker panicked")
                    }),
                );
            }
        }
    });
    checks
}

#[cfg(target_os = "macos")]
pub fn gateway(timeout: Duration) -> Check {
    match command("route", &["-n", "get", "default"], timeout) {
        Ok(s) => match s.lines().find_map(|l| {
            l.trim()
                .strip_prefix("gateway:")
                .and_then(|v| v.trim().parse::<IpAddr>().ok())
        }) {
            Some(ip) => ping_check("gateway", &ip.to_string(), timeout),
            None => Check::new("gateway", Status::Unknown, "No IPv4 gateway identified"),
        },
        Err(e) => Check::new("gateway", Status::Unknown, e),
    }
}
#[cfg(target_os = "windows")]
pub fn gateway(timeout: Duration) -> Check {
    let script="Get-NetRoute -AddressFamily IPv4 -DestinationPrefix '0.0.0.0/0' | ForEach-Object { $i=Get-NetIPInterface -InterfaceIndex $_.InterfaceIndex -AddressFamily IPv4; [pscustomobject]@{NextHop=$_.NextHop;Metric=($_.RouteMetric+$i.InterfaceMetric)} } | Sort-Object Metric | Select-Object -First 1 -ExpandProperty NextHop";
    match command(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", script],
        timeout,
    ) {
        Ok(s) => match s.trim().parse::<IpAddr>() {
            Ok(ip) if !ip.is_unspecified() => ping_check("gateway", &ip.to_string(), timeout),
            _ => Check::new("gateway", Status::Unknown, "No IPv4 gateway identified"),
        },
        Err(e) => Check::new("gateway", Status::Unknown, e),
    }
}
#[cfg(target_os = "macos")]
pub fn ping_check(name: &str, target: &str, timeout: Duration) -> Check {
    let ip = match target.parse::<IpAddr>() {
        Ok(ip) => ip,
        Err(_) => return Check::new(name, Status::Unknown, "Invalid IP"),
    };
    let program = if ip.is_ipv6() { "ping6" } else { "ping" };
    match crate::command_status(
        program,
        &["-n", "-c", "4", target],
        timeout + Duration::from_secs(5),
    ) {
        Ok((_, s)) => portable_ping(name, s),
        Err(e) => Check::new(name, Status::Unknown, e),
    }
}
#[cfg(target_os = "windows")]
pub fn ping_check(name: &str, target: &str, timeout: Duration) -> Check {
    let ip = match target.parse::<IpAddr>() {
        Ok(ip) => ip,
        Err(_) => return Check::new(name, Status::Unknown, "Invalid IP"),
    };
    // Only a parsed IP address is interpolated; all other script text is fixed.
    let script=format!("$p=New-Object System.Net.NetworkInformation.Ping; $r=@(1..4 | ForEach-Object {{ try {{ $x=$p.Send('{}', {}); if($x.Status -eq 'Success') {{ [double]$x.RoundtripTime }} }} catch {{ }} }}); $p.Dispose(); if($r.Count -gt 0) {{ $m=($r | Measure-Object -Average -Minimum -Maximum); [Console]::WriteLine(('4 packets transmitted, {{0}} received, {{1}}% packet loss' -f $r.Count,(100-25*$r.Count))); [Console]::WriteLine([string]::Format([Globalization.CultureInfo]::InvariantCulture,'rtt min/avg/max/mdev = {{0}}/{{1}}/{{2}}/NaN ms',$m.Minimum,$m.Average,$m.Maximum)) }} else {{ 'No successful ICMP replies; loss not distinguished from probe errors' }}",ip,timeout.as_millis().min(3000));
    match command(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", &script],
        Duration::from_secs(18),
    ) {
        Ok(s) => portable_ping(name, s),
        Err(e) => Check::new(name, Status::Unknown, e),
    }
}
#[cfg(any(test, not(target_os = "linux")))]
fn portable_ping(name: &str, s: String) -> Check {
    let loss = s.lines().find_map(|l| {
        l.split(',')
            .find(|p| p.contains("packet loss"))
            .and_then(|p| p.split_whitespace().next())
            .and_then(|p| p.trim_end_matches('%').parse::<f64>().ok())
    });
    let status = match loss {
        Some(0.0) => Status::Pass,
        Some(x) if x > 0.0 && x <= 100.0 => Status::Fail,
        _ => Status::Unknown,
    };
    Check::new(
        name,
        status,
        s.replace("round-trip min/avg/max/stddev", "rtt min/avg/max/mdev"),
    )
}
#[cfg(target_os = "macos")]
pub fn public_dns(host: &str, server: &str, timeout: Duration) -> Check {
    let name = format!("dns_{server}");
    let server = format!("@{server}");
    let limit = format!("+time={}", timeout.as_secs().max(1));
    match command(
        "dig",
        &[
            &server,
            host,
            "A",
            &limit,
            "+tries=1",
            "+noall",
            "+comments",
            "+answer",
        ],
        timeout + Duration::from_secs(2),
    ) {
        Ok(s) => {
            let status = if s.contains("status: NOERROR")
                && s.lines()
                    .any(|l| !l.starts_with(';') && l.split_whitespace().any(|w| w == "A"))
            {
                Status::Pass
            } else {
                Status::Unknown
            };
            Check::new(&name, status, s)
        }
        Err(e) => Check::new(&name, Status::Unknown, e),
    }
}
#[cfg(target_os = "windows")]
pub fn public_dns(host: &str, server: &str, timeout: Duration) -> Check {
    let name = format!("dns_{server}");
    if !host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        || host.is_empty()
        || server.parse::<IpAddr>().is_err()
    {
        return Check::new(&name, Status::Unknown, "Invalid DNS input");
    }
    let script=format!("$ErrorActionPreference='Stop'; Resolve-DnsName -Name '{}' -Server '{}' -Type A -DnsOnly -NoHostsFile | Where-Object {{ $_.Type -eq 'A' }} | Select-Object -ExpandProperty IPAddress",host,server);
    match command(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", &script],
        timeout + Duration::from_secs(3),
    ) {
        Ok(s) => {
            let status = if s
                .lines()
                .any(|l| l.trim().parse::<std::net::Ipv4Addr>().is_ok())
            {
                Status::Pass
            } else {
                Status::Unknown
            };
            Check::new(&name, status, s)
        }
        Err(e) => Check::new(&name, Status::Unknown, e),
    }
}
#[cfg(test)]
mod parity_tests {
    use super::*;
    #[test]
    fn portable_loss() {
        assert_eq!(
            portable_ping(
                "packet_loss",
                "4 packets transmitted, 3 packets received, 25.0% packet loss".into()
            )
            .status,
            Status::Fail
        );
        assert_eq!(
            portable_ping("packet_loss", "unavailable".into()).status,
            Status::Unknown
        );
    }
}
#[cfg(not(target_os = "linux"))]
pub fn tunnel_indicators() -> Check {
    let c = crate::platform::vpn();
    Check::new("tunnel_indicators", c.status, c.detail)
}
