//! Runs a fixed System32 tool with an argument array (H3): no shell, no command string,
//! no window. The tool's path comes from Windows, never from `PATH`. The one exception is
//! [`run_uninstaller`]: an app's own uninstaller, at a path the helper read from the registry
//! and checked itself (`win::uninstall`), shown in its own window and waited for.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::ffi::system32;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn command(exe: &str, args: &[&str]) -> Result<Command, String> {
    use std::os::windows::process::CommandExt;
    let path = system32().ok_or("The Windows system folder couldn't be found")?.join(exe);
    let mut cmd = Command::new(path);
    cmd.args(args).stdin(Stdio::null()).creation_flags(CREATE_NO_WINDOW);
    Ok(cmd)
}

fn code(status: std::process::ExitStatus) -> i64 {
    status.code().map_or(-1, i64::from)
}

/// Runs the tool and discards its output; returns its exit code.
pub fn run_quiet(exe: &str, args: &[&str]) -> Result<i64, String> {
    let mut cmd = command(exe, args)?;
    cmd.stdout(Stdio::null()).stderr(Stdio::null());
    let status = cmd.status().map_err(|e| format!("{exe} couldn't run: {e}"))?;
    Ok(code(status))
}

/// sfc writes UTF-16 when its output is redirected; other tools write the console code page.
fn looks_utf16(bytes: &[u8]) -> bool {
    let odd_zeros = bytes.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
    bytes.len() >= 4 && odd_zeros * 4 >= bytes.len()
}

fn decode_as(bytes: &[u8], utf16: bool) -> String {
    if utf16 {
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

/// Text from a tool, whichever encoding it used.
#[cfg(test)]
fn decode(bytes: &[u8]) -> String {
    decode_as(bytes, looks_utf16(bytes))
}

/// Byte offset just past the last line break (`\n` or `\r`).
fn last_break(buf: &[u8], utf16: bool) -> Option<usize> {
    if utf16 {
        let units = buf.as_chunks::<2>().0;
        units.iter().rposition(|c| *c == [b'\n', 0] || *c == [b'\r', 0]).map(|i| (i + 1) * 2)
    } else {
        buf.iter().rposition(|&b| b == b'\n' || b == b'\r').map(|i| i + 1)
    }
}

fn lines(text: &str, on_line: &mut impl FnMut(&str)) {
    for line in text.split(['\n', '\r']).map(str::trim).filter(|l| !l.is_empty()) {
        on_line(line);
    }
}

/// Runs the tool, calling `on_line` for each line (or `\r`-separated progress update) of
/// its output as it arrives. Returns the exit code.
pub fn run_streamed(exe: &str, args: &[&str], mut on_line: impl FnMut(&str)) -> Result<i64, String> {
    let mut cmd = command(exe, args)?;
    cmd.stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| format!("{exe} couldn't run: {e}"))?;
    let mut out = child.stdout.take().ok_or("no output pipe")?;
    let (mut buf, mut chunk, mut utf16) = (Vec::new(), [0u8; 4096], None);
    loop {
        let n = out.read(&mut chunk).unwrap_or(0);
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        let wide = *utf16.get_or_insert_with(|| looks_utf16(&buf));
        if let Some(cut) = last_break(&buf, wide) {
            let done: Vec<u8> = buf.drain(..cut).collect();
            lines(&decode_as(&done, wide), &mut on_line);
        }
    }
    lines(&decode_as(&buf, utf16.unwrap_or(false)), &mut on_line);
    let status = child.wait().map_err(|e| e.to_string())?;
    Ok(code(status))
}

const CREATE_SUSPENDED: u32 = 0x0000_0004;
const TH32CS_SNAPTHREAD: u32 = 0x0000_0004;
const THREAD_SUSPEND_RESUME: u32 = 0x0002;
/// `JobObjectBasicAccountingInformation`, `JobObjectBasicLimitInformation`.
const JOB_ACCOUNTING: i32 = 1;
const JOB_LIMITS: i32 = 2;
/// Processes the uninstaller starts may leave the job if they ask to; FixPoint then stops
/// waiting for them rather than making their start fail.
const JOB_OBJECT_LIMIT_BREAKAWAY_OK: u32 = 0x0000_0800;
const INVALID_HANDLE: isize = -1;
const WAIT_EVERY: Duration = Duration::from_millis(500);

#[allow(dead_code)] // filled in for Windows, not read back here
#[repr(C)]
#[derive(Default)]
struct JobAccounting {
    total_user_time: i64,
    total_kernel_time: i64,
    period_user_time: i64,
    period_kernel_time: i64,
    page_faults: u32,
    total_processes: u32,
    active_processes: u32,
    terminated_processes: u32,
}

#[allow(dead_code)] // filled in for Windows, not read back here
#[repr(C)]
#[derive(Default)]
struct JobLimits {
    per_process_user_time: i64,
    per_job_user_time: i64,
    flags: u32,
    min_working_set: usize,
    max_working_set: usize,
    active_process_limit: u32,
    affinity: usize,
    priority_class: u32,
    scheduling_class: u32,
}

#[allow(dead_code)] // filled in for Windows, not read back here
#[repr(C)]
struct ThreadEntry {
    size: u32,
    usage: u32,
    thread_id: u32,
    owner_process_id: u32,
    base_priority: i32,
    delta_priority: i32,
    flags: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateJobObjectW(security: *const std::ffi::c_void, name: *const u16) -> isize;
    fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
    fn SetInformationJobObject(job: isize, class: i32, info: *const std::ffi::c_void, len: u32) -> i32;
    fn QueryInformationJobObject(job: isize, class: i32, info: *mut std::ffi::c_void, len: u32, returned: *mut u32) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
    fn Thread32First(snapshot: isize, entry: *mut ThreadEntry) -> i32;
    fn Thread32Next(snapshot: isize, entry: *mut ThreadEntry) -> i32;
    fn OpenThread(access: u32, inherit: i32, id: u32) -> isize;
    fn ResumeThread(thread: isize) -> u32;
    fn CloseHandle(h: isize) -> i32;
}

/// A handle closed on drop.
struct Handle(isize);

impl Drop for Handle {
    fn drop(&mut self) {
        if self.0 != 0 && self.0 != INVALID_HANDLE {
            // SAFETY: a handle this value owns, closed once.
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// Resumes every thread of a process started suspended (std doesn't expose the thread handle).
fn resume(pid: u32) -> Result<(), String> {
    // SAFETY: a plain snapshot call; the handle is owned below.
    let snap = Handle(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) });
    if snap.0 == INVALID_HANDLE {
        return Err("Windows couldn't list the uninstaller's threads".into());
    }
    let mut e = ThreadEntry { size: std::mem::size_of::<ThreadEntry>() as u32, usage: 0, thread_id: 0, owner_process_id: 0, base_priority: 0, delta_priority: 0, flags: 0 };
    let mut resumed = 0;
    // SAFETY: `e.size` is set as Toolhelp requires; the snapshot is open.
    let mut more = unsafe { Thread32First(snap.0, &mut e) } != 0;
    while more {
        if e.owner_process_id == pid {
            // SAFETY: opening a thread by ID with only the resume right; the handle is owned.
            let t = Handle(unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, e.thread_id) });
            // SAFETY: a valid thread handle (checked) from OpenThread.
            if t.0 != 0 && unsafe { ResumeThread(t.0) } != u32::MAX {
                resumed += 1;
            }
        }
        // SAFETY: as for Thread32First.
        more = unsafe { Thread32Next(snap.0, &mut e) } != 0;
    }
    if resumed == 0 {
        return Err("The uninstaller couldn't be started".into());
    }
    Ok(())
}

