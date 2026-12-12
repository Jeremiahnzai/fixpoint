//! INF parsing for the trust gate (M7): the driver's version and date, its catalog file,
//! and which hardware IDs it supports on which processor architecture and Windows build.
//! The text comes from a downloaded package, so it's untrusted: nothing here executes or
//! follows anything, it only reads.

use std::collections::HashMap;

use crate::version::iso_from_inf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X86,
    Amd64,
    Arm,
    Arm64,
    Ia64,
}

impl Arch {
    pub fn parse(s: &str) -> Option<Arch> {
        match s.to_ascii_lowercase().as_str() {
            "x86" => Some(Self::X86),
            "amd64" => Some(Self::Amd64),
            "arm" => Some(Self::Arm),
            "arm64" => Some(Self::Arm64),
            "ia64" => Some(Self::Ia64),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::X86 => "x86 (32-bit)",
            Self::Amd64 => "x64",
            Self::Arm => "ARM (32-bit)",
            Self::Arm64 => "ARM64",
            Self::Ia64 => "Itanium",
        }
    }
}

/// The PC a package is checked against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Host {
    pub arch: Arch,
    pub major: u32,
    pub minor: u32,
    pub build: u32,
    /// 1 workstation, 2 domain controller, 3 server.
    pub product_type: u32,
}

/// A `[Manufacturer]` target decoration such as `NTamd64.10.0...19041`: architecture,
/// minimum OS version, product type and minimum build.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Decoration {
    pub arch: Option<Arch>,
    pub major: Option<u32>,
    pub minor: Option<u32>,
    pub product_type: Option<u32>,
    pub build: Option<u32>,
}

fn number(s: &str) -> Option<Option<u32>> {
    let s = s.trim();
    if s.is_empty() {
        return Some(None);
    }
    let v = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
        None => s.parse().ok()?,
    };
    Some(Some(v))
}

impl Decoration {
    pub fn parse(s: &str) -> Option<Decoration> {
        let mut parts = s.trim().split('.');
        let head = parts.next()?.to_ascii_lowercase();
        let rest = head.strip_prefix("nt")?;
        let arch = if rest.is_empty() { None } else { Some(Arch::parse(rest)?) };
        // major . minor . product type . suite mask . build
        let f: Vec<&str> = parts.collect();
        let field = |i: usize| f.get(i).map_or(Some(None), |s| number(s));
        Some(Decoration { arch, major: field(0)?, minor: field(1)?, product_type: field(2)?, build: field(4)? })
    }

    /// 64-bit and ARM Windows only use sections decorated with their own architecture.
    pub fn fits_arch(&self, arch: Arch) -> bool {
        match self.arch {
            Some(a) => a == arch,
            None => arch == Arch::X86,
        }
    }

    pub fn fits_os(&self, h: &Host) -> bool {
        let version_ok = self.major.is_none_or(|ma| (ma, self.minor.unwrap_or(0)) <= (h.major, h.minor));
        version_ok && self.build.is_none_or(|b| b <= h.build) && self.product_type.is_none_or(|p| p == h.product_type)
    }

    /// "Windows 10.0 build 22000 or later", for a rejection reason.
    pub fn requirement(&self) -> String {
        let mut s = String::from("Windows");
        if let Some(ma) = self.major {
            s.push_str(&format!(" {ma}.{}", self.minor.unwrap_or(0)));
        }
        if let Some(b) = self.build {
            s.push_str(&format!(" build {b}"));
        }
        s.push_str(" or later");
        if let Some(p) = self.product_type {
            s.push_str(if p == 1 { " (desktop editions)" } else { " (server editions)" });
        }
        s
    }
}

/// One models section: the IDs it lists for one decoration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Models {
    pub decoration: Decoration,
    /// Hardware and compatible IDs, lowercase.
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Inf {
    pub version: Option<String>,
    /// `YYYY-MM-DD`.
    pub date: Option<String>,
    pub class: Option<String>,
    pub provider: Option<String>,
    /// `CatalogFile` entries: (architecture decoration, file name).
    pub catalogs: Vec<(Option<Arch>, String)>,
    pub models: Vec<Models>,
}

impl Inf {
    /// The catalog Windows would use on `arch`: the decorated entry, else the plain one.
    pub fn catalog_for(&self, arch: Arch) -> Option<&str> {
        let pick = |want: Option<Arch>| self.catalogs.iter().find(|(a, _)| *a == want).map(|(_, f)| f.as_str());
        pick(Some(arch)).or_else(|| pick(None))
    }

    /// IDs from the sections that apply to `arch`, lowercase.
    pub fn ids_for(&self, arch: Arch) -> impl Iterator<Item = &str> {
        self.models.iter().filter(move |m| m.decoration.fits_arch(arch)).flat_map(|m| m.ids.iter().map(String::as_str))
    }
}

/// INF files are UTF-16 (with or without a byte-order mark), UTF-8 or an ANSI code page.
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |b: &[u8]| {
        let u: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        String::from_utf16_lossy(&u)
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        utf16(rest)
    } else if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(rest).into_owned()
    } else if bytes.len() >= 2 && bytes[0] != 0 && bytes[1] == 0 {
        utf16(bytes)
    } else {
        match std::str::from_utf8(bytes) {
            Ok(s) => s.to_owned(),
            Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
        }
    }
}

fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

/// Lines with comments removed and `\` continuations joined.
fn logical_lines(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for raw in text.lines() {
        let line = strip_comment(raw).trim_end();
        if let Some(body) = line.strip_suffix('\\') {
            cur.push_str(body);
            cur.push(' ');
            continue;
        }
        cur.push_str(line);
        let t = cur.trim();
        if !t.is_empty() {
            out.push(t.to_owned());
        }
        cur.clear();
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_owned());
    }
    out
}

fn sections(lines: &[String]) -> HashMap<String, Vec<String>> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    let mut current: Option<String> = None;
    for l in lines {
        if let Some(name) = l.strip_prefix('[').and_then(|r| r.split_once(']')).map(|(n, _)| n.trim().to_ascii_lowercase()) {
            map.entry(name.clone()).or_default();
            current = Some(name);
        } else if let Some(c) = &current {
            map.entry(c.clone()).or_default().push(l.clone());
        }
    }
    map
}

/// Splits on `sep` outside quotes.
fn split_unquoted(s: &str, sep: char, limit: usize) -> Vec<&str> {
    let mut out = Vec::new();
    let mut quoted = false;
    let mut start = 0;
    for (i, c) in s.char_indices() {
        if c == '"' {
            quoted = !quoted;
        } else if c == sep && !quoted && out.len() + 1 < limit {
            out.push(&s[start..i]);
            start = i + c.len_utf8();
        }
    }
    out.push(&s[start..]);
    out
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    let inner = t.strip_prefix('"').and_then(|r| r.strip_suffix('"')).unwrap_or(t);
    inner.replace("\"\"", "\"")
}

fn key_value(line: &str) -> Option<(String, &str)> {
    let parts = split_unquoted(line, '=', 2);
    match parts.as_slice() {
        [k, v] => Some((k.trim().to_ascii_lowercase(), *v)),
        _ => None,
    }
}

/// Replaces `%key%` tokens from `[Strings]`; `%%` is a literal percent sign.
fn expand(s: &str, strings: &HashMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(0) => {
                out.push('%');
                rest = &after[1..];
            }
            Some(end) => {
                let key = &after[..end];
                match strings.get(&key.to_ascii_lowercase()) {
                    Some(v) => out.push_str(v),
                    None => out.push_str(&rest[start..start + end + 2]),
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn fields(value: &str, strings: &HashMap<String, String>) -> Vec<String> {
    split_unquoted(value, ',', usize::MAX).into_iter().map(|f| unquote(&expand(f, strings))).collect()
}

pub fn parse(text: &str) -> Inf {
    let secs = sections(&logical_lines(text));
    let mut strings = HashMap::new();
    let mut string_sections: Vec<&String> = secs.keys().filter(|k| k.starts_with("strings")).collect();
    // Localised `[Strings.xxxx]` first, so the plain `[Strings]` wins where both define a key.
    string_sections.sort_by_key(|k| *k == "strings");
    for name in string_sections {
        for line in &secs[name] {
            if let Some((k, v)) = key_value(line) {
                strings.insert(k, unquote(v));
            }
        }
    }
    let mut inf = Inf::default();
    for line in secs.get("version").map(Vec::as_slice).unwrap_or_default() {
        let Some((key, value)) = key_value(line) else { continue };
        let f = fields(value, &strings);
        let first = f.first().cloned().filter(|s| !s.is_empty());
        match key.as_str() {
            "driverver" => {
                inf.date = f.first().and_then(|d| iso_from_inf(d));
                inf.version = f.get(1).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
            }
            "class" => inf.class = first,
            "provider" => inf.provider = first,
            k if k == "catalogfile" || k.starts_with("catalogfile.") => {
                let arch = k.strip_prefix("catalogfile.").and_then(Decoration::parse).and_then(|d| d.arch);
                if let Some(file) = first {
                    inf.catalogs.push((arch, file));
                }
            }
            _ => {}
        }
    }
    for line in secs.get("manufacturer").map(Vec::as_slice).unwrap_or_default() {
        let (section, decorations) = match key_value(line) {
            Some((_, value)) => {
                let f = fields(value, &strings);
                let Some((first, rest)) = f.split_first() else { continue };
                (first.trim().to_ascii_lowercase(), rest.to_vec())
            }
            None => (unquote(&expand(line, &strings)).to_ascii_lowercase(), Vec::new()),
        };
        let mut push = |decoration: Decoration, name: &str| {
            let ids = secs
                .get(name)
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .filter_map(|l| key_value(l))
                .flat_map(|(_, v)| fields(v, &strings).into_iter().skip(1))
                .map(|id| id.trim().to_ascii_lowercase())
                .filter(|id| !id.is_empty())
                .collect();
            inf.models.push(Models { decoration, ids });
        };
        if decorations.is_empty() {
            push(Decoration::default(), &section);
        }
        for d in decorations.iter().map(|d| d.trim()).filter(|d| !d.is_empty()) {
            if let Some(dec) = Decoration::parse(d) {
                push(dec, &format!("{section}.{}", d.to_ascii_lowercase()));
            }
        }
    }
    inf
}
