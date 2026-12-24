//! Redaction applied to every string that goes into a report. Names are replaced where they
//! appear as whole words; paths and network addresses are found by shape.

use fp_model::Redaction;

/// Values only the running app knows (the report itself doesn't carry them).
#[derive(Debug, Clone, Default)]
pub struct Secrets {
    pub host_name: Option<String>,
    pub user_name: Option<String>,
}

pub struct Redactor {
    names: Vec<(String, &'static str)>,
    serials: bool,
    paths: bool,
    network: bool,
}

impl Redactor {
    pub fn new(redaction: Redaction, secrets: &Secrets) -> Self {
        let mut names = Vec::new();
        if redaction.names {
            // Names shorter than 3 characters would hide ordinary words.
            let mut push = |v: &Option<String>, label: &'static str| {
                if let Some(v) = v.as_deref().map(str::trim).filter(|v| v.chars().count() >= 3) {
                    names.push((v.to_owned(), label));
                }
            };
            push(&secrets.host_name, "[computer name]");
            push(&secrets.user_name, "[user name]");
        }
        Self { names, serials: redaction.serials, paths: redaction.paths, network: redaction.network }
    }

    pub fn apply(&self, s: &str) -> String {
        let mut out = s.to_owned();
        for (needle, label) in &self.names {
            out = replace_word(&out, needle, label);
        }
        if self.serials {
            out = redact_hardware_ids(&out);
        }
        if self.paths {
            out = redact_paths(&out);
        }
        if self.network {
            out = redact_addresses(&out);
        }
        out
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Case-insensitive, whole-word replacement.
pub(crate) fn replace_word(text: &str, needle: &str, label: &str) -> String {
    if needle.is_empty() {
        return text.to_owned();
    }
    let lower_text = text.to_lowercase();
    let lower_needle = needle.to_lowercase();
    // Lower-casing can change byte lengths for some scripts; fall back to exact matching then.
    let (hay, pat) = if lower_text.len() == text.len() && lower_needle.len() == needle.len() {
        (lower_text.as_str(), lower_needle.as_str())
    } else {
        (text, needle)
    };
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(pos) = hay[i..].find(pat) {
        let (start, end) = (i + pos, i + pos + pat.len());
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        out.push_str(&text[i..start]);
        if before.is_some_and(is_word) || after.is_some_and(is_word) {
            out.push_str(&text[start..end]);
        } else {
            out.push_str(label);
        }
        i = end;
    }
    out.push_str(&text[i..]);
    out
}

const STOP: [char; 10] = ['"', '\'', ',', ';', '(', ')', '<', '>', '|', '`'];
const UNIX_PREFIXES: [&str; 6] = ["/home/", "/Users/", "/root/", "/media/", "/mnt/", "/run/media/"];

fn path_start(s: &str, i: usize) -> bool {
    let rest = &s[i..];
    let b = rest.as_bytes();
    let boundary = s[..i].chars().next_back().is_none_or(|c| c.is_whitespace() || STOP.contains(&c) || c == '=');
    if !boundary {
        return false;
    }
    let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/');
    drive || rest.starts_with("\\\\") || UNIX_PREFIXES.iter().any(|p| rest.starts_with(p))
}

/// Where a path that starts at `i` ends. Crosses a space only when the next word continues
/// the path (`C:\Program Files\App`).
fn path_end(s: &str, i: usize) -> usize {
    let mut end = i;
    for (off, c) in s[i..].char_indices() {
        if STOP.contains(&c) {
            break;
        }
        if c.is_whitespace() {
            let next_word = s[i + off + c.len_utf8()..].split(char::is_whitespace).next().unwrap_or("");
            let continues = next_word.contains(['\\', '/']) && !next_word.starts_with(['\\', '/']);
            if c != ' ' || !continues {
                break;
            }
        }
        end = i + off + c.len_utf8();
    }
    end
}

/// Replace file paths with `[path]`. A bare drive root (`C:\`) isn't private and is kept.
pub(crate) fn redact_paths(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if path_start(s, i) {
            let end = path_end(s, i);
            let token = &s[i..end];
            let trimmed = token.trim_end_matches(['.', ':']);
            if trimmed.len() <= 3 {
                out.push_str(token);
            } else {
                out.push_str("[path]");
                out.push_str(&token[trimmed.len()..]);
            }
            i = end.max(i + 1);
            continue;
        }
        let c = s[i..].chars().next().unwrap_or(' ');
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// Device buses that start a Windows hardware or instance ID (`PCI\VEN_8086&DEV_9DF0`).
const BUSES: [&str; 20] = [
    "PCI", "USB", "USBSTOR", "ACPI", "HDAUDIO", "INTELAUDIO", "SWD", "ROOT", "HID", "BTH", "BTHENUM", "BTHLE",
    "BTHLEDEVICE", "SCSI", "STORAGE", "DISPLAY", "MONITOR", "UMB", "SD", "SWC",
];

fn is_hardware_id(token: &str) -> bool {
    let Some((bus, rest)) = token.split_once('\\') else { return false };
    !rest.is_empty() && BUSES.iter().any(|b| b.eq_ignore_ascii_case(bus))
}

/// Replace hardware and instance IDs with `[hardware ID]`. Registry keys (`HKLM\...`) and
/// paths don't start with a bus name, so they're left to the other passes.
pub(crate) fn redact_hardware_ids(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut String| {
        let core = token.trim_end_matches(['.', ':']);
        if is_hardware_id(core) {
            out.push_str("[hardware ID]");
            out.push_str(&token[core.len()..]);
        } else {
            out.push_str(token);
        }
        token.clear();
    };
    for c in s.chars() {
        if c.is_whitespace() || STOP.contains(&c) {
            flush(&mut token, &mut out);
            out.push(c);
        } else {
            token.push(c);
        }
    }
    flush(&mut token, &mut out);
    out
}

fn is_ipv4(t: &str) -> bool {
    let parts: Vec<&str> = t.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|p| !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u16>().is_ok_and(|n| n <= 255))
}

fn is_mac(t: &str) -> bool {
    let parts: Vec<&str> = t.split([':', '-']).collect();
    parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn is_ipv6(t: &str) -> bool {
    let colons = t.matches(':').count();
    (colons >= 4 || (t.contains("::") && colons >= 2))
        && t.chars().all(|c| c.is_ascii_hexdigit() || c == ':' || c == '%' || c == '.')
        && t.chars().any(|c| c.is_ascii_hexdigit())
}

/// Replace IPv4, IPv6 and MAC addresses.
pub(crate) fn redact_addresses(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut String| {
        let core = token.trim_end_matches(['.', ':']);
        let tail = &token[core.len()..];
        if is_mac(core) {
            out.push_str("[MAC address]");
            out.push_str(tail);
        } else if is_ipv4(core) || is_ipv6(core) {
            out.push_str("[IP address]");
            out.push_str(tail);
        } else {
            out.push_str(token);
        }
        token.clear();
    };
    for c in s.chars() {
        if c.is_ascii_hexdigit() || matches!(c, '.' | ':' | '-' | '%') {
            token.push(c);
        } else {
            flush(&mut token, &mut out);
            out.push(c);
        }
    }
    flush(&mut token, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_replaced_as_whole_words_only() {
        assert_eq!(replace_word("Host DESKTOP-ABC1 is up", "desktop-abc1", "[pc]"), "Host [pc] is up");
        assert_eq!(replace_word("C:\\Users\\jeremiah\\x", "Jeremiah", "[u]"), "C:\\Users\\[u]\\x");
        assert_eq!(replace_word("jeremiahs", "jeremiah", "[u]"), "jeremiahs");
        let r = Redactor::new(Redaction::default(), &Secrets { host_name: Some("PC".into()), user_name: None });
        assert_eq!(r.apply("PC"), "PC", "too short to redact safely");
    }

    #[test]
    fn paths_table() {
        let cases = [
            (r"Couldn't read C:\Users\sam\AppData\x.lnk", "Couldn't read [path]"),
            (r#"Run "C:\Program Files\App\app.exe" now"#, r#"Run "[path]" now"#),
            (r"C:\Program Files\App\app.exe --flag", "[path] --flag"),
            (r"Drive C:\ has 7 GB", r"Drive C:\ has 7 GB"),
            (r"C:\: 7 of 9 bytes", r"C:\: 7 of 9 bytes"),
            ("Folder /home/sam/.config/autostart.", "Folder [path]."),
            ("Reads /proc/diskstats and HKLM\\Software\\Run", "Reads /proc/diskstats and HKLM\\Software\\Run"),
            (r"\\server\share\file.txt", "[path]"),
            ("no paths here", "no paths here"),
        ];
        for (input, want) in cases {
            assert_eq!(redact_paths(input), want, "{input}");
        }
    }

    #[test]
    fn addresses_table() {
        let cases = [
            ("IP 192.168.1.20.", "IP [IP address]."),
            ("MAC 3C-A9-F4-12-34-56 and 3c:a9:f4:12:34:56", "MAC [MAC address] and [MAC address]"),
            ("fe80::1c2b:3a4d:5e6f:7a8b%12", "[IP address]"),
            ("Windows 10.0.26300 build", "Windows 10.0.26300 build"),
            ("took 12:34 min", "took 12:34 min"),
            ("300.1.1.1", "300.1.1.1"),
        ];
        for (input, want) in cases {
            assert_eq!(redact_addresses(input), want, "{input}");
        }
    }

    #[test]
    fn hardware_ids_table() {
        let cases = [
            (r"Class Net, hardware ID PCI\VEN_8086&DEV_9DF0&…, state Disabled.", "Class Net, hardware ID [hardware ID], state Disabled."),
            (r"USB\VID_046D&PID_C52B\5&2A1B3C4D&0&7", "[hardware ID]"),
            (r"(ACPI\PNP0303)", "([hardware ID])"),
            (r"HKLM\Software\Run and C:\Windows", r"HKLM\Software\Run and C:\Windows"),
            ("no IDs here", "no IDs here"),
        ];
        for (input, want) in cases {
            assert_eq!(redact_hardware_ids(input), want, "{input}");
        }
    }

    #[test]
    fn switching_redaction_off_keeps_values() {
        let secrets = Secrets { host_name: Some("DESKTOP-ABC1".into()), user_name: Some("sam".into()) };
        let off = Redaction { names: false, serials: false, paths: false, network: false, nearby_wifi: false };
        let text = r"DESKTOP-ABC1 C:\Users\sam\x 10.0.0.1 PCI\VEN_8086&DEV_9DF0";
        assert_eq!(Redactor::new(off, &secrets).apply(text), text);
        assert_eq!(
            Redactor::new(Redaction::default(), &secrets).apply(text),
            "[computer name] [path] [IP address] [hardware ID]"
        );
    }
}
