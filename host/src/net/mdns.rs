//! A small mDNS client for adb's wireless-debugging service, `_adb-tls-connect._tcp` (record 109).
//!
//! Android 11+ wireless debugging listens on a random TLS port that changes each time it
//! restarts (a Wi-Fi reconnect, a reboot) and announces it over mDNS. `adb mdns services` is
//! meant to find it, but Debian's adb 34 (Ubuntu 24.04) finds nothing, while the tablet answers
//! a plain mDNS question at once. So the daemon asks the question itself: one UDP packet to
//! 224.0.0.251:5353, then it reads the answers for a moment. Nothing is installed and no
//! system service is touched.

use std::collections::HashMap;
use std::time::Duration;
use tokio::net::UdpSocket;

/// The service adbd announces for the TLS connect port.
pub const ADB_TLS_CONNECT: &str = "_adb-tls-connect._tcp.local";

/// One announced wireless-debugging endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbTlsEndpoint {
    /// The serial from the instance name `adb-<serial>-<random>`.
    pub serial: String,
    /// The address the answer came from (or its A record).
    pub ip: String,
    pub port: u16,
}

/// A DNS question for `service` (PTR, class IN with the unicast-response bit).
pub fn build_query(service: &str) -> Vec<u8> {
    let mut q = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in service.split('.').filter(|l| !l.is_empty()) {
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.push(0);
    q.extend_from_slice(&[0, 12, 0x80, 0x01]);
    q
}

/// Read a (possibly compressed) name at `pos`. Returns the name and the offset just after it.
fn read_name(buf: &[u8], pos: usize) -> Option<(String, usize)> {
    let mut labels: Vec<String> = Vec::new();
    let mut p = pos;
    let mut end: Option<usize> = None;
    for _ in 0..128 {
        let len = *buf.get(p)? as usize;
        if len == 0 {
            return Some((labels.join("."), end.unwrap_or(p + 1)));
        }
        if len & 0xC0 == 0xC0 {
            let ptr = ((len & 0x3F) << 8) | *buf.get(p + 1)? as usize;
            end.get_or_insert(p + 2);
            p = ptr;
            continue;
        }
        let label = buf.get(p + 1..p + 1 + len)?;
        labels.push(String::from_utf8_lossy(label).into_owned());
        p += 1 + len;
    }
    None
}

fn u16_at(buf: &[u8], p: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*buf.get(p)?, *buf.get(p + 1)?]))
}

/// Serial from an instance name such as `adb-R52X708AEHK-kAXrKF (2)`.
fn serial_of(instance: &str) -> Option<String> {
    let rest = instance.strip_prefix("adb-")?;
    let (serial, _) = rest.rsplit_once('-')?;
    (!serial.is_empty()).then(|| serial.to_string())
}

/// Every `_adb-tls-connect` endpoint in one mDNS answer packet received from `src_ip`.
/// Records with a TTL of 0 (a goodbye) are skipped.
pub fn parse_response(buf: &[u8], src_ip: &str) -> Vec<AdbTlsEndpoint> {
    let mut out = Vec::new();
    let (Some(qd), Some(an), Some(ns), Some(ar)) = (
        u16_at(buf, 4),
        u16_at(buf, 6),
        u16_at(buf, 8),
        u16_at(buf, 10),
    ) else {
        return out;
    };
    let mut p = 12;
    for _ in 0..qd {
        let Some((_, next)) = read_name(buf, p) else {
            return out;
        };
        p = next + 4;
    }
    // (instance, port, target host)
    let mut srv: Vec<(String, u16, String)> = Vec::new();
    let mut a: HashMap<String, String> = HashMap::new();
    for _ in 0..(an as usize + ns as usize + ar as usize) {
        let Some((name, next)) = read_name(buf, p) else {
            break;
        };
        let (Some(rtype), Some(ttl_hi), Some(ttl_lo), Some(rdlen)) = (
            u16_at(buf, next),
            u16_at(buf, next + 4),
            u16_at(buf, next + 6),
            u16_at(buf, next + 8),
        ) else {
            break;
        };
        let rdata = next + 10;
        let ttl = ((ttl_hi as u32) << 16) | ttl_lo as u32;
        match rtype {
            33 if ttl > 0 && name.ends_with(ADB_TLS_CONNECT) => {
                if let (Some(port), Some((target, _))) =
                    (u16_at(buf, rdata + 4), read_name(buf, rdata + 6))
                {
                    let instance = name
                        .strip_suffix(ADB_TLS_CONNECT)
                        .unwrap_or(&name)
                        .trim_end_matches('.')
                        .to_string();
                    srv.push((instance, port, target));
                }
            }
            1 if rdlen == 4 => {
                if let Some(b) = buf.get(rdata..rdata + 4) {
                    a.insert(name.clone(), format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]));
                }
            }
            _ => {}
        }
        p = rdata + rdlen as usize;
    }
    for (instance, port, target) in srv {
        if let Some(serial) = serial_of(&instance) {
            let ip = a
                .get(&target)
                .cloned()
                .unwrap_or_else(|| src_ip.to_string());
            let ep = AdbTlsEndpoint { serial, ip, port };
            if !out.contains(&ep) {
                out.push(ep);
            }
        }
    }
    out
}

