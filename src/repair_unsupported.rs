use clap::ValueEnum;
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Kind {
    FlushDns,
    EnableWifi,
}
pub fn preview(kind: Kind) -> &'static str {
    match kind {Kind::FlushDns=>"Flush OS DNS cache without changing DNS settings. Cache contents cannot be restored; OS authorization may be required.",Kind::EnableWifi=>"Wi-Fi repair unsupported on this platform; no changes will be made."}
}
pub fn apply(kind: Kind) -> Result<String, String> {
    match kind {
        Kind::EnableWifi => Err("Wi-Fi repair unsupported on this platform".into()),
        Kind::FlushDns => {
            let (program, args): (&str, &[&str]) = if cfg!(windows) {
                ("ipconfig.exe", &["/flushdns"])
            } else {
                ("dscacheutil", &["-flushcache"])
            };
            netdoctor::command(program, args, std::time::Duration::from_secs(15))?;
            Ok("Cache flush command completed. Run diagnose to verify resolution. No rollback available; macOS mDNSResponder is not restarted.".into())
        }
    }
}
pub fn undo(_: bool) -> Result<String, String> {
    Err("No reversible repair supported on this platform".into())
}
