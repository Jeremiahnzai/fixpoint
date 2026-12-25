//! Wi-Fi on Windows through the Native Wifi API (`wlanapi.dll`), declared by hand like
//! `ffi.rs`: a handful of stable C signatures and structs.
//!
//! Read-only. It asks the adapter to scan (`WlanScan`), waits for Windows to say the scan is
//! done, then reads the access points it heard with their information elements. It never
//! connects, disconnects, reads profiles or keys, or captures traffic. Since Windows 11 24H2
//! the list needs Location access; without it Windows answers "access denied", and FixPoint
//! says so instead of asking for administrator rights to get around it.

use std::collections::HashMap;
use std::ffi::{c_void, CStr};
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::{Condvar, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use fp_model::wifi::{band_channel, display_ssid, format_bssid, parse_ies};
use fp_model::{AccessPoint, WifiBand, WifiLink, WifiProblem, WifiScan, WifiSecurity, WifiSignal, WifiStandard};

use super::ffi::wide;
use crate::wifi::WifiProbe;

type Handle = isize;

#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

/// `DOT11_SSID`.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
#[derive(Clone, Copy)]
struct Ssid {
    len: u32,
    bytes: [u8; 32],
}

impl Ssid {
    fn raw(&self) -> &[u8] {
        &self.bytes[..(self.len as usize).min(32)]
    }
}

/// `WLAN_INTERFACE_INFO`.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
#[derive(Clone, Copy)]
struct InterfaceInfo {
    guid: Guid,
    description: [u16; 256],
    state: i32,
}

/// `WLAN_INTERFACE_INFO_LIST`.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
struct InterfaceList {
    count: u32,
    index: u32,
    items: [InterfaceInfo; 1],
}

/// `WLAN_RATE_SET`.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
#[derive(Clone, Copy)]
struct RateSet {
    len: u32,
    rates: [u16; 126],
}

/// `WLAN_BSS_ENTRY`. The information elements sit `ie_offset` bytes after the entry.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
#[derive(Clone, Copy)]
struct BssEntry {
    ssid: Ssid,
    phy_id: u32,
    bssid: [u8; 6],
    bss_type: i32,
    phy_type: i32,
    rssi: i32,
    link_quality: u32,
    in_reg_domain: u8,
    beacon_period: u16,
    timestamp: u64,
    host_timestamp: u64,
    capability: u16,
    center_khz: u32,
    rates: RateSet,
    ie_offset: u32,
    ie_size: u32,
}

/// `WLAN_BSS_LIST`.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
struct BssList {
    total_size: u32,
    count: u32,
    entries: [BssEntry; 1],
}

/// `WLAN_AVAILABLE_NETWORK`. `profile` is the saved profile's *name* only; it's never read.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
#[derive(Clone, Copy)]
struct AvailableNetwork {
    profile: [u16; 256],
    ssid: Ssid,
    bss_type: i32,
    bssids: u32,
    connectable: i32,
    not_connectable_reason: u32,
    phy_count: u32,
    phys: [i32; 8],
    more_phys: i32,
    quality: u32,
    security_enabled: i32,
    auth: i32,
    cipher: i32,
    flags: u32,
    reserved: u32,
}

/// `WLAN_AVAILABLE_NETWORK_LIST`.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
struct AvailableList {
    count: u32,
    index: u32,
    items: [AvailableNetwork; 1],
}

/// `WLAN_ASSOCIATION_ATTRIBUTES`. Rates are in kbit/s.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
#[derive(Clone, Copy)]
struct Association {
    ssid: Ssid,
    bss_type: i32,
    bssid: [u8; 6],
    phy_type: i32,
    phy_index: u32,
    quality: u32,
    rx_kbps: u32,
    tx_kbps: u32,
}

/// `WLAN_SECURITY_ATTRIBUTES`.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
#[derive(Clone, Copy)]
struct SecurityAttrs {
    enabled: i32,
    one_x: i32,
    auth: i32,
    cipher: i32,
}

/// `WLAN_CONNECTION_ATTRIBUTES`. `profile` is the profile's name only; it's never read.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
#[derive(Clone, Copy)]
struct Connection {
    state: i32,
    mode: i32,
    profile: [u16; 256],
    assoc: Association,
    security: SecurityAttrs,
}

/// `WLAN_PHY_RADIO_STATE`.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
#[derive(Clone, Copy)]
struct PhyRadio {
    index: u32,
    software: i32,
    hardware: i32,
}

/// `WLAN_RADIO_STATE`.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
#[derive(Clone, Copy)]
struct RadioState {
    count: u32,
    phys: [PhyRadio; 64],
}

/// `WLAN_NOTIFICATION_DATA`.
#[repr(C)]
#[allow(dead_code)] // the full C layout; not every field is read
struct Notification {
    source: u32,
    code: u32,
    guid: Guid,
    size: u32,
    data: *mut c_void,
}

type NotifyFn = unsafe extern "system" fn(*const Notification, *mut c_void);

/// The WLAN API, loaded from System32 on first use so FixPoint still starts on Windows
/// editions without it (Windows Server without the Wireless LAN feature).
struct Api {
    open: unsafe extern "system" fn(u32, *const c_void, *mut u32, *mut Handle) -> u32,
    close: unsafe extern "system" fn(Handle, *const c_void) -> u32,
    enum_interfaces: unsafe extern "system" fn(Handle, *const c_void, *mut *mut InterfaceList) -> u32,
    scan: unsafe extern "system" fn(Handle, *const Guid, *const Ssid, *const c_void, *const c_void) -> u32,
    bss_list: unsafe extern "system" fn(Handle, *const Guid, *const Ssid, i32, i32, *const c_void, *mut *mut BssList) -> u32,
    available: unsafe extern "system" fn(Handle, *const Guid, u32, *const c_void, *mut *mut AvailableList) -> u32,
    query: unsafe extern "system" fn(Handle, *const Guid, u32, *const c_void, *mut u32, *mut *mut c_void, *mut i32) -> u32,
    register: unsafe extern "system" fn(Handle, u32, i32, Option<NotifyFn>, *mut c_void, *const c_void, *mut u32) -> u32,
    free: unsafe extern "system" fn(*mut c_void),
}

// Same declarations as `connectivity.rs` (Rust warns when two disagree).
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: isize, flags: u32) -> isize;
    fn GetProcAddress(module: isize, name: *const u8) -> *mut c_void;
}

