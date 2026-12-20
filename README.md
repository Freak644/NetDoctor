# NetDoctor

**Find out why a connection is failing.** Check the local network first, then test name resolution, TCP, HTTPS and reachability. NetDoctor explains what each check observed and what to try next.

Version 1.0.0 · MIT · Rust CLI and terminal dashboard · Tauri desktop · Native Android

## Start on Ubuntu x86-64

Install the combined package from its download folder. It requires glibc 2.39 or later and WebKitGTK 4.1.

```bash
sudo apt install ./NetDoctor-1.0.0-linux-amd64.deb
/usr/bin/netdoctor --version
/usr/bin/netdoctor diagnose --offline
```

Open **NetDoctor** in the application menu or run `netdoctor-desktop`. If an older Cargo install takes precedence, use `type -a netdoctor` to see all copies. The Debian package installs to /usr/bin.

## Find a connection problem

1. Start with **Local only** on desktop. Open **Interfaces** to inspect addresses, routes and DNS settings. Missing permissions or utilities produce an unknown result.
2. Turn off **Local only** to run online checks immediately. **Diagnostics** shows evidence for each result. **Live** samples again ten seconds after each scan finishes.
3. If DNS fails while TCP works, check your resolver and VPN settings. If an HTTPS request works while ping fails, the network may filter ICMP. A single endpoint cannot establish that the whole internet is offline.
4. Under **Privacy**, save a redacted report to Downloads. Review the output before sharing it. A full export can reveal addresses, interface names and resolver configuration.

The desktop and Android apps start locally. **The CLI runs online checks by default.** Use `--offline` for local inspection.

## Command line

On Windows x64, extract the CLI zip and use `.\netdoctor.exe` in PowerShell. On Linux or macOS, use `netdoctor` from your PATH or the release build path.

| Goal | Command |
| --- | --- |
| Local inspection | `netdoctor diagnose --offline` |
| Full connection check | `netdoctor diagnose` |
| Quick check with a shorter probe timeout | `netdoctor quick --timeout 3` |
| Inspect network configuration | `netdoctor routes --verbose` or `netdoctor interfaces --verbose` |
| Check system name resolution | `netdoctor dns --host example.com` |
| Inspect tunnel or firewall state | `netdoctor vpn` or `netdoctor firewall --verbose` |
| Compare public DNS and check for a sign-in page | `netdoctor advanced --external` |
| Watch a live terminal dashboard | `netdoctor dashboard --interval 10` |
| Record five quick scans | `netdoctor monitor --count 5 --interval 10 --record` |
| Read saved summaries | `netdoctor history` |
| Save a shareable JSON report | `netdoctor report --json --redact > report.json` |

The dashboard accepts **d** for details, **r** to refresh, arrow keys to scroll and **q** to quit. Dashboard output is interactive and may contain private details. Use the report command for sharing.

The hostname controls DNS and HTTPS. The independent `--target` accepts an IP and port such as `1.1.1.1:443` for TCP and uses that IP for target ping. A probe timeout is separate from total scan time. Diagnostic exit codes are 0 for no explicit failure, 1 for an observed failure and 2 for usage or operation errors. Unknown results can occur with exit code 0. Inspect the checks as well as the exit code.

## Android

Install the separately signed test APK on Android 8.0 or newer. It uses a separate application ID so an existing NetDoctor installation can stay in place. In **Overview**, check Android's network status, then optionally enable **Allow tests to example.com** and tap **Run site test**. The chart shows TCP connection time. **Tests** explains the results and offers redacted sharing. **History** keeps up to 50 checks if enabled.

See [the Android guide](android/README.md) for the GitHub build, emulator screenshot and test procedure.

## Repairs

NetDoctor does not change network settings during a scan. Preview a repair first.

```bash
netdoctor repair --action flush-dns --dry-run
netdoctor repair --action enable-wifi --dry-run
```

Replace `--dry-run` with `--yes` only when ready. DNS cache flushes cannot be undone. Linux Wi-Fi enable requires NetworkManager and may connect to a saved network. Preview the rollback with `netdoctor undo`. Running `netdoctor undo --yes` can disconnect you. Avoid radio changes on a remote session. On macOS the cache command uses dscacheutil. Windows uses ipconfig. Run the app as a regular user.

## Build from source

Use current stable Rust. The desktop also needs Node.js 24 with npm and the platform prerequisites for Tauri 2. Install the Linux build packages listed in [.github/workflows/ci.yml](.github/workflows/ci.yml) before building the GUI.

```bash
cargo test --locked
cargo build --locked --release
./target/release/netdoctor diagnose --offline
cd desktop
npm ci
npm run build
npm test
npm run tauri -- dev
```

To create the combined Ubuntu package, stop the development app, then run these commands in the repository root after the release CLI and npm dependencies are built.

```bash
(cd desktop && npm run tauri -- build --bundles deb -- --locked)
bash scripts/package-linux.sh
```

The Windows and macOS desktop builds run on native GitHub runners. See [verification results](AUDIT.md) for the platforms tested here, [privacy and security](SECURITY.md) for data handling and [contributing](CONTRIBUTING.md) for the dev branch workflow.
