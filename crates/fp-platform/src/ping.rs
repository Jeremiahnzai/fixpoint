//! Latency for the Wi-Fi Radar Traffic tab (spec §5): one ICMP echo request at a time to this
//! PC's default gateway, or to a host the user chose in Settings. Echo requests only: nothing
//! is captured, sniffed or inspected, and no administrator rights are needed.
//!
//! Windows asks the IP Helper API (`GetBestRoute`, `IcmpSendEcho`, what `ping.exe` uses).
//! Linux reads the gateway from `/proc/net/route`; macOS asks `route -n get default`. Both run
//! the system `ping` once per request, with a numeric address and an argument array (H3).

use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs};
use std::time::{Duration, Instant};

use fp_model::{PingResult, PingTarget};

/// How long one echo request waits for its reply.
pub const ECHO_TIMEOUT: Duration = Duration::from_secs(2);
/// The gateway is looked up again after this long, or at once after a lost reply.
const GATEWAY_FOR: Duration = Duration::from_secs(10);
/// A host name is resolved again after this long, so a ping every 2 s isn't a DNS query too.
const NAME_FOR: Duration = Duration::from_secs(300);

/// What one echo request returned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Echo {
    Reply(Duration),
    Lost,
}

/// Pings the gateway or a host, remembering the gateway and resolved names for a while.
#[derive(Default)]
pub struct Pinger {
    gateway: Option<(Ipv4Addr, Instant)>,
    name: Option<(String, Ipv4Addr, Instant)>,
}

impl Pinger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sends one echo request and waits for the reply, up to [`ECHO_TIMEOUT`]. Blocking.
    pub fn ping(&mut self, target: &PingTarget) -> PingResult {
        let address = match target {
            PingTarget::Gateway => match self.gateway() {
                Ok(Some(ip)) => ip,
                Ok(None) => return PingResult::NoGateway,
                Err(reason) => return PingResult::Failed { reason },
            },
            PingTarget::Host { host } => match self.resolve(host) {
                Ok(ip) => ip,
                Err(reason) => return PingResult::BadHost { reason },
            },
        };
        match echo(address, ECHO_TIMEOUT) {
            Ok(Echo::Reply(rtt)) => PingResult::Reply { address: address.to_string(), ms: rtt.as_secs_f64() * 1000.0 },
            Ok(Echo::Lost) => {
                // The network may have changed: look again next time.
                if matches!(target, PingTarget::Gateway) {
                    self.gateway = None;
                } else {
                    self.name = None;
                }
                PingResult::Lost { address: address.to_string() }
            }
            Err(EchoError(reason)) if reason.is_empty() => {
                PingResult::NotSupported { reason: "Ping isn't available on this system".to_owned() }
            }
            Err(EchoError(reason)) => PingResult::Failed { reason },
        }
    }

    fn gateway(&mut self) -> Result<Option<Ipv4Addr>, String> {
        if let Some((ip, at)) = self.gateway {
            if at.elapsed() < GATEWAY_FOR {
                return Ok(Some(ip));
            }
        }
        let found = default_gateway()?;
        self.gateway = found.map(|ip| (ip, Instant::now()));
        Ok(found)
    }

    fn resolve(&mut self, host: &str) -> Result<Ipv4Addr, String> {
        let host = check_host(host)?;
        if let Some((name, ip, at)) = &self.name {
            if name == host && at.elapsed() < NAME_FOR {
                return Ok(*ip);
            }
        }
        let ip = match host.parse::<IpAddr>() {
            Ok(IpAddr::V4(ip)) => ip,
            Ok(IpAddr::V6(_)) => return Err("Only IPv4 addresses can be pinged in this version".to_owned()),
            Err(_) => (host, 0)
                .to_socket_addrs()
                .map_err(|_| format!("{host} couldn't be found"))?
                .find_map(|a| match a.ip() {
                    IpAddr::V4(ip) => Some(ip),
                    IpAddr::V6(_) => None,
                })
                .ok_or_else(|| format!("{host} has no IPv4 address"))?,
        };
        if ip.is_unspecified() || ip.is_broadcast() || ip.is_multicast() {
            return Err(format!("{ip} can't be pinged"));
        }
        self.name = Some((host.to_owned(), ip, Instant::now()));
        Ok(ip)
    }
}

/// Why an echo couldn't be sent. Empty: this system has no way to ping.
#[derive(Debug)]
pub(crate) struct EchoError(pub String);