const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x800;

/// # Safety
/// `T` must be the function pointer type of the export named `name`.
unsafe fn export<T: Copy>(lib: Handle, name: &CStr) -> Option<T> {
    // SAFETY: the caller names the export's true signature; a fn pointer is pointer-sized.
    unsafe {
        let f = GetProcAddress(lib, name.as_ptr().cast());
        (!f.is_null()).then(|| std::mem::transmute_copy::<*mut c_void, T>(&f))
    }
}

fn load() -> Option<Api> {
    let name = wide("wlanapi.dll");
    // SAFETY: a NUL-terminated name, loaded only from System32. Kept loaded for the process.
    let lib = unsafe { LoadLibraryExW(name.as_ptr(), 0, LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if lib == 0 {
        return None;
    }
    // SAFETY: each type below is the documented signature of that wlanapi export.
    unsafe {
        Some(Api {
            open: export(lib, c"WlanOpenHandle")?,
            close: export(lib, c"WlanCloseHandle")?,
            enum_interfaces: export(lib, c"WlanEnumInterfaces")?,
            scan: export(lib, c"WlanScan")?,
            bss_list: export(lib, c"WlanGetNetworkBssList")?,
            available: export(lib, c"WlanGetAvailableNetworkList")?,
            query: export(lib, c"WlanQueryInterface")?,
            register: export(lib, c"WlanRegisterNotification")?,
            free: export(lib, c"WlanFreeMemory")?,
        })
    }
}

fn api() -> Result<&'static Api, WifiProblem> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(load).as_ref().ok_or(WifiProblem::NoAdapter)
}

const CLIENT_VERSION: u32 = 2;
const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_SERVICE_DOES_NOT_EXIST: u32 = 1060;
const ERROR_SERVICE_NOT_ACTIVE: u32 = 1062;
const ERROR_NDIS_DOT11_POWER_STATE_INVALID: u32 = 0x8034_2002;
/// `ERROR_INVALID_STATE`: asked for the connection while not connected.
const ERROR_INVALID_STATE: u32 = 5023;

const OP_RADIO_STATE: u32 = 4;
const OP_CURRENT_CONNECTION: u32 = 7;
const OP_CHANNEL_NUMBER: u32 = 8;
const OP_RSSI: u32 = 0x1000_0102;

const SOURCE_NONE: u32 = 0;
const SOURCE_ACM: u32 = 0x8;
const ACM_SCAN_COMPLETE: u32 = 7;
const ACM_SCAN_FAIL: u32 = 8;

const BSS_INFRASTRUCTURE: i32 = 1;
const BSS_ANY: i32 = 3;
const STATE_CONNECTED: i32 = 1;
const RADIO_OFF: i32 = 2;
/// `usCapabilityInformation`: the network needs a key (WEP or better).
const CAP_PRIVACY: u16 = 0x0010;

/// Windows usually finishes a scan in about 4 s.
const SCAN_WAIT: Duration = Duration::from_secs(6);

/// The interface a scan is waiting on, and how its scan ended. The callback runs on a
/// Windows thread pool thread; it only touches these.
struct Waiter {
    guid: Option<Guid>,
    done: Option<bool>,
}

static WAIT: Mutex<Waiter> = Mutex::new(Waiter { guid: None, done: None });
static WAKE: Condvar = Condvar::new();
/// One scan at a time.
static SCANNING: Mutex<()> = Mutex::new(());

unsafe extern "system" fn on_notify(data: *const Notification, _context: *mut c_void) {
    if data.is_null() {
        return;
    }
    // SAFETY: Windows passes a valid notification for the duration of the call.
    let n = unsafe { &*data };
    if n.source != SOURCE_ACM || !matches!(n.code, ACM_SCAN_COMPLETE | ACM_SCAN_FAIL) {
        return;
    }
    let mut w = WAIT.lock().unwrap_or_else(PoisonError::into_inner);
    if w.guid == Some(n.guid) {
        w.done = Some(n.code == ACM_SCAN_COMPLETE);
        WAKE.notify_all();
    }
}

/// Memory the WLAN API allocated, freed on drop.
struct WlanMem<T>(&'static Api, *mut T);

impl<T> Drop for WlanMem<T> {
    fn drop(&mut self) {
        if !self.1.is_null() {
            // SAFETY: the pointer came from a WLAN API call and is freed exactly once.
            unsafe { (self.0.free)(self.1.cast()) };
        }
    }
}

fn problem(code: u32, what: &str) -> WifiProblem {
    match code {
        ERROR_ACCESS_DENIED => WifiProblem::LocationRequired { settings: true },
        // The WLAN AutoConfig service isn't running: usually there's no Wi-Fi hardware.
        ERROR_SERVICE_NOT_ACTIVE | ERROR_SERVICE_DOES_NOT_EXIST => WifiProblem::NoAdapter,
        ERROR_NDIS_DOT11_POWER_STATE_INVALID => WifiProblem::RadioOff,
        _ => WifiProblem::Failed { reason: format!("Windows couldn't {what} (error {code})") },
    }
}

struct Adapter {
    guid: Guid,
    name: String,
    connected: bool,
}

/// A WLAN client handle, closed on drop.
struct Session {
    api: &'static Api,
    handle: Handle,
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: the handle came from WlanOpenHandle and is closed exactly once.
        unsafe { (self.api.close)(self.handle, null()) };
    }
}

impl Session {
    fn open() -> Result<Self, WifiProblem> {
        let api = api()?;
        let (mut negotiated, mut handle): (u32, Handle) = (0, 0);
        // SAFETY: out pointers are valid locals.
        let r = unsafe { (api.open)(CLIENT_VERSION, null(), &mut negotiated, &mut handle) };
        if r == 0 {
            Ok(Self { api, handle })
        } else {
            Err(problem(r, "reach the Wi-Fi service"))
        }
    }

    /// The connected Wi-Fi adapter, else the first.
    fn adapter(&self) -> Result<Adapter, WifiProblem> {
        let mut list: *mut InterfaceList = null_mut();
        // SAFETY: `list` receives WLAN-allocated memory, freed by `WlanMem`.
        let r = unsafe { (self.api.enum_interfaces)(self.handle, null(), &mut list) };
        let list = WlanMem(self.api, list);
        if r != 0 || list.1.is_null() {
            return Err(problem(r, "list the Wi-Fi adapters"));
        }
        // SAFETY: on success the list holds `count` items.
        let items = unsafe { std::slice::from_raw_parts((*list.1).items.as_ptr(), (*list.1).count as usize) };
        let pick = items.iter().find(|i| i.state == STATE_CONNECTED).or_else(|| items.first());
        let i = pick.ok_or(WifiProblem::NoAdapter)?;
        let len = i.description.iter().position(|c| *c == 0).unwrap_or(i.description.len());
        Ok(Adapter { guid: i.guid, name: String::from_utf16_lossy(&i.description[..len]), connected: i.state == STATE_CONNECTED })
    }

    /// One `WlanQueryInterface` value.
    fn query<T: Copy>(&self, guid: &Guid, opcode: u32) -> Result<T, u32> {
        let (mut size, mut data, mut kind) = (0u32, null_mut::<c_void>(), 0i32);
        // SAFETY: out pointers are valid locals; `data` is WLAN-allocated, freed by `WlanMem`.
        let r = unsafe { (self.api.query)(self.handle, guid, opcode, null(), &mut size, &mut data, &mut kind) };
        let data = WlanMem(self.api, data);
        if r != 0 {
            return Err(r);
        }
        if data.1.is_null() || (size as usize) < size_of::<T>() {
            return Err(u32::MAX);
        }
        // SAFETY: Windows returned at least size_of::<T>() bytes of this opcode's type.
        Ok(unsafe { data.1.cast::<T>().read_unaligned() })
    }

    fn radio_off(&self, guid: &Guid) -> bool {
        self.query::<RadioState>(guid, OP_RADIO_STATE).is_ok_and(|s| {
            let phys = &s.phys[..(s.count as usize).min(64)];
            !phys.is_empty() && phys.iter().all(|p| p.software == RADIO_OFF || p.hardware == RADIO_OFF)
        })
    }

    /// `Ok(None)`: not connected.
    fn connection(&self, guid: &Guid) -> Result<Option<Connection>, WifiProblem> {
        match self.query::<Connection>(guid, OP_CURRENT_CONNECTION) {
            Ok(c) => Ok(Some(c)),
            Err(ERROR_INVALID_STATE) => Ok(None),
            Err(ERROR_ACCESS_DENIED) => Err(WifiProblem::LocationRequired { settings: true }),
            Err(u32::MAX) => Ok(None),
            Err(r) => Err(problem(r, "read the current connection")),
        }
    }

    /// Asks for a scan and waits for it. `Some(note)` when the results are older than now.
    fn scan(&self, guid: &Guid) -> Result<Option<&'static str>, WifiProblem> {
        {
            let mut w = WAIT.lock().unwrap_or_else(PoisonError::into_inner);
            w.guid = Some(*guid);
            w.done = None;
        }
        // SAFETY: `on_notify` is a plain function that only touches statics.
        let registered =
            unsafe { (self.api.register)(self.handle, SOURCE_ACM, 1, Some(on_notify as NotifyFn), null_mut(), null(), null_mut()) } == 0;
        // SAFETY: no SSID or extra elements: a broadcast scan.
        let r = unsafe { (self.api.scan)(self.handle, guid, null(), null(), null()) };
        let outcome = if r == ERROR_ACCESS_DENIED {
            Err(WifiProblem::LocationRequired { settings: true })
        } else if r != 0 {
            Ok(Some("Windows didn't start a new scan, so this is its most recent one"))
        } else if registered {
            let deadline = Instant::now() + SCAN_WAIT;
            let mut w = WAIT.lock().unwrap_or_else(PoisonError::into_inner);
            while w.done.is_none() {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                w = WAKE.wait_timeout(w, left).unwrap_or_else(PoisonError::into_inner).0;
            }
            match w.done {
                Some(true) => Ok(None),
                Some(false) => Ok(Some("Windows couldn't finish a new scan, so this is its most recent one")),
                None => Ok(Some("Windows took longer than usual to scan; these are the networks it had heard so far")),
            }
        } else {
            std::thread::sleep(Duration::from_secs(4));
            Ok(None)
        };
        if registered {
            // SAFETY: unregisters this handle's notifications.
            unsafe { (self.api.register)(self.handle, SOURCE_NONE, 0, None, null_mut(), null(), null_mut()) };
        }
        WAIT.lock().unwrap_or_else(PoisonError::into_inner).guid = None;
        outcome
    }

    /// Every access point Windows has heard recently, with its information elements.
    /// `ssid`: only that network (the connection's details).
    fn bss(&self, guid: &Guid, ssid: Option<&Ssid>) -> Result<Vec<(BssEntry, Vec<u8>)>, WifiProblem> {
        let mut list: *mut BssList = null_mut();
        let (filter, kind, secure) = match ssid {
            Some(s) => (s as *const Ssid, BSS_INFRASTRUCTURE, 1),
            None => (null(), BSS_ANY, 0),
        };
        // SAFETY: `list` receives WLAN-allocated memory, freed by `WlanMem`.
        let r = unsafe { (self.api.bss_list)(self.handle, guid, filter, kind, secure, null(), &mut list) };
        let list = WlanMem(self.api, list);
        if r != 0 || list.1.is_null() {
            return Err(problem(r, "read the nearby networks"));
        }
        // SAFETY: on success the list holds `count` entries within `total_size` bytes; each
        // entry's elements are bounds-checked against that size before they're read.
        unsafe {
            let base = list.1.cast::<u8>();
            let total = (*list.1).total_size as usize;
            let entries = std::slice::from_raw_parts((*list.1).entries.as_ptr(), (*list.1).count as usize);
            Ok(entries
                .iter()
                .map(|e| {
                    let at = (e as *const BssEntry).cast::<u8>();
                    let start = at.offset_from(base) as usize + e.ie_offset as usize;
                    let ies = if e.ie_size > 0 && start + e.ie_size as usize <= total {
                        std::slice::from_raw_parts(base.add(start), e.ie_size as usize).to_vec()
                    } else {
                        Vec::new()
                    };
                    (*e, ies)
                })
                .collect())
        }
    }

    /// The security Windows assigns each network name, for access points that sent no
    /// information elements. Keyed by raw SSID.
    fn auth_by_name(&self, guid: &Guid) -> HashMap<Vec<u8>, (i32, i32)> {
        let mut list: *mut AvailableList = null_mut();
        // SAFETY: `list` receives WLAN-allocated memory, freed by `WlanMem`.
        let r = unsafe { (self.api.available)(self.handle, guid, 0, null(), &mut list) };
        let list = WlanMem(self.api, list);
        if r != 0 || list.1.is_null() {
            return HashMap::new();
        }
        // SAFETY: on success the list holds `count` items.
        let items = unsafe { std::slice::from_raw_parts((*list.1).items.as_ptr(), (*list.1).count as usize) };
        items.iter().map(|n| (n.ssid.raw().to_vec(), (n.auth, n.cipher))).collect()
    }
}

