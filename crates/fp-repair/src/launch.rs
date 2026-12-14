//! Starts `fp-helper` and relays its events (§6.3). Elevated runs go through the OS prompt
//! (`ShellExecuteExW` with the `runas` verb); declining it is reported as
//! [`HostError::ElevationDenied`]. The helper writes JSON lines to a fresh file in the
//! user's temp folder, which is read here while it runs and deleted afterwards.
//!
//! The arguments are fixed: an allowlisted action ID, its JSON parameters hex-encoded (so
//! no quoting can change their meaning, H3) and the progress file's path.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use fp_model::helper::{HelperEvent, HelperRequest};

use crate::host::{ActionSink, HostError};
use crate::system::HelperRunner;
use crate::verify::ActionReport;

const POLL: Duration = Duration::from_millis(200);
static RUN: AtomicU32 = AtomicU32::new(0);

/// Lowercase hex of the parameters' UTF-8 bytes.
pub fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

/// Reads complete lines appended since the last call.
#[derive(Default)]
struct Tail {
    pending: Vec<u8>,
}

impl Tail {
    fn lines(&mut self, file: &mut File) -> Vec<String> {
        let _ = file.read_to_end(&mut self.pending);
        let Some(last) = self.pending.iter().rposition(|&b| b == b'\n') else { return Vec::new() };
        let done: Vec<u8> = self.pending.drain(..=last).collect();
        String::from_utf8_lossy(&done).lines().map(str::to_owned).collect()
    }
}

#[derive(Default)]
struct Outcome {
    done: Option<ActionReport>,
    rejected: Option<String>,
}

fn relay(line: &str, sink: &mut dyn ActionSink, out: &mut Outcome) {
    let Ok(ev) = serde_json::from_str::<HelperEvent>(line) else { return };
    match ev {
        HelperEvent::Started { .. } => {}
        HelperEvent::Step { step } => sink.step(&step),
        HelperEvent::Progress { percent, text } => sink.progress(percent, &text),
        HelperEvent::Line { text } => sink.line(&text),
        HelperEvent::Health { stage, healthy, text } => sink.health(&stage, healthy, &text),
        HelperEvent::Done { ok, detail, restart } => out.done = Some(ActionReport { ok, detail, restart }),
        HelperEvent::Rejected { reason } => out.rejected = Some(reason),
        other @ (HelperEvent::Bytes { .. }
        | HelperEvent::Gate { .. }
        | HelperEvent::Staged { .. }
        | HelperEvent::Published { .. }
        | HelperEvent::Exit { .. }) => sink.event(&other),
    }
}

/// A started helper process.
trait Proc {
    /// Waits up to `POLL`; `Some(exit code)` once it has exited.
    fn poll(&mut self) -> Option<u32>;
}

pub struct Launcher {
    exe: PathBuf,
}

impl Launcher {
    /// `fp-helper.exe` next to the app's own executable, where the installer puts it.
    pub fn beside_app() -> Self {
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_default()
            .join(if cfg!(windows) { "fp-helper.exe" } else { "fp-helper" });
        Self { exe }
    }

    pub fn new(exe: PathBuf) -> Self {
        Self { exe }
    }
}

impl HelperRunner for Launcher {
    fn run(&self, req: &HelperRequest, elevate: bool, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
        if !self.exe.is_file() {
            return Err(HostError::Failed("FixPoint's repair helper is missing. Reinstalling FixPoint puts it back.".into()));
        }
        let n = RUN.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("fixpoint-helper-{}-{n}.jsonl", std::process::id()));
        File::create(&path).map_err(|e| HostError::Failed(format!("The progress file couldn't be created: {e}")))?;
        let result = supervise(&self.exe, req, elevate, &path, sink);
        let _ = fs::remove_file(&path);
        result
    }
}

fn supervise(exe: &Path, req: &HelperRequest, elevate: bool, path: &Path, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
    let args = [req.action_id().to_owned(), hex(&req.params_json()), path.to_string_lossy().into_owned()];
    let mut child: Box<dyn Proc> = if elevate { platform::elevated(exe, &args)? } else { plain(exe, &args)? };
    let mut file = File::open(path).map_err(|e| HostError::Failed(format!("The progress file couldn't be read: {e}")))?;
    let (mut tail, mut out) = (Tail::default(), Outcome::default());
    let code = loop {
        let exited = child.poll();
        for line in tail.lines(&mut file) {
            relay(&line, sink, &mut out);
        }
        if let Some(code) = exited {
            break code;
        }
    };
    if let Some(reason) = out.rejected {
        return Err(HostError::Failed(format!("The helper refused the request: {reason}")));
    }
    out.done.ok_or_else(|| HostError::Failed(format!("The helper stopped without reporting a result (exit code {code}).")))
}

struct Plain(std::process::Child);

impl Proc for Plain {
    fn poll(&mut self) -> Option<u32> {
        match self.0.try_wait() {
            Ok(Some(status)) => Some(status.code().map_or(u32::MAX, |c| c as u32)),
            Ok(None) => {
                std::thread::sleep(POLL);
                None
            }
            Err(_) => Some(u32::MAX),
        }
    }
}

