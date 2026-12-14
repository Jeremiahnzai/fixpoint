//! Known folders, asked from Windows (`SHGetKnownFolderPath`), never from environment
//! variables, and the folders the helper will start an uninstaller from or recycle in.

use std::ffi::c_void;
use std::os::windows::ffi::OsStringExt;

use fp_model::uninstall::{install_location_usable, UninstallerRoots};

#[allow(dead_code)] // filled in for Windows, not read back here
#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[link(name = "shell32")]
extern "system" {
    fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: isize, path: *mut *mut u16) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(p: *mut c_void);
}

const fn guid(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Guid {
    Guid { data1, data2, data3, data4 }
}

const PROGRAM_FILES: Guid = guid(0x905E_63B6, 0xC1BF, 0x494E, [0xB2, 0x9C, 0x65, 0xB7, 0x32, 0xD3, 0xD2, 0x1A]);
const PROGRAM_FILES_X86: Guid = guid(0x7C5A_40EF, 0xA0FB, 0x4BFC, [0x87, 0x4A, 0xC0, 0xF2, 0xE0, 0xB9, 0xFA, 0x8E]);
const PROGRAM_DATA: Guid = guid(0x62AB_5D82, 0xFDC1, 0x4DC3, [0xA9, 0xDD, 0x07, 0x0D, 0x1D, 0x49, 0x5D, 0x97]);
const LOCAL_APP_DATA: Guid = guid(0xF1B3_2785, 0x6FBA, 0x4FCF, [0x9D, 0x55, 0x7B, 0x8E, 0x7F, 0x15, 0x70, 0x91]);
const ROAMING_APP_DATA: Guid = guid(0x3EB6_85DB, 0x65F9, 0x4CF6, [0xA0, 0x3A, 0xE3, 0xEF, 0x65, 0x72, 0x9F, 0x3D]);
const WINDOWS: Guid = guid(0xF38B_F404, 0x1D43, 0x42F2, [0x93, 0x05, 0x67, 0xDE, 0x0B, 0x28, 0xFC, 0x23]);
const PROFILE: Guid = guid(0x5E6C_858F, 0x0E22, 0x4760, [0x9A, 0xFE, 0xEA, 0x33, 0x17, 0xB6, 0x71, 0x73]);
const USERS: Guid = guid(0x0762_D272, 0xC50A, 0x4BB0, [0xA3, 0x82, 0x69, 0x7D, 0xCD, 0x72, 0x9B, 0x80]);

fn folder(id: &Guid) -> Option<String> {
    let mut p: *mut u16 = std::ptr::null_mut();
    // SAFETY: a valid GUID and out-pointer; the returned buffer is freed below either way.
    let hr = unsafe { SHGetKnownFolderPath(id, 0, 0, &mut p) };
    let out = (hr >= 0 && !p.is_null()).then(|| {
        // SAFETY: Windows returned a NUL-terminated string at `p`.
        let len = (0..).take_while(|&i| unsafe { *p.add(i) } != 0).count();
        // SAFETY: `len` characters were just counted at `p`.
        let s = std::ffi::OsString::from_wide(unsafe { std::slice::from_raw_parts(p, len) });
        s.to_string_lossy().trim_end_matches('\\').to_owned()
    });
    // SAFETY: freeing the buffer SHGetKnownFolderPath allocated (null is allowed).
    unsafe { CoTaskMemFree(p.cast()) };
    out.filter(|s| s.len() > 3)
}

/// The folders that matter to Cleanup, as this process sees them.
pub struct Places {
    pub program_files: Vec<String>,
    pub program_data: Option<String>,
    pub package_cache: Option<String>,
    pub app_data: Vec<String>,
    pub windows: String,
    system_roots: Vec<String>,
}

impl Places {
    pub fn read() -> Self {
        let program_files: Vec<String> = [&PROGRAM_FILES, &PROGRAM_FILES_X86].into_iter().filter_map(folder).collect();
        let program_data = folder(&PROGRAM_DATA);
        let app_data: Vec<String> = [&LOCAL_APP_DATA, &ROAMING_APP_DATA].into_iter().filter_map(folder).collect();
        let mut system_roots = program_files.clone();
        system_roots.extend(app_data.iter().cloned());
        system_roots.extend([program_data.clone(), folder(&PROFILE), folder(&USERS)].into_iter().flatten());
        system_roots.extend(app_data.iter().map(|a| format!(r"{a}\Programs")));
        Self {
            package_cache: program_data.as_ref().map(|d| format!(r"{d}\Package Cache")),
            windows: folder(&WINDOWS).unwrap_or_else(|| r"C:\Windows".into()),
            program_files,
            program_data,
            app_data,
            system_roots,
        }
    }

    /// An app's registered install folder, when it's specific enough to vouch for a program.
    pub fn usable_location(&self, loc: &str) -> Option<String> {
        let loc = loc.trim().trim_matches('"').trim_end_matches('\\');
        let roots: Vec<&str> = self.system_roots.iter().map(String::as_str).collect();
        install_location_usable(loc, &roots, &self.windows).then(|| loc.to_owned())
    }

    /// Whether an uninstaller may be started from `real` (canonical): the shared rule in
    /// `fp_model::uninstall::uninstaller_allowed` (machine-wide apps only from Program Files
    /// or the package cache; never under Windows).
    pub fn uninstaller_allowed(&self, real: &str, machine: bool, location: Option<&str>) -> bool {
        let roots = UninstallerRoots {
            program_files: &self.program_files,
            package_cache: self.package_cache.as_deref(),
            app_data: &self.app_data,
            windows: &self.windows,
        };
        fp_model::uninstall::uninstaller_allowed(real, machine, location, &roots)
    }
}