/// `DOT11_AUTH_ALGORITHM` (+ cipher, for WEP) as FixPoint names it.
fn security_from_auth(auth: i32, cipher: i32) -> WifiSecurity {
    match auth {
        1 if matches!(cipher, 1 | 5 | 0x101) => WifiSecurity::Wep,
        1 => WifiSecurity::Open,
        2 => WifiSecurity::Wep,
        4 => WifiSecurity::WpaPersonal,
        7 => WifiSecurity::Wpa2Personal,
        9 => WifiSecurity::Wpa3Personal,
        10 => WifiSecurity::Owe,
        3 | 6 | 8 | 11 => WifiSecurity::Enterprise,
        _ => WifiSecurity::Unknown,
    }
}

fn cipher_name(cipher: i32) -> Option<&'static str> {
    Some(match cipher {
        1 | 5 | 0x101 => "WEP",
        2 => "TKIP",
        4 => "CCMP (AES)",
        8 => "GCMP",
        9 => "GCMP-256",
        0xa => "CCMP-256",
        _ => return None,
    })
}

/// `DOT11_PHY_TYPE`, when the information elements didn't say.
fn standard_from_phy(phy: i32, band: Option<WifiBand>) -> Option<WifiStandard> {
    match phy {
        11 => Some(WifiStandard::Wifi7),
        10 if band == Some(WifiBand::Ghz6) => Some(WifiStandard::Wifi6e),
        10 => Some(WifiStandard::Wifi6),
        8 => Some(WifiStandard::Wifi5),
        7 => Some(WifiStandard::Wifi4),
        4..=6 => Some(WifiStandard::Legacy),
        _ => None,
    }
}

