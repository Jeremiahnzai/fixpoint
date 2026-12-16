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
    /// `fwupdmgr get-updates --json` (Linux, fwupd, optional): firmware updates the local
    /// fwupd service already knows of. Never `refresh`, `update`, `install` or `downgrade`.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Fwupdmgr,
    /// `nmcli -t` (Linux, NetworkManager, optional): Wi-Fi radio state, devices, nearby access
    /// points (`device wifi list`, which may ask NetworkManager to rescan) and the link rate.
    /// Never `connect`, `disconnect`, `radio wifi on|off`, `connection` or `--show-secrets`.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Nmcli,
    /// `ping -n -c 1 <IPv4 address>` (Linux, macOS): one echo request for the Traffic tab's
    /// latency. Always a numeric address FixPoint resolved and checked; never `-f`, `-s` or `-i`.
    Ping,
    /// `route -n get default` (macOS): the default gateway. Never `add`, `delete`, `change`
    /// or `flush`.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Route,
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
            Self::Fwupdmgr => &["/usr/bin/fwupdmgr", "/bin/fwupdmgr"],
            Self::Nmcli => &["/usr/bin/nmcli", "/bin/nmcli"],
            Self::Ping => &["/usr/bin/ping", "/bin/ping", "/sbin/ping"],
            Self::Route => &["/sbin/route"],
        }
    }

    /// Environment variables passed through. `systemctl --user` needs the session bus.
    fn keep_env(self) -> &'static [&'static str] {
        match self {
            Self::Systemctl => &["XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS"],
            // NetworkManager is on the system bus; only set in unusual setups.
            Self::Nmcli => &["DBUS_SYSTEM_BUS_ADDRESS"],
            _ => &[],
        }
    }
}

/// Whether `tool` is present at one of its fixed paths.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn installed(tool: Tool) -> bool {
    tool.paths().iter().any(|p| Path::new(p).is_file())
}

/// Output is capped so a misbehaving tool can't grow the app's memory.
const MAX_OUTPUT: u64 = 4 * 1024 * 1024;
const MAX_ERROR: u64 = 16 * 1024;

/// What a finished tool run printed, and how it exited.
pub(crate) struct Ran {
    /// `None` when the tool was ended by a signal.
    pub code: Option<i32>,
    pub stdout: String,
    /// The first part of its error output, for a reason to show.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub stderr: String,
}

/// Reads a pipe on its own thread, up to `cap` bytes, so a full pipe can't block the child.
fn drain<R: Read + Send + 'static>(pipe: Option<R>, cap: u64) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = pipe {
            let _ = (&mut p).take(cap).read_to_end(&mut buf);
            // Keep reading past the cap so the child never blocks on a full pipe.
            let _ = std::io::copy(&mut p, &mut std::io::sink());
        }
        buf
    })
}

/// Runs `tool` with `args` and waits for it, up to `limit`.
pub(crate) fn run_full(tool: Tool, args: &[&str], limit: Duration) -> Result<Ran, String> {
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
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{path} couldn't start: {e}"))?;
    let out = drain(child.stdout.take(), MAX_OUTPUT);
    let err = drain(child.stderr.take(), MAX_ERROR);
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
    let text = |h: std::thread::JoinHandle<Vec<u8>>| String::from_utf8_lossy(&h.join().unwrap_or_default()).into_owned();
    Ok(Ran { code: status.code(), stdout: text(out), stderr: text(err) })
}

/// Runs `tool` with `args` and returns its standard output. A non-zero exit is still `Ok`
/// when the tool printed something (`systemctl show` exits 0 even for unknown units, but
/// other tools differ); callers parse what they need.
pub(crate) fn run(tool: Tool, args: &[&str], limit: Duration) -> Result<String, String> {
    let ran = run_full(tool, args, limit)?;
    if ran.stdout.trim().is_empty() && ran.code != Some(0) {
        let code = ran.code.map_or_else(|| "a signal".to_owned(), |c| format!("exit status {c}"));
        return Err(format!("{} failed ({code})", tool.paths()[0]));
    }
    Ok(ran.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_absolute_paths() {
        for t in [Tool::Systemctl, Tool::Sysctl, Tool::Pmset, Tool::Ioreg, Tool::SystemProfiler, Tool::Smartctl, Tool::Fwupdmgr, Tool::Nmcli, Tool::Ping, Tool::Route] {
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
