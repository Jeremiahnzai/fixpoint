//! Turning an app's registered `UninstallString` into something FixPoint may start (H3).
//!
//! Nothing here runs anything. [`parse`] splits the vendor's command line into a program and
//! an argument array, or recognises Windows Installer and keeps only the product code. The
//! caller then checks the program against the allowed folders with [`path_within`] and that
//! it exists, and starts it with an argument array: never through a shell.

/// What an Uninstall entry's command becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UninstallCommand {
    /// Windows Installer: FixPoint runs `msiexec.exe /x {product}` from System32 itself; the
    /// rest of the registered string is ignored.
    Msi { product: String },
    /// The vendor's own uninstaller: an absolute `.exe` path and its arguments.
    Exe { path: String, args: Vec<String> },
}

/// Characters that mean something to a shell. A registered command containing one is
/// refused outright, even though FixPoint never uses a shell, because no honest uninstaller
/// needs them and they are how command injection is attempted.
const SHELL_CHARS: [char; 8] = ['&', '|', '<', '>', '^', '`', '\n', '\r'];

/// A Windows Installer product code: `{8-4-4-4-12}` hex digits, braces included.
pub fn is_msi_guid(s: &str) -> bool {
    let Some(inner) = s.strip_prefix('{').and_then(|r| r.strip_suffix('}')) else { return false };
    let parts: Vec<&str> = inner.split('-').collect();
    parts.len() == 5
        && parts.iter().zip([8, 4, 4, 4, 12]).all(|(p, n)| p.len() == n && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Splits a command line the way Windows programs read theirs (`CommandLineToArgvW` rules
/// for arguments: quotes group, `\"` is a literal quote). The program itself may be quoted
/// or, as many installers register it, unquoted with spaces in the path: then it ends at the
/// first `.exe` followed by a space or the end.
pub fn split_command_line(line: &str) -> Result<(String, Vec<String>), String> {
    let line = line.trim();
    if line.is_empty() {
        return Err("The uninstall command is empty".into());
    }
    let (program, rest) = if let Some(after) = line.strip_prefix('"') {
        let end = after.find('"').ok_or("The uninstall command has an unclosed quote")?;
        (after[..end].to_owned(), &after[end + 1..])
    } else {
        let lower = line.to_ascii_lowercase();
        let end = lower
            .match_indices(".exe")
            .map(|(i, _)| i + 4)
            .find(|&e| e == line.len() || line[e..].starts_with(char::is_whitespace))
            .or_else(|| line.find(char::is_whitespace))
            .unwrap_or(line.len());
        (line[..end].to_owned(), &line[end..])
    };
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return Err("The program name runs into its arguments".into());
    }
    Ok((program, split_args(rest)?))
}

fn split_args(s: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let (mut in_quotes, mut started) = (false, false);
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let mut n = 1;
                while chars.peek() == Some(&'\\') {
                    chars.next();
                    n += 1;
                }
                if chars.peek() == Some(&'"') {
                    cur.extend(std::iter::repeat_n('\\', n / 2));
                    if n % 2 == 1 {
                        chars.next();
                        cur.push('"');
                    }
                } else {
                    cur.extend(std::iter::repeat_n('\\', n));
                }
                started = true;
            }
            '"' => {
                in_quotes = !in_quotes;
                started = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if started {
                    args.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            c => {
                cur.push(c);
                started = true;
            }
        }
    }
    if in_quotes {
        return Err("The uninstall command has an unclosed quote".into());
    }
    if started {
        args.push(cur);
    }
    Ok(args)
}

/// `C:\…` with a drive letter: never relative, never a network share.
fn is_local_absolute(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

fn file_name(p: &str) -> &str {
    p.rsplit(['\\', '/']).next().unwrap_or(p)
}

/// The product code in msiexec arguments such as `/I{…}`, `/X {…}` or `/uninstall {…}`.
fn msi_product(args: &[String]) -> Option<String> {
    args.iter()
        .map(|a| a.trim_start_matches(['/', '-']))
        .map(|a| a.trim_start_matches(|c: char| c.is_ascii_alphabetic()))
        .find(|a| is_msi_guid(a))
        .map(str::to_owned)
}

/// Turns an Uninstall entry into a command FixPoint may start, or says why not.
/// `windows_installer` is the entry's `WindowsInstaller` value; `key` is its registry key
/// name, which for Windows Installer products is the product code.
pub fn parse(uninstall: &str, windows_installer: bool, key: &str) -> Result<UninstallCommand, String> {
    if let Some(c) = uninstall.chars().find(|c| SHELL_CHARS.contains(c)) {
        return Err(format!("The uninstall command contains '{}', which FixPoint never passes on", c.escape_default()));
    }
    if uninstall.contains('%') {
        return Err("The uninstall command has an unexpanded variable".into());
    }
    if windows_installer && is_msi_guid(key) {
        return Ok(UninstallCommand::Msi { product: key.to_owned() });
    }
    let (program, args) = split_command_line(uninstall)?;
    let name = file_name(&program).to_ascii_lowercase();
    if name == "msiexec" || name == "msiexec.exe" {
        return msi_product(&args)
            .map(|product| UninstallCommand::Msi { product })
            .ok_or_else(|| "The Windows Installer command has no valid product code".into());
    }
    if !is_local_absolute(&program) {
        return Err("The uninstaller isn't given as a full path on this PC".into());
    }
    if !name.ends_with(".exe") {
        return Err("The uninstaller isn't a program (.exe) FixPoint can start directly".into());
    }
    if program.split(['\\', '/']).any(|part| part == "..") {
        return Err("The uninstaller's path climbs out of its folder".into());
    }
    if args.iter().any(|a| a.contains('"')) {
        return Err("The uninstall command's quoting can't be read safely".into());
    }
    Ok(UninstallCommand::Exe { path: program, args })
}

fn normalize(p: &str) -> String {
    let mut s = p.replace('/', "\\").to_lowercase();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        s = rest.to_owned();
    }
    while s.ends_with('\\') {
        s.pop();
    }
    s
}

/// Whether `path` is `root` itself or inside it, compared case-insensitively on whole path
/// components (`C:\Program Files Evil` is not inside `C:\Program Files`). Both should already
/// be canonical (no `..`, long names); `\\?\` prefixes are ignored.
pub fn path_within(path: &str, root: &str) -> bool {
    let (p, r) = (normalize(path), normalize(root));
    if r.len() < 3 {
        return false;
    }
    p == r || p.strip_prefix(&r).is_some_and(|rest| rest.starts_with('\\'))
}

/// Whether an app's registered `InstallLocation` is specific enough to vouch for a program
/// inside it: an absolute local folder that isn't a drive root and isn't one of the broad
/// `system_roots` (Program Files, ProgramData, Users, AppData…) itself, and isn't inside
/// `windows_dir`.
pub fn install_location_usable(location: &str, system_roots: &[&str], windows_dir: &str) -> bool {
    let n = normalize(location);
    if !is_local_absolute(&format!("{n}\\")) || n.len() <= 3 || n.split('\\').any(|c| c == "..") {
        return false;
    }
    if path_within(&n, windows_dir) {
        return false;
    }
    !system_roots.iter().any(|r| normalize(r) == n)
}

/// The folders an uninstaller may be started from (H3), as this PC names them.
pub struct UninstallerRoots<'a> {
    pub program_files: &'a [String],
    /// Windows Installer's package cache (`ProgramData\Package Cache`).
    pub package_cache: Option<&'a str>,
    pub app_data: &'a [String],
    pub windows: &'a str,
}

