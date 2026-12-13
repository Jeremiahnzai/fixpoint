//! Read-only helper programs on Linux and macOS (H3). Only the tools listed in [`Tool`] can
//! run, each from fixed absolute paths, with an argument array (never a shell string), a
//! cleared environment, no stdin and a time limit. Nothing here changes the system: every
//! call site passes query arguments only.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The only programs this crate may start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tool {
    /// `systemctl show` (Linux): service state.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Systemctl,
    /// `sysctl -n` (macOS): model and CPU facts.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Sysctl,
    /// `pmset -g` (macOS): power source and Low Power Mode.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Pmset,
    /// `ioreg -r -c AppleSmartBattery` (macOS): battery capacity and cycles.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Ioreg,
    /// `system_profiler -json <type>` (macOS): devices and drives.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    SystemProfiler,
    /// `smartctl --json=c --info --health /dev/<disk>` (Linux, smartmontools, optional):
    /// a drive's SMART verdict. Read-only; never `--smart=on`, `--test` or `--set`.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Smartctl,
}

impl Tool {
    fn paths(self) -> &'static [&'static str] {
        match self {
            Self::Systemctl => &["/usr/bin/systemctl", "/bin/systemctl"],
            Self::Sysctl => &["/usr/sbin/sysctl"],
            Self::Pmset => &["/usr/bin/pmset"],
            Self::Ioreg => &["/usr/sbin/ioreg"],
            Self::SystemProfiler => &["/usr/sbin/system_profiler"],
            Self::Smartctl => &["/usr/sbin/smartctl", "/usr/bin/smartctl", "/sbin/smartctl"],
        }
    }

    /// Environment variables passed through. `systemctl --user` needs the session bus.
    fn keep_env(self) -> &'static [&'static str] {
        match self {
            Self::Systemctl => &["XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS"],
            _ => &[],
        }
    }
}

/// Output is capped so a misbehaving tool can't grow the app's memory.
const MAX_OUTPUT: u64 = 4 * 1024 * 1024;

/// Runs `tool` with `args` and returns its standard output. A non-zero exit is still `Ok`
/// when the tool printed something (`systemctl show` exits 0 even for unknown units, but
/// other tools differ); callers parse what they need.
pub(crate) fn run(tool: Tool, args: &[&str], limit: Duration) -> Result<String, String> {
    let path = tool
        .paths()
        .iter()
        .find(|p| Path::new(p).is_file())
        .ok_or_else(|| format!("{} isn't installed", tool.paths()[0]))?;
    let mut cmd = Command::new(path);
    cmd.args(args).env_clear().env("LC_ALL", "C").env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
    for key in tool.keep_env() {
        if let Some(v) = std::env::var_os(key) {
            cmd.env(key, v);
        }
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{path} couldn't start: {e}"))?;
    let mut stdout = child.stdout.take().ok_or("no output pipe")?;
    // Read on a thread so a full pipe can't block the child while we wait for it.
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = (&mut stdout).take(MAX_OUTPUT).read_to_end(&mut buf);
        buf
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() >= limit => {
                // Our own child, by handle: safe to stop.
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{path} didn't answer within {} s", limit.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(e) => return Err(format!("{path}: {e}")),
        }
    };
    let out = String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned();
    if out.trim().is_empty() && !status.success() {
        return Err(format!("{path} failed ({status})"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_absolute_paths() {
        for t in [Tool::Systemctl, Tool::Sysctl, Tool::Pmset, Tool::Ioreg, Tool::SystemProfiler, Tool::Smartctl] {
            assert!(t.paths().iter().all(|p| p.starts_with('/')), "{t:?}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn systemctl_answers_or_says_why() {
        match run(Tool::Systemctl, &["show", "--property=LoadState", "dbus.service"], Duration::from_secs(5)) {
            Ok(out) => assert!(out.contains("LoadState="), "{out}"),
            Err(e) => assert!(!e.is_empty()),
        }
    }
}