fn plain(exe: &Path, args: &[String]) -> Result<Box<dyn Proc>, HostError> {
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let child = cmd.spawn().map_err(|e| HostError::Failed(format!("The repair helper couldn't start: {e}")))?;
    Ok(Box::new(Plain(child)))
}

#[cfg(windows)]
mod platform {
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use super::{Proc, POLL};
    use crate::host::HostError;

    const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;
    const SEE_MASK_NOASYNC: u32 = 0x0000_0100;
    const SEE_MASK_FLAG_NO_UI: u32 = 0x0000_0400;
    const SW_HIDE: i32 = 0;
    const ERROR_CANCELLED: i32 = 1223;
    const WAIT_OBJECT_0: u32 = 0;

    /// `SHELLEXECUTEINFOW` (shellapi.h).
    #[repr(C)]
    #[allow(dead_code)]
    struct ShellExecuteInfo {
        size: u32,
        mask: u32,
        hwnd: isize,
        verb: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show: i32,
        inst_app: isize,
        id_list: *mut c_void,
        class: *const u16,
        hkey_class: isize,
        hot_key: u32,
        icon_or_monitor: isize,
        process: isize,
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteExW(info: *mut ShellExecuteInfo) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn WaitForSingleObject(handle: isize, ms: u32) -> u32;
        fn GetExitCodeProcess(handle: isize, code: *mut u32) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    struct Elevated(isize);

    impl Proc for Elevated {
        fn poll(&mut self) -> Option<u32> {
            let ms = u32::try_from(POLL.as_millis()).unwrap_or(200);
            // SAFETY: `self.0` is the process handle ShellExecuteExW returned; it stays open
            // until drop.
            unsafe {
                if WaitForSingleObject(self.0, ms) != WAIT_OBJECT_0 {
                    return None;
                }
                let mut code = 0u32;
                Some(if GetExitCodeProcess(self.0, &mut code) != 0 { code } else { u32::MAX })
            }
        }
    }

    impl Drop for Elevated {
        fn drop(&mut self) {
            // SAFETY: closing the handle we own, once.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    /// The parameters string. Every argument is either an allowlisted ID, hex digits or a
    /// temp-folder path (which can't contain `"`), so quoting the path is enough.
    fn parameters(args: &[String]) -> String {
        match args {
            [action, params, path] => format!("{action} {params} \"{path}\""),
            _ => String::new(),
        }
    }

    pub(super) fn elevated(exe: &Path, args: &[String]) -> Result<Box<dyn Proc>, HostError> {
        let verb = wide(OsStr::new("runas"));
        let file = wide(exe.as_os_str());
        let params = wide(OsStr::new(&parameters(args)));
        let mut info = ShellExecuteInfo {
            size: u32::try_from(std::mem::size_of::<ShellExecuteInfo>()).unwrap_or(0),
            mask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            hwnd: 0,
            verb: verb.as_ptr(),
            file: file.as_ptr(),
            parameters: params.as_ptr(),
            directory: std::ptr::null(),
            show: SW_HIDE,
            inst_app: 0,
            id_list: std::ptr::null_mut(),
            class: std::ptr::null(),
            hkey_class: 0,
            hot_key: 0,
            icon_or_monitor: 0,
            process: 0,
        };
        // SAFETY: every pointer refers to a NUL-terminated buffer that outlives the call.
        let ok = unsafe { ShellExecuteExW(&mut info) } != 0;
        if !ok {
            let err = std::io::Error::last_os_error();
            return Err(if err.raw_os_error() == Some(ERROR_CANCELLED) {
                HostError::ElevationDenied
            } else {
                HostError::Failed(format!("The repair helper couldn't start: {err}"))
            });
        }
        if info.process == 0 {
            return Err(HostError::Failed("Windows didn't return the helper's process".into()));
        }
        Ok(Box::new(Elevated(info.process)))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parameters_quote_only_the_path() {
            let args = ["cleanup".to_owned(), "7b7d".to_owned(), r"C:\Users\A B\Temp\fixpoint-helper-1-0.jsonl".to_owned()];
            assert_eq!(parameters(&args), r#"cleanup 7b7d "C:\Users\A B\Temp\fixpoint-helper-1-0.jsonl""#);
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::path::Path;

    use super::Proc;
    use crate::host::HostError;

    pub(super) fn elevated(_exe: &Path, _args: &[String]) -> Result<Box<dyn Proc>, HostError> {
        Err(HostError::Failed("Administrator repairs run on Windows only in this version.".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_is_lowercase_pairs() {
        assert_eq!(hex("{\"a\":1}"), "7b2261223a317d");
    }

    #[test]
    fn tail_returns_only_complete_lines() {
        let path = std::env::temp_dir().join(format!("fp-tail-{}.jsonl", std::process::id()));
        fs::write(&path, "one\ntw").unwrap();
        let mut f = File::open(&path).unwrap();
        let mut t = Tail::default();
        assert_eq!(t.lines(&mut f), ["one"]);
        fs::write(&path, "one\ntwo\n").unwrap();
        assert_eq!(t.lines(&mut f), ["two"]);
        let _ = fs::remove_file(path);
    }
}
