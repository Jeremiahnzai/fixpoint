//! Default gateway and one ICMP echo request through the IP Helper API (iphlpapi), the same
//! calls `route print` and `ping.exe` make. No raw sockets and no administrator rights.

use std::ffi::c_void;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

use crate::ping::{Echo, EchoError};

/// `MIB_IPFORWARDROW` (ipmib.h): fourteen DWORDs. Addresses are in network byte order.
#[repr(C)]
#[derive(Default)]
#[allow(dead_code)]
struct ForwardRow {
    dest: u32,
    mask: u32,
    policy: u32,
    next_hop: u32,
    if_index: u32,
    kind: u32,
    proto: u32,
    age: u32,
    next_hop_as: u32,
    metrics: [u32; 5],
}

const NO_ERROR: u32 = 0;
const ERROR_NOT_FOUND: u32 = 1168;
const ERROR_NETWORK_UNREACHABLE: u32 = 1231;
const INVALID_HANDLE: isize = -1;
/// `IP_STATUS` values (ipexport.h): success, then errors from `IP_STATUS_BASE` (11000).
const IP_SUCCESS: u32 = 0;
const IP_BUF_TOO_SMALL: u32 = 11001;
const IP_STATUS_BASE: u32 = 11000;
const IP_STATUS_LAST: u32 = 11050;

#[link(name = "iphlpapi")]
extern "system" {
    fn GetBestRoute(dest: u32, source: u32, row: *mut ForwardRow) -> u32;
    fn IcmpCreateFile() -> isize;
    fn IcmpCloseHandle(handle: isize) -> i32;
    fn IcmpSendEcho(
        handle: isize,
        dest: u32,
        data: *const c_void,
        size: u16,
        options: *const c_void,
        reply: *mut c_void,
        reply_size: u32,
        timeout_ms: u32,
    ) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
}

/// The next hop of the best route to 0.0.0.0, i.e. the default route. `None` when there is no
/// default route or it goes nowhere (an on-link route has no gateway).
pub(crate) fn default_gateway() -> Result<Option<Ipv4Addr>, String> {
    let mut row = ForwardRow::default();
    // SAFETY: `row` is a correctly sized MIB_IPFORWARDROW that we own; GetBestRoute fills it
    // and keeps no pointer to it.
    let status = unsafe { GetBestRoute(0, 0, &mut row) };
    match status {
        NO_ERROR => {
            let ip = Ipv4Addr::from(row.next_hop.to_ne_bytes());
            Ok((!ip.is_unspecified()).then_some(ip))
        }
        // No route at all: not connected.
        ERROR_NOT_FOUND | ERROR_NETWORK_UNREACHABLE => Ok(None),
        code => Err(format!("The routing table couldn't be read (error {code})")),
    }
}

/// Closes the ICMP handle however `echo` returns.
struct Handle(isize);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a handle IcmpCreateFile returned, closed once.
        unsafe { IcmpCloseHandle(self.0) };
    }
}

/// One echo request of 32 bytes, as `ping.exe` sends by default.
pub(crate) fn echo(address: Ipv4Addr, timeout: Duration) -> Result<Echo, EchoError> {
    // SAFETY: no arguments; the handle is closed by `Handle`.
    let raw = unsafe { IcmpCreateFile() };
    if raw == INVALID_HANDLE || raw == 0 {
        // SAFETY: reads this thread's last error.
        let code = unsafe { GetLastError() };
        return Err(EchoError(format!("Ping couldn't start (error {code})")));
    }
    let handle = Handle(raw);
    let data = [0x61u8; 32];
    // ICMP_ECHO_REPLY (40 bytes on 64-bit) + the echoed data + room for an ICMP error, as the
    // documentation asks. u64 keeps the buffer 8-byte aligned for the reply's pointers.
    let mut reply = [0u64; 32];
    let size = u32::try_from(std::mem::size_of_val(&reply)).unwrap_or(256);
    let ms = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX);
    let started = Instant::now();
    // SAFETY: the data and reply buffers are ours, sized as passed, and outlive the call;
    // IcmpSendEcho is synchronous and keeps no pointer to them afterwards.
    let replies = unsafe {
        IcmpSendEcho(
            handle.0,
            u32::from_ne_bytes(address.octets()),
            data.as_ptr().cast(),
            data.len() as u16,
            std::ptr::null(),
            reply.as_mut_ptr().cast(),
            size,
            ms,
        )
    };
    let elapsed = started.elapsed();
    if replies == 0 {
        // SAFETY: reads this thread's last error, set by IcmpSendEcho.
        let code = unsafe { GetLastError() };
        return match code {
            // Timed out, unreachable, TTL expired, ...: the request got no answer.
            IP_BUF_TOO_SMALL => Err(EchoError(format!("Ping failed (error {code})"))),
            IP_STATUS_BASE..=IP_STATUS_LAST => Ok(Echo::Lost),
            _ => Err(EchoError(format!("Ping failed (error {code})"))),
        };
    }
    // ICMP_ECHO_REPLY starts with Address, Status, RoundTripTime (three u32s).
    let words: [u32; 3] = [reply[0] as u32, (reply[0] >> 32) as u32, reply[1] as u32];
    let (status, rtt_ms) = (words[1], words[2]);
    if status != IP_SUCCESS {
        return Ok(Echo::Lost);
    }
    // RoundTripTime has whole milliseconds only; the measured time is finer and never less.
    Ok(Echo::Reply(elapsed.max(Duration::from_millis(u64::from(rtt_ms)))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_row_is_fourteen_dwords() {
        assert_eq!(std::mem::size_of::<ForwardRow>(), 56);
    }

    #[test]
    fn loopback_answers() {
        // Loopback never leaves the PC; this checks the FFI shapes against the real API.
        match echo(Ipv4Addr::LOCALHOST, Duration::from_secs(1)) {
            Ok(Echo::Reply(rtt)) => assert!(rtt < Duration::from_secs(1)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn gateway_lookup_answers() {
        // CI runners have a default route; a PC without one returns Ok(None).
        assert!(default_gateway().is_ok());
    }
}
