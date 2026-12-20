use netdoctor::{advanced, analyze, Check, Status};
use std::time::Duration;
#[test]
fn offline_advanced_never_probes() {
    let checks = advanced::advanced(
        "example.com",
        "1.1.1.1".parse().unwrap(),
        Duration::from_secs(1),
        true,
        true,
    );
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0].name, "tunnel_indicators");
}
#[test]
fn public_dns_evidence() {
    let checks = [
        Check::new("dns", Status::Unknown, "timeout"),
        Check::new("dns_1.1.1.1", Status::Pass, "answer"),
    ];
    assert!(analyze(&checks).iter().any(|s| s.contains("Public DNS")));
}
#[test]
fn gateway_loss_is_not_proof() {
    let checks = [Check::new("gateway", Status::Fail, "loss")];
    assert!(analyze(&checks).iter().any(|s| s.contains("ignore ping")));
}
