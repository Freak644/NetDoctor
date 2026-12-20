use std::process::{Command, Output};
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_netdoctor"))
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn offline_wins_even_with_external_flag() {
    let result = run(&["report", "--json", "--redact", "--offline", "--external"]);
    assert!(result.status.success());
    let value: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(value["redacted"], true);
    for c in value["checks"].as_array().unwrap() {
        assert!(c.get("detail").is_none());
        assert!(matches!(
            c["name"].as_str().unwrap(),
            "interfaces"
                | "routes"
                | "ipv6_routes"
                | "dns_config"
                | "tunnel_interfaces"
                | "tunnel_indicators"
        ));
    }
    assert!(value["metrics"]["latency_ms"].is_null());
}
#[test]
fn previews_require_explicit_confirmation() {
    let result = run(&["repair", "--action", "flush-dns", "--dry-run"]);
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stdout).contains("cannot be restored"));
    for args in [
        vec!["repair", "--action", "flush-dns", "--yes", "--offline"],
        vec!["repair", "--action", "enable-wifi", "--yes", "--dry-run"],
        vec!["undo", "--yes", "--offline"],
        vec!["diagnose", "--offline", "--host", "bad name"],
        vec!["report", "--offline", "--redact"],
        vec!["quick", "--timeout", "0"],
    ] {
        assert_eq!(run(&args).status.code(), Some(2), "{args:?}");
    }
}
#[test]
fn loopback_tcp_measures_a_real_listener() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let result = netdoctor::tcp(
        "tcp",
        listener.local_addr().unwrap(),
        std::time::Duration::from_secs(1),
    );
    assert_eq!(result.status, netdoctor::Status::Pass);
}
#[test]
fn redaction_drops_custom_labels_and_raw_output() {
    let checks = [netdoctor::Check::new(
        "secret.local",
        netdoctor::Status::Fail,
        "192.168.2.4 password",
    )];
    let out = netdoctor::presentation::report(&checks, true).to_string();
    for token in ["secret.local", "192.168", "password", "findings"] {
        assert!(!out.contains(token))
    }
}
