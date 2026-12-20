mod dashboard;
#[cfg(target_os = "linux")]
mod repair;
#[cfg(not(target_os = "linux"))]
#[path = "repair_unsupported.rs"]
mod repair;
use clap::{Parser, Subcommand};
use netdoctor::*;
use std::{net::SocketAddr, process::ExitCode, time::Duration};
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[arg(long, global = true)]
    verbose: bool,
    #[arg(long, global = true, requires = "json")]
    redact: bool,
    #[arg(long, global = true)]
    record: bool,
    #[arg(long, global = true)]
    json: bool,
    #[arg(long, global = true)]
    offline: bool,
    /// Opt in to public DNS and captive portal probes (may bypass configured DNS).
    #[arg(long, global = true)]
    external: bool,
    #[arg(long, global=true, default_value="example.com", value_parser=parse_host)]
    host: String,
    #[arg(long, global = true, default_value = "1.1.1.1:443")]
    target: SocketAddr,
    #[arg(long, global=true, default_value_t=5, value_parser=clap::value_parser!(u64).range(1..=30))]
    timeout: u64,
    #[command(subcommand)]
    command: Option<Action>,
}
fn parse_host(s: &str) -> Result<String, String> {
    if !s.is_empty()
        && s.len() <= 253
        && s.split('.').all(|p| {
            !p.is_empty()
                && p.len() <= 63
                && !p.starts_with('-')
                && !p.ends_with('-')
                && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        Ok(s.into())
    } else {
        Err("Expected a DNS hostname".into())
    }
}
#[derive(Subcommand)]
enum Action {
    Dashboard {
        #[arg(long,default_value_t=10,value_parser=clap::value_parser!(u64).range(1..=3600))]
        interval: u64,
    },
    History,
    Advanced,
    Diagnose,
    Quick,
    Dns,
    Interfaces,
    Routes,
    Vpn,
    Firewall,
    Report,
    Monitor {
        #[arg(long,default_value_t=10,value_parser=clap::value_parser!(u64).range(1..=3600))]
        interval: u64,
        #[arg(long,default_value_t=5,value_parser=clap::value_parser!(u64).range(1..=10000))]
        count: u64,
    },
    Repair {
        #[arg(long)]
        dry_run: bool,
        #[arg(long, value_enum)]
        action: Option<repair::Kind>,
        #[arg(long, conflicts_with = "dry_run")]
        yes: bool,
    },
    Undo {
        #[arg(long)]
        yes: bool,
    },
}
fn emit(checks: &[Check], cli: &Cli) -> bool {
    if cli.record {
        if let Err(e) = presentation::save(&presentation::metrics(checks)) {
            eprintln!("History: {e}");
        }
    }
    if cli.json {
        println!("{}", presentation::report(checks, cli.redact));
    } else {
        println!("NETDOCTOR v{}\n", env!("CARGO_PKG_VERSION"));
        for c in checks {
            let detail = if cli.verbose {
                c.detail.clone()
            } else {
                presentation::summary(c)
            };
            println!("[{:?}] {}: {}", c.status, c.name, detail);
        }
        for n in presentation::findings(checks) {
            println!("- {n}");
        }
    }
    checks.iter().any(|c| c.status == Status::Fail)
}
fn main() -> ExitCode {
    let cli = Cli::parse();
    let t = Duration::from_secs(cli.timeout);
    let run = |quick| {
        if quick {
            diagnose(&cli.host, cli.target, t, cli.offline, true)
        } else {
            scan(&cli.host, cli.target, t, cli.offline, cli.external)
        }
    };
    let checks = match cli.command.as_ref().unwrap_or(&Action::Diagnose) {
        Action::Dashboard { interval } => {
            let (host, target, offline, external) =
                (cli.host.clone(), cli.target, cli.offline, cli.external);
            return match dashboard::run(
                move || scan(&host, target, t, offline, external),
                *interval,
                cli.record,
            ) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("Dashboard: {e}");
                    ExitCode::from(2)
                }
            };
        }
        Action::History => {
            return match presentation::history() {
                Ok(h) => {
                    println!("{}", serde_json::to_string_pretty(&h).unwrap());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(2)
                }
            };
        }
        Action::Advanced => {
            advanced::advanced(&cli.host, cli.target.ip(), t, cli.offline, cli.external)
        }
        Action::Diagnose | Action::Report => run(false),
        Action::Quick => run(true),
        Action::Dns => {
            if cli.offline {
                vec![dns_config()]
            } else {
                vec![dns_config(), dns(&cli.host, t)]
            }
        }
        Action::Interfaces => vec![interfaces()],
        Action::Routes => vec![routes(), ipv6_routes()],
        Action::Vpn => vec![vpn()],
        Action::Firewall => vec![firewall()],
        Action::Monitor { interval, count } => {
            let mut failed = false;
            for i in 0..*count {
                failed |= emit(&run(true), &cli);
                if i + 1 < *count {
                    std::thread::sleep(Duration::from_secs(*interval));
                }
            }
            return ExitCode::from(if failed { 1 } else { 0 });
        }
        Action::Repair {
            dry_run,
            action,
            yes,
        } => {
            if let Some(kind) = action {
                if cli.json {
                    eprintln!("Repair actions require text mode");
                    return ExitCode::from(2);
                }
                println!("{}", repair::preview(*kind));
                if *dry_run || !*yes {
                    return ExitCode::SUCCESS;
                }
                if cli.offline {
                    eprintln!("Repair execution is unavailable in offline mode");
                    return ExitCode::from(2);
                }
                return repair_result(repair::apply(*kind));
            }
            if *yes || !*dry_run {
                eprintln!("Select --action flush-dns or enable-wifi; use --dry-run to preview or --yes to apply.");
                return ExitCode::from(2);
            }
            run(false)
        }
        Action::Undo { yes } => {
            if cli.json || (cli.offline && *yes) {
                eprintln!("Undo execution requires text mode and cannot run in offline mode");
                return ExitCode::from(2);
            }
            return repair_result(repair::undo(*yes));
        }
    };
    ExitCode::from(if emit(&checks, &cli) { 1 } else { 0 })
}

fn repair_result(result: Result<String, String>) -> ExitCode {
    match result {
        Ok(s) => {
            println!("{s}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Repair: {e}");
            ExitCode::from(2)
        }
    }
}