fn active_processes(job: &Handle) -> u32 {
    let mut info = JobAccounting::default();
    // SAFETY: `info` matches JOBOBJECT_BASIC_ACCOUNTING_INFORMATION and its size is passed.
    let ok = unsafe {
        QueryInformationJobObject(job.0, JOB_ACCOUNTING, (&mut info as *mut JobAccounting).cast(), std::mem::size_of::<JobAccounting>() as u32, std::ptr::null_mut())
    };
    if ok == 0 {
        0
    } else {
        info.active_processes
    }
}

/// Starts an app's own uninstaller with an argument array, in its own visible window (no
/// shell, H3), and waits until it and every program it started have exited: many
/// uninstallers copy themselves elsewhere and exit straight away. Returns the first
/// program's exit code. `timeout` bounds the wait; the uninstaller is never killed.
pub fn run_uninstaller(exe: &Path, args: &[String], timeout: Duration) -> Result<i64, String> {
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    // SAFETY: an unnamed job with default security; the handle is owned below.
    let job = Handle(unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) });
    if job.0 == 0 {
        return Err("Windows couldn't prepare to follow the uninstaller".into());
    }
    let limits = JobLimits { flags: JOB_OBJECT_LIMIT_BREAKAWAY_OK, ..JobLimits::default() };
    // SAFETY: `limits` matches JOBOBJECT_BASIC_LIMIT_INFORMATION and its size is passed.
    unsafe { SetInformationJobObject(job.0, JOB_LIMITS, (&limits as *const JobLimits).cast(), std::mem::size_of::<JobLimits>() as u32) };
    let mut child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_SUSPENDED)
        .spawn()
        .map_err(|e| format!("The uninstaller couldn't start: {e}"))?;
    // SAFETY: the child's process handle is valid while `child` lives.
    let assigned = unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle() as isize) } != 0;
    if let Err(e) = resume(child.id()) {
        let _ = child.kill(); // it never ran: still suspended
        return Err(e);
    }
    let started = Instant::now();
    let status = child.wait().map_err(|e| e.to_string())?;
    while assigned && active_processes(&job) > 0 && started.elapsed() < timeout {
        std::thread::sleep(WAIT_EVERY);
    }
    Ok(code(status))
}

/// The first percentage in a line ("Verification 42% complete", "[==  10.0%  ]").
pub fn percent(line: &str) -> Option<f32> {
    let i = line.find('%')?;
    let head = &line[..i];
    let start = head.rfind(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(0, |j| j + 1);
    head[start..].parse::<f32>().ok().filter(|p| (0.0..=100.0).contains(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages() {
        assert_eq!(percent("Verification 42% complete."), Some(42.0));
        assert_eq!(percent("[==========                 18.3%                ]"), Some(18.3));
        assert_eq!(percent("no number"), None);
        assert_eq!(percent("100 %"), None);
    }

    #[test]
    fn utf16_output_is_detected() {
        let units: Vec<u8> = "Verification 5% complete.\r\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(decode(&units), "Verification 5% complete.\r\n");
        assert_eq!(decode(b"plain ascii\n"), "plain ascii\n");
    }
}
