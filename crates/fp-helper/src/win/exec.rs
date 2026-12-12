//! Runs a fixed System32 tool with an argument array (H3): no shell, no command string,
//! no window. The tool's path comes from Windows, never from `PATH`.

use std::io::Read;
use std::process::{Command, Stdio};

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
