# Security and privacy

Report a security issue privately to the maintainer through GitHub private vulnerability reporting if available. Include the version, platform, expected behavior and minimal reproduction. Keep IP addresses, Wi-Fi names, resolver settings and raw reports out of public issues.

## Network use

- Desktop starts in Local only mode. Android starts with a snapshot from the OS. The CLI runs online diagnostics unless `--offline` is supplied. Local inspection does not ask NetDoctor to send network probes. OS services can perform their own network activity.
- Online desktop and CLI checks use system DNS and HTTPS for example.com, direct TCP to 1.1.1.1 port 443, and ICMP to the target and gateway where supported. Direct probes may take a different path from browser traffic. Custom CLI host and target options change the destinations.
- Opting into external tests queries 1.1.1.1 and 8.8.8.8 for the selected name and requests the HTTP status at connectivitycheck.gstatic.com/generate_204. This can disclose names outside your configured resolver. The plain HTTP portal check is only a hint. Avoid using internal hostnames with this option.
- Android site tests resolve example.com and use direct TCP and HTTPS on the selected network. Repeated checks consume data. The remote endpoint can observe the connection. No analytics service is configured.

## Local data and changes

- CLI recording requires `--record`. CLI and desktop share up to 120 timestamped aggregate rows in netdoctor/history.jsonl under XDG_STATE_HOME or ~/.local/state on Linux and macOS, or LOCALAPPDATA on Windows. Clear them under History on desktop.
- Android stores up to 50 summaries in private app preferences when saving is enabled. Clearing history does not delete exports or reports already shared.
- Rust redacted JSON keeps fixed check labels, outcomes, timestamp and performance metrics. Android redacted shares retain transport, counts, flags and timings. Review even redacted output before sending. Full reports and interactive views may reveal sensitive configuration.
- Linux Wi-Fi rollback data is separate under netdoctor-repair in the state directory. Only confirm an undo if you intend to disable Wi-Fi. No automatic elevation is performed. The desktop requires a recent matching preview before applying a change.
- The provided test APK and unsigned desktop builds are for evaluation. Use your own protected signing identities before broad distribution. Do not publish credentials, debug keys or private reports.