/// Ask the local network who offers wireless debugging, and collect answers for `wait`.
pub async fn find_adb_tls(wait: Duration) -> Vec<AdbTlsEndpoint> {
    let mut found = Vec::new();
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0").await else {
        return found;
    };
    if sock
        .send_to(&build_query(ADB_TLS_CONNECT), "224.0.0.251:5353")
        .await
        .is_err()
    {
        return found;
    }
    let deadline = tokio::time::Instant::now() + wait;
    let mut buf = vec![0u8; 9000];
    while let Ok(Ok((n, from))) = tokio::time::timeout_at(deadline, sock.recv_from(&mut buf)).await
    {
        for ep in parse_response(&buf[..n], &from.ip().to_string()) {
            if !found.contains(&ep) {
                found.push(ep);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tablet's real answer, captured on 17 December 2026 (two instances: a stale one on
    /// 36411 and the live one on 37129).
    const TABLET_ANSWER: &str = "000084000001000200000008105f6164622d746c732d636f6e6e656374045f746370056c6f63616c00000c8001c00c000c00010000000a0019166164622d523532583730384145484b2d6b4158724b46c00cc00c000c00010000000a001d1a6164622d523532583730384145484b2d6b4158724b4620283229c00cc039002100010000000a0010000000008e3b07416e64726f6964c022c039001000010000000a001b086170693d33362e310d6e616d653d534d2d583631364203763d31c05e002100010000000a0008000000009109c08dc05e001000010000000a001b086170693d33362e310d6e616d653d534d2d583631364203763d31c08d000100010000000a0004c0a80106c08d001c00010000000a00102401490088b219a59428d8cbf98aa9bdc08d001c00010000000a0010fe80000000000000320beb880aa92d48c08d001c00010000000a00102401490088b219a55e507485e5a8e61a";

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn parses_the_tablets_answer() {
        let eps = parse_response(&hex(TABLET_ANSWER), "192.168.1.6");
        let ports: Vec<u16> = eps.iter().map(|e| e.port).collect();
        assert_eq!(ports, vec![36411, 37129]);
        assert!(eps
            .iter()
            .all(|e| e.serial == "R52X708AEHK" && e.ip == "192.168.1.6"));
    }

    #[test]
    fn query_names_the_service() {
        let q = build_query(ADB_TLS_CONNECT);
        assert_eq!(&q[4..6], &[0, 1]);
        assert!(q.windows(15).any(|w| w == b"\x10_adb-tls-conne"));
        assert_eq!(&q[q.len() - 4..], &[0, 12, 0x80, 0x01]);
    }

    #[test]
    fn junk_is_ignored() {
        assert!(parse_response(&[], "1.2.3.4").is_empty());
        assert!(parse_response(&[0xff; 40], "1.2.3.4").is_empty());
        assert_eq!(serial_of("adb-ABC-xyz (2)").as_deref(), Some("ABC"));
        assert_eq!(serial_of("Android"), None);
    }
}