/// A host the user typed: an IPv4 or IPv6 literal, or a DNS name of letters, digits, hyphens
/// and dots. Anything else (spaces, options such as `-f`, URLs) is refused before it reaches
/// the resolver or a command line. Returns the trimmed host.
pub fn check_host(host: &str) -> Result<&str, String> {
    let host = host.trim();
    if host.is_empty() {
        return Err("Enter a host name or an IP address".to_owned());
    }
    if host.parse::<IpAddr>().is_ok() {
        return Ok(host);
    }
    let name = host.strip_suffix('.').unwrap_or(host);
    let label_ok = |l: &str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    if name.len() > 253 || !name.split('.').all(label_ok) || name.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return Err(format!("\u{201c}{host}\u{201d} isn't a host name or an IP address"));
    }
    Ok(host)
}

#[cfg(windows)]
use crate::windows::ping::{default_gateway, echo};

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn default_gateway() -> Result<Option<Ipv4Addr>, String> {
    Err("The default gateway isn't read on this system".to_owned())
}
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn echo(_: Ipv4Addr, _: Duration) -> Result<Echo, EchoError> {
    Err(EchoError(String::new()))
}

#[cfg(target_os = "linux")]
fn default_gateway() -> Result<Option<Ipv4Addr>, String> {
    let table = std::fs::read_to_string("/proc/net/route").map_err(|e| format!("The routing table couldn't be read: {e}"))?;
    Ok(gateway_from_proc_route(&table))
}

#[cfg(target_os = "macos")]
fn default_gateway() -> Result<Option<Ipv4Addr>, String> {
    use crate::exec::{run_full, Tool};
    let ran = run_full(Tool::Route, &["-n", "get", "default"], Duration::from_secs(3))?;
    // Exit 1 and "not in table" when there is no default route.
    Ok(gateway_from_route_get(&ran.stdout))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn echo(address: Ipv4Addr, timeout: Duration) -> Result<Echo, EchoError> {
    use crate::exec::{installed, run_full, Tool};
    if !installed(Tool::Ping) {
        return Err(EchoError(String::new()));
    }
    let ip = address.to_string();
    let secs = timeout.as_secs().max(1).to_string();
    // -n: numeric only; -c 1: one request. Linux -W and macOS -t: seconds to wait.
    let wait = if cfg!(target_os = "macos") { "-t" } else { "-W" };
    let ran = run_full(Tool::Ping, &["-n", "-c", "1", wait, &secs, &ip], timeout + Duration::from_secs(2))
        .map_err(EchoError)?;
    match parse_ping(&ran.stdout) {
        Some(echo) => Ok(echo),
        None => {
            let why = ran.stderr.lines().next().unwrap_or_default().trim();
            Err(EchoError(if why.is_empty() { "ping didn't answer as expected".to_owned() } else { why.to_owned() }))
        }
    }
}

/// The default route's gateway in `/proc/net/route`: destination and mask 0, the gateway
/// flag (0x2) set, the lowest metric winning. Addresses are hex in host (little-endian) order.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn gateway_from_proc_route(table: &str) -> Option<Ipv4Addr> {
    let mut best: Option<(u32, Ipv4Addr)> = None;
    for line in table.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 8 {
            continue;
        }
        let hex = |s: &str| u32::from_str_radix(s, 16).ok();
        let (Some(dest), Some(gw), Some(flags), Some(metric), Some(mask)) =
            (hex(f[1]), hex(f[2]), hex(f[3]), f[6].parse::<u32>().ok(), hex(f[7]))
        else {
            continue;
        };
        const UP: u32 = 0x1;
        const GATEWAY: u32 = 0x2;
        if dest != 0 || mask != 0 || flags & (UP | GATEWAY) != UP | GATEWAY || gw == 0 {
            continue;
        }
        let ip = Ipv4Addr::from(gw.to_le_bytes());
        if best.is_none_or(|(m, _)| metric < m) {
            best = Some((metric, ip));
        }
    }
    best.map(|(_, ip)| ip)
}

/// The `gateway:` line of `route -n get default` (macOS).
#[cfg(any(target_os = "macos", test))]
pub(crate) fn gateway_from_route_get(out: &str) -> Option<Ipv4Addr> {
    out.lines()
        .filter_map(|l| l.trim().strip_prefix("gateway:"))
        .find_map(|v| v.trim().parse::<Ipv4Addr>().ok())
        .filter(|ip| !ip.is_unspecified())
}