fn access_point(e: &BssEntry, ies: &[u8], connected: Option<[u8; 6]>, auth: &HashMap<Vec<u8>, (i32, i32)>) -> AccessPoint {
    let (ssid, hidden) = display_ssid(e.ssid.raw());
    let mhz = e.center_khz / 1000;
    let bc = band_channel(mhz);
    let band = bc.map(|(b, _)| b);
    let facts = parse_ies(ies, band);
    let security = facts.security.unwrap_or_else(|| {
        if e.capability & CAP_PRIVACY == 0 {
            WifiSecurity::Open
        } else if ies.is_empty() {
            auth.get(e.ssid.raw()).map_or(WifiSecurity::Unknown, |(a, c)| security_from_auth(*a, *c))
        } else {
            WifiSecurity::Wep
        }
    });
    AccessPoint {
        bssid: Some(format_bssid(&e.bssid)),
        ssid,
        hidden,
        signal: WifiSignal::reported(Some(f64::from(e.rssi)), f64::from(e.link_quality)),
        frequency_mhz: (mhz > 0).then_some(mhz),
        band,
        channel: bc.map(|(_, c)| c),
        width_mhz: facts.width_mhz,
        security,
        standard: facts.standard.filter(|s| *s != WifiStandard::Legacy).or_else(|| standard_from_phy(e.phy_type, band)).or(facts.standard),
        connected: connected == Some(e.bssid),
    }
}

