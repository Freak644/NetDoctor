# NetDoctor

A privacy-first, read-only Linux network diagnostic CLI written in Rust. Early MVP, not a production-certified repair utility.

## Build
Install Rust stable and Cargo, then on Debian/Ubuntu/Kali install runtime tools:

```sh
sudo apt install iproute2 curl libc-bin
cargo build --release
cargo test
./target/release/netdoctor diagnose
cargo install --path .
```

Optional: `nftables` for firewall inspection. Reading firewall rules may require elevated privileges; basic diagnostics do not. Do not run the entire program as root unnecessarily.

## Usage

```sh
netdoctor quick
netdoctor diagnose --offline
netdoctor diagnose --host example.com --target 1.1.1.1:443 --timeout 5
netdoctor dns
netdoctor interfaces
netdoctor routes
netdoctor vpn
netdoctor firewall
netdoctor monitor --interval 10 --count 5
netdoctor report --json > report.json
netdoctor repair --dry-run
```

`--offline` skips active external probes. Default active probes contact the configured hostname (DNS and HTTPS) and TCP endpoint. HTTPS honors curl proxy environment settings; direct TCP may follow different routing. No telemetry or uploads. Reports can contain private IPs, DNS servers and firewall rules; review before sharing. JSON monitor output is newline-delimited JSON.

Exit codes: 0 no explicit failed check (unknown checks may remain), 1 explicit failed check, 2 unsupported operation or CLI usage error.

## Limitations
- Linux only; relies on ip, getent, curl and optional nft. No native Windows or Android adapters yet.
- Tunnel command lists interfaces, not proof of VPN or Tor use. Firewall command inspects nftables only.
- No gateway reachability, packet loss, IPv6 active connectivity or captive portal detection yet.
- DNS uses the system NSS resolver, not independent DNS protocol tests. HTTPS verifies a request, not general internet availability.
- Direct TCP failure is endpoint-specific. No automatic repairs or undo; dry-run prints findings only.
- Dependencies are not locked in this initial source distribution. Generate and commit Cargo.lock after validating the build.
- Source was prepared without a Rust toolchain available for compilation; run CI and local tests before publishing.

## License
MIT. See LICENSE.

## v0.2.0 advanced diagnostics
Install optional tools: `sudo apt install iputils-ping dnsutils procps`.

- `netdoctor diagnose` now includes gateway, ICMP loss/RTT and tunnel indicators.
- `netdoctor advanced` runs only the new checks.
- `netdoctor advanced --external` additionally queries Cloudflare and Google DNS directly and requests Google's HTTP 204 endpoint. These probes can bypass configured DNS policy; do not enable them on privacy-sensitive networks without understanding the routing. Even ordinary direct TCP and ICMP probes may bypass application proxies. Use `--offline` to avoid active probes entirely.
- Gateway lookup uses a fixed IPv4 route lookup; it may not represent all policy routes or the selected target. Tunnel indicators are heuristic, not proof of routing or conflict. ICMP loss may reflect filtering; RTT mdev is not one-way jitter. Portal results are inconclusive when the endpoint is blocked or redirected.
- No persistent history, TUI, automatic repair or active IPv6-specific gateway test yet.
- JSON schema remains version 1 with additional check names. Existing commands remain supported.

The earlier limitations section describes v0.1.0; gateway, packet loss and optional DNS/portal probes are now implemented as described above. Compilation and live testing of this release are still required.

## v0.3.0

- `netdoctor dashboard` opens the interactive terminal view; R refreshes, D toggles details, Q exits. `--interval 10` controls repeat delay after completion.
- `netdoctor diagnose --verbose` restores detailed output.
- `netdoctor report --json --redact` exports status-only checks and aggregate metrics, omitting raw details and findings. Review before sharing.
- `netdoctor dashboard --record` or `netdoctor diagnose --record` opts into local aggregate history; `netdoctor history` reads the latest 120 samples. The JSONL file grows until manually removed (`$XDG_STATE_HOME/netdoctor/history.jsonl`, or `~/.local/state/netdoctor/history.jsonl`). No raw addresses are stored by this feature.
- JSON schema version is now 2. Existing check fields remain for non-redacted reports.
- Dashboard repeats active probes unless `--offline` is set; public DNS and portal checks remain opt-in with `--external`. Direct probes may bypass application proxies. Tor process/port indicators do not prove Tor routing.
- Linux only; no automatic repair. Dashboard history graph omits missing latency samples rather than treating them as zero. No persistent history unless explicitly requested.

## Explicit repairs (0.4.0)

Repairs are never automatic. Preview with `netdoctor repair --action flush-dns --dry-run` or `netdoctor repair --action enable-wifi --dry-run`. Apply only after reviewing the risks by replacing `--dry-run` with `--yes`. DNS cache flushing uses systemd-resolved and cannot be undone. Wi-Fi enabling uses NetworkManager and can trigger saved-network auto-connect. `netdoctor undo` previews restoring the recorded disabled radio state; `netdoctor undo --yes` performs it. Do not undo over a remote connection that depends on Wi-Fi. Undo restores only radio state, not connections or other changes. Do not run concurrent repair/undo commands or change radio state independently while a rollback record is pending. The journal is local under `$XDG_STATE_HOME/netdoctor-repair` (or `~/.local/state/netdoctor-repair`). No sudo is invoked automatically. OS authorization may be required. Run `netdoctor diagnose` after repairs to check connectivity. Offline mode rejects repair execution. No firewall, VPN, DNS server or connection profile edits are supported.

## v0.6.0 platform support

Windows uses PowerShell and curl.exe; macOS uses route, ping/ping6, dig and curl. Gateway selection is IPv4 only; Windows selects the lowest combined route/interface metric, not necessarily the actual path for every destination. Windows ICMP uses .NET Ping; total probe failure is unknown, and RTT variability is not measured. macOS uses native ping summaries. External DNS remains opt-in. DNS cache flush is available on all three platforms (macOS dscacheutil only, not mDNSResponder restart). Wi-Fi recovery and rollback remain Linux-only. Linux repair and undo use a nonblocking advisory lock scoped to the current state directory, not a system-wide lock. Never run repair concurrently from different accounts. No automatic privilege escalation. Native compilation and runtime tests are pending. Raw reports can expose identifiers; use --json --redact.

## Desktop preview (v0.7.0)

The CLI remains at the repository root. Desktop source is in `desktop/`.
Install Node.js, Rust and Tauri 2 platform prerequisites. On Ubuntu install
`libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`.
Run `cd desktop && npm install && npm run tauri -- dev`.
For a native executable without installer packaging run `npm run tauri -- build --no-bundle`.
Offline mode defaults on; disable it explicitly for network probes. History is opt-in.
Report export uses the webview download mechanism; verify behavior on each OS.
Repairs reuse the CLI implementation and require preview and confirmation in the UI.
No elevation is performed. Desktop build and native behavior are experimental.

## Android v0.8.0
See [android/README.md](android/README.md) for the native Android application and build instructions. Desktop placeholder icons are now included.