/// One `ping -c 1` run: the reply's `time=` value, or a lost request when the summary says
/// one was sent and none came back. `None` when neither shows (the tool failed).
#[cfg(any(target_os = "linux", target_os = "macos", test))]
pub(crate) fn parse_ping(out: &str) -> Option<Echo> {
    for line in out.lines() {
        if let Some(rest) = line.split_once("time=").map(|(_, r)| r) {
            let ms: f64 = rest.trim_start().split(|c: char| !(c.is_ascii_digit() || c == '.')).next()?.parse().ok()?;
            if ms.is_finite() && ms >= 0.0 {
                return Some(Echo::Reply(Duration::from_secs_f64(ms / 1000.0)));
            }
        }
    }
    // "1 packets transmitted, 0 received" (Linux) / "1 packets transmitted, 0 packets received" (macOS).
    let summary = out.lines().find(|l| l.contains("transmitted"))?;
    let received = summary.split(',').nth(1)?.split_whitespace().next()?.parse::<u32>().ok()?;
    (received == 0).then_some(Echo::Lost)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_are_names_or_addresses_only() {
        for ok in ["1.1.1.1", " one.one.one.one ", "example.com.", "router", "2606:4700:4700::1111", "a-b.c0"] {
            assert!(check_host(ok).is_ok(), "{ok}");
        }
        for bad in ["", "-f", "a b", "http://x.com", "x.com/path", "x;y", "-a.com", "a-.com", "a..com", "999.1.1.1", "1.2.3"] {
            assert!(check_host(bad).is_err(), "{bad:?}");
        }
        assert!(check_host(&"a".repeat(64)).is_err());
        assert_eq!(check_host(" 8.8.8.8 "), Ok("8.8.8.8"));
    }

    #[test]
    fn proc_route_picks_the_lowest_metric_default() {
        let table = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
            eth0\t00000000\t0102A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
            wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
            wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n";
        assert_eq!(gateway_from_proc_route(table), Some(Ipv4Addr::new(192, 168, 2, 1)));
        let only_link = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\n\
            wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\n";
        assert_eq!(gateway_from_proc_route(only_link), None);
        assert_eq!(gateway_from_proc_route(""), None);
    }

    #[test]
    fn route_get_gateway() {
        let out = "   route to: default\ndestination: default\n       mask: default\n    gateway: 192.168.1.254\n  interface: en0\n";
        assert_eq!(gateway_from_route_get(out), Some(Ipv4Addr::new(192, 168, 1, 254)));
        assert_eq!(gateway_from_route_get("route: writing to routing socket: not in table\n"), None);
    }

    fn reply_ms(echo: Option<Echo>) -> Option<f64> {
        match echo {
            Some(Echo::Reply(d)) => Some(d.as_secs_f64() * 1000.0),
            _ => None,
        }
    }

    #[test]
    fn ping_output() {
        let linux = "PING 192.168.1.1 (192.168.1.1) 56(84) bytes of data.\n\
            64 bytes from 192.168.1.1: icmp_seq=1 ttl=64 time=2.47 ms\n\n\
            --- 192.168.1.1 ping statistics ---\n1 packets transmitted, 1 received, 0% packet loss, time 0ms\n";
        assert!(reply_ms(parse_ping(linux)).is_some_and(|ms| (ms - 2.47).abs() < 1e-6));
        let mac = "PING 1.1.1.1 (1.1.1.1): 56 data bytes\n64 bytes from 1.1.1.1: icmp_seq=0 ttl=57 time=14.102 ms\n";
        assert!(reply_ms(parse_ping(mac)).is_some_and(|ms| (ms - 14.102).abs() < 1e-6));
        let lost_linux = "PING 10.0.0.9 (10.0.0.9) 56(84) bytes of data.\n\n--- 10.0.0.9 ping statistics ---\n\
            1 packets transmitted, 0 received, 100% packet loss, time 0ms\n";
        assert_eq!(parse_ping(lost_linux), Some(Echo::Lost));
        let lost_mac = "--- 10.0.0.9 ping statistics ---\n1 packets transmitted, 0 packets received, 100.0% packet loss\n";
        assert_eq!(parse_ping(lost_mac), Some(Echo::Lost));
        assert_eq!(parse_ping(""), None);
    }

    #[test]
    fn bad_hosts_never_reach_the_network() {
        let mut p = Pinger::new();
        assert!(matches!(p.ping(&PingTarget::Host { host: "-c 99 x".into() }), PingResult::BadHost { .. }));
        assert!(matches!(p.ping(&PingTarget::Host { host: "::1".into() }), PingResult::BadHost { .. }));
    }
}