pub(crate) struct WinWifi;

impl WifiProbe for WinWifi {
    fn scan(&mut self) -> Result<WifiScan, WifiProblem> {
        let _one = SCANNING.lock().unwrap_or_else(PoisonError::into_inner);
        let s = Session::open()?;
        let a = s.adapter()?;
        if s.radio_off(&a.guid) {
            return Err(WifiProblem::RadioOff);
        }
        let note = s.scan(&a.guid)?;
        let list = s.bss(&a.guid, None)?;
        let connected = if a.connected { s.connection(&a.guid)?.map(|c| c.assoc.bssid) } else { None };
        let auth = s.auth_by_name(&a.guid);
        let access_points = list
            .iter()
            .filter(|(e, _)| e.bss_type == BSS_INFRASTRUCTURE)
            .map(|(e, ies)| access_point(e, ies, connected, &auth))
            .collect();
        Ok(WifiScan { adapter: a.name, access_points, names_hidden: false, note: note.map(str::to_owned) })
    }

    fn link(&mut self) -> Result<Option<WifiLink>, WifiProblem> {
        let s = Session::open()?;
        let a = s.adapter()?;
        if !a.connected {
            return if s.radio_off(&a.guid) { Err(WifiProblem::RadioOff) } else { Ok(None) };
        }
        let Some(c) = s.connection(&a.guid)? else { return Ok(None) };
        let assoc = c.assoc;
        let (ssid, hidden) = display_ssid(assoc.ssid.raw());
        // Frequency, width and standard come from the access point's own entry.
        let entry = s.bss(&a.guid, Some(&assoc.ssid)).ok().and_then(|l| l.into_iter().find(|(e, _)| e.bssid == assoc.bssid));
        let ap = entry.map(|(e, ies)| access_point(&e, &ies, Some(assoc.bssid), &HashMap::new()));
        let rssi = s.query::<i32>(&a.guid, OP_RSSI).ok().filter(|r| (-127..0).contains(r)).map(f64::from);
        let channel = ap.as_ref().and_then(|p| p.channel).or_else(|| s.query::<u32>(&a.guid, OP_CHANNEL_NUMBER).ok().filter(|c| *c > 0));
        let band = ap.as_ref().and_then(|p| p.band).or_else(|| channel.filter(|c| *c <= 14).map(|_| WifiBand::Ghz24));
        let rate = |kbps: u32| (kbps > 0).then_some(f64::from(kbps) / 1000.0);
        Ok(Some(WifiLink {
            adapter: a.name,
            ssid,
            hidden,
            bssid: Some(format_bssid(&assoc.bssid)),
            signal: Some(WifiSignal::reported(rssi, f64::from(assoc.quality))),
            frequency_mhz: ap.as_ref().and_then(|p| p.frequency_mhz),
            band,
            channel,
            width_mhz: ap.as_ref().and_then(|p| p.width_mhz),
            // What this PC negotiated, which can differ from what the network offers.
            security: Some(if c.security.enabled == 0 {
                WifiSecurity::Open
            } else {
                security_from_auth(c.security.auth, c.security.cipher)
            }),
            cipher: cipher_name(c.security.cipher).map(str::to_owned),
            standard: standard_from_phy(assoc.phy_type, band).or_else(|| ap.as_ref().and_then(|p| p.standard)),
            rx_mbps: rate(assoc.rx_kbps),
            tx_mbps: rate(assoc.tx_kbps),
        }))
    }