/// Whether an uninstaller at `real` (canonical) may be started: from Program Files or the
/// package cache; for a per-user app (run without administrator rights) also from its own
/// install folder and AppData. An app installed for all users runs elevated, so it never
/// starts from a folder a standard user could change. Nothing under Windows, ever.
pub fn uninstaller_allowed(real: &str, machine: bool, location: Option<&str>, roots: &UninstallerRoots<'_>) -> bool {
    if path_within(real, roots.windows) {
        return false;
    }
    let mut shared = roots.program_files.iter().map(String::as_str).chain(roots.package_cache);
    if shared.any(|r| path_within(real, r)) {
        return true;
    }
    let mut personal = location.into_iter().chain(roots.app_data.iter().map(String::as_str));
    !machine && personal.any(|r| path_within(real, r))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUID: &str = "{23170F69-40C1-2702-2409-000001000000}";

    fn exe(path: &str, args: &[&str]) -> UninstallCommand {
        UninstallCommand::Exe { path: path.into(), args: args.iter().map(|a| (*a).to_owned()).collect() }
    }

    #[test]
    fn msi_product_codes_are_validated_strictly() {
        assert!(is_msi_guid(GUID));
        assert!(is_msi_guid("{abcdef01-2345-6789-abcd-ef0123456789}"));
        for bad in [
            "23170F69-40C1-2702-2409-000001000000",
            "{23170F69-40C1-2702-2409-00000100000}",
            "{23170F69-40C1-2702-2409-0000010000000}",
            "{23170F69-40C1-2702-2409-00000100000G}",
            "{23170F69-40C1-2702-2409000001000000}",
            "{23170F69-40C1-2702-2409-000001000000} & del",
            "{}",
            "",
        ] {
            assert!(!is_msi_guid(bad), "{bad}");
        }
    }

    #[test]
    fn windows_installer_entries_keep_only_the_product_code() {
        assert_eq!(parse("MsiExec.exe /I{23170F69-40C1-2702-2409-000001000000}", true, GUID), Ok(UninstallCommand::Msi { product: GUID.into() }));
        // Without the WindowsInstaller flag, msiexec is still recognised and /I becomes /x.
        assert_eq!(parse("MsiExec.exe /I{23170F69-40C1-2702-2409-000001000000}", false, "7-Zip"), Ok(UninstallCommand::Msi { product: GUID.into() }));
        assert_eq!(parse(r"C:\Windows\System32\msiexec.exe /x {23170F69-40C1-2702-2409-000001000000} /qn", false, "x"), Ok(UninstallCommand::Msi { product: GUID.into() }));
        assert!(parse("MsiExec.exe /I{not-a-guid}", false, "x").is_err());
        assert!(parse("msiexec /i evil.msi", false, "x").is_err());
    }

    #[test]
    fn quoted_and_unquoted_paths_with_arguments() {
        assert_eq!(
            parse(r#""C:\Program Files\Contoso App\uninst.exe" /S --mode "quiet please""#, false, "Contoso"),
            Ok(exe(r"C:\Program Files\Contoso App\uninst.exe", &["/S", "--mode", "quiet please"]))
        );
        assert_eq!(
            parse(r"C:\Program Files (x86)\Contoso\Uninstall Contoso.exe /allusers", false, "Contoso"),
            Ok(exe(r"C:\Program Files (x86)\Contoso\Uninstall Contoso.exe", &["/allusers"]))
        );
        assert_eq!(parse(r"C:\Apps\Tool\unins000.exe", false, "Tool"), Ok(exe(r"C:\Apps\Tool\unins000.exe", &[])));
        assert_eq!(
            parse(r#""C:\Users\Ann\AppData\Local\Programs\Editor\Uninstall Editor.exe" /currentuser"#, false, "Editor"),
            Ok(exe(r"C:\Users\Ann\AppData\Local\Programs\Editor\Uninstall Editor.exe", &["/currentuser"]))
        );
    }

    #[test]
    fn malicious_or_unsafe_strings_are_rejected() {
        for bad in [
            "a.exe & del",
            r#""C:\Program Files\App\u.exe" & del /s /q C:\"#,
            r"C:\Program Files\App\u.exe | calc",
            r"C:\Program Files\App\u.exe > C:\Windows\x",
            r#""C:\Program Files\App\u.exe" ^& calc"#,
            "C:\\Program Files\\App\\u.exe\r\ncalc",
            r"%ProgramFiles%\App\u.exe",
            r"cmd.exe /c del C:\x",
            r"powershell -enc AAAA",
            r"u.exe /S",
            r"\\server\share\u.exe",
            r#""C:\Program Files\App\setup.bat" /uninstall"#,
            r#""C:\Program Files\App\..\..\Windows\System32\cmd.exe""#,
            r#""C:\Program Files\App\u.exe"x"#,
            r#""C:\Program Files\App\u.exe /S"#,
            r#""C:\Program Files\App\u.exe" "a\"b""#,
            "RunDll32 C:\\PROGRA~1\\App\\x.dll,Uninstall",
            "",
        ] {
            assert!(parse(bad, false, "App").is_err(), "{bad}");
        }
    }

    #[test]
    fn arguments_follow_windows_quoting() {
        let (p, a) = split_command_line(r#""C:\A B\u.exe" "x y" z\"q a\\\"b "c\\""#).unwrap();
        assert_eq!(p, r"C:\A B\u.exe");
        assert_eq!(a, ["x y", "z\"q", "a\\\"b", "c\\"]);
    }

    #[test]
    fn folders_are_compared_on_whole_components() {
        assert!(path_within(r"C:\Program Files\App\u.exe", r"C:\Program Files"));
        assert!(path_within(r"\\?\C:\PROGRAM FILES\App\u.exe", r"c:\program files\"));
        assert!(!path_within(r"C:\Program Files Evil\u.exe", r"C:\Program Files"));
        assert!(!path_within(r"D:\Program Files\App\u.exe", r"C:\Program Files"));
        assert!(!path_within(r"C:\x.exe", "C:"), "a bare drive is never a root");
    }

    #[test]
    fn broad_install_locations_vouch_for_nothing() {
        let roots = [r"C:\Program Files", r"C:\ProgramData", r"C:\Users", r"C:\Users\Ann\AppData\Local"];
        let win = r"C:\Windows";
        assert!(install_location_usable(r"C:\Program Files\Contoso", &roots, win));
        assert!(install_location_usable(r"D:\Games\Contoso\", &roots, win));
        for bad in [r"C:\", "C:", r"C:\Program Files\", r"c:\programdata", r"C:\Windows\System32", r"relative\x", r"\\srv\share\app", r"C:\Apps\..\Windows"] {
            assert!(!install_location_usable(bad, &roots, win), "{bad}");
        }
    }

    #[test]
    fn uninstallers_outside_the_allowed_folders_are_rejected() {
        let pf = [r"C:\Program Files".to_owned(), r"C:\Program Files (x86)".to_owned()];
        let app_data = [r"C:\Users\Ann\AppData\Local".to_owned()];
        let roots = UninstallerRoots {
            program_files: &pf,
            package_cache: Some(r"C:\ProgramData\Package Cache"),
            app_data: &app_data,
            windows: r"C:\Windows",
        };
        let ok = |real: &str, machine: bool, loc: Option<&str>| uninstaller_allowed(real, machine, loc, &roots);
        assert!(ok(r"C:\Program Files\Contoso\uninst.exe", true, None));
        assert!(ok(r"C:\Program Files (x86)\Contoso\uninst.exe", true, None));
        assert!(ok(r"C:\ProgramData\Package Cache\{abc}\setup.exe", true, None));
        // Per-user apps may use their own folder and AppData…
        assert!(ok(r"D:\Games\Racer\unins000.exe", false, Some(r"D:\Games\Racer")));
        assert!(ok(r"C:\Users\Ann\AppData\Local\Racer\Update.exe", false, None));
        // …but an elevated (machine-wide) uninstall never runs from a folder a user could change.
        assert!(!ok(r"D:\Games\Racer\unins000.exe", true, Some(r"D:\Games\Racer")));
        assert!(!ok(r"C:\Users\Ann\AppData\Local\Racer\Update.exe", true, None));
        for bad in [
            r"C:\Users\Ann\Downloads\uninstall.exe",
            r"C:\Temp\a.exe",
            r"C:\Program Files Evil\u.exe",
            r"D:\Program Files\Contoso\u.exe",
            r"C:\Windows\System32\notepad.exe",
            r"\\server\share\u.exe",
        ] {
            assert!(!ok(bad, false, None), "{bad}");
        }
        assert!(!ok(r"C:\Windows\Temp\u.exe", false, Some(r"C:\Windows")), "never under Windows, whatever the entry says");
    }
}