    fn open_location_settings(&self) -> Result<(), String> {
        use windows::core::HSTRING;
        use windows::Foundation::Uri;
        use windows::System::Launcher;
        // A fixed settings page, opened by Windows itself: no process is started here.
        let uri = Uri::CreateUri(&HSTRING::from("ms-settings:privacy-location"))
            .map_err(|e| format!("The Location settings couldn't be opened: {}", e.message()))?;
        let opened = Launcher::LaunchUriAsync(&uri)
            .and_then(|op| op.join())
            .map_err(|e| format!("The Location settings couldn't be opened: {}", e.message()))?;
        if opened {
            Ok(())
        } else {
            Err("Windows didn't open the Location settings. Open Settings > Privacy & security > Location".to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_layouts_match_wlanapi_h() {
        assert_eq!(size_of::<Guid>(), 16);
        assert_eq!(size_of::<Ssid>(), 36);
        assert_eq!(size_of::<InterfaceInfo>(), 532);
        assert_eq!(size_of::<BssEntry>(), 360);
        assert_eq!(std::mem::offset_of!(BssEntry, timestamp), 72);
        assert_eq!(std::mem::offset_of!(BssEntry, center_khz), 92);
        assert_eq!(std::mem::offset_of!(BssEntry, ie_offset), 352);
        assert_eq!(std::mem::offset_of!(BssList, entries), 8);
        assert_eq!(size_of::<AvailableNetwork>(), 628);
        assert_eq!(size_of::<Association>(), 68);
        assert_eq!(size_of::<Connection>(), 604);
        assert_eq!(std::mem::offset_of!(Connection, assoc), 520);
        assert_eq!(size_of::<RadioState>(), 4 + 64 * 12);
    }

    #[test]
    fn auth_and_cipher_names() {
        assert_eq!(security_from_auth(1, 0), WifiSecurity::Open);
        assert_eq!(security_from_auth(1, 5), WifiSecurity::Wep);
        assert_eq!(security_from_auth(7, 4), WifiSecurity::Wpa2Personal);
        assert_eq!(security_from_auth(9, 4), WifiSecurity::Wpa3Personal);
        assert_eq!(security_from_auth(10, 4), WifiSecurity::Owe);
        assert_eq!(security_from_auth(6, 4), WifiSecurity::Enterprise);
        assert_eq!(security_from_auth(99, 4), WifiSecurity::Unknown);
        assert_eq!(cipher_name(4), Some("CCMP (AES)"));
        assert_eq!(cipher_name(0), None);
        assert_eq!(standard_from_phy(10, Some(WifiBand::Ghz6)), Some(WifiStandard::Wifi6e));
        assert_eq!(standard_from_phy(8, None), Some(WifiStandard::Wifi5));
        assert_eq!(standard_from_phy(0, None), None);
    }

    #[test]
    fn errors_map_to_problems() {
        assert!(matches!(problem(5, "x"), WifiProblem::LocationRequired { settings: true }));
        assert!(matches!(problem(1062, "x"), WifiProblem::NoAdapter));
        assert!(matches!(problem(87, "x"), WifiProblem::Failed { .. }));
    }

    #[test]
    fn answers_or_says_why() {
        // CI runners have no Wi-Fi (the WLAN service is usually absent): a reason is fine.
        match WinWifi.scan() {
            Ok(scan) => assert!(!scan.adapter.is_empty()),
            Err(WifiProblem::Failed { reason } | WifiProblem::NotSupported { reason }) => assert!(!reason.is_empty()),
            Err(_) => {}
        }
        let _ = WinWifi.link();
    }
}
