//! Host-side pairing and wireless-transport helpers built on adb: mDNS
//! discovery of the TLS connect endpoint, the legacy `adb tcpip` fallback for pre-Android-11
//! devices (with unique per-device ports), and Wi-Fi provisioning over an existing USB link.
//! The device's Android API level (see [`query_device_api_level`]) decides which path is used.

use anyhow::{Context, Result};
use tracing::{info, warn};

/// Queries the Android API level (SDK integer) of a connected device via adb shell.
pub async fn query_device_api_level(serial: &str) -> Option<u32> {
    let out = tokio::process::Command::new("adb")
        .args(["-s", serial, "shell", "getprop", "ro.build.version.sdk"])
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    s.trim().parse::<u32>().ok()
}

// Record 109: `adb mdns services` finds nothing with Debian's adb 34, so the TLS port is found
// with our own mDNS query (net::mdns) and the tablet's socket table instead.

// PLATFORM(android): Android before 11 has no wireless pairing; the fallback is an adb tcpip port allocated per device
/// Allocates the next available collision-free legacy TCP port for Android <11.
/// Starts at 5556 to prevent collisions with the standard default 5555.
pub fn allocate_unique_legacy_port(existing_ports: &[u16]) -> u16 {
    let mut candidate = 5556u16;
    while candidate < 65535 {
        if candidate != 5555 && !existing_ports.contains(&candidate) {
            return candidate;
        }
        candidate = candidate.saturating_add(1);
    }
    5556
}

/// Ports already given to old (Android 10 or older) devices, read from every saved address:
/// each device profile's `wifi_address` and the top-level one. Record 111: two old devices
/// must not share an `ip:port` name in the config, so each gets its own port.
pub fn legacy_ports_in_use(cfg: &crate::config::FileConfig) -> Vec<u16> {
    let mut ports = Vec::new();
    let top = Some(cfg.wifi_address.clone()).filter(|a| !a.trim().is_empty());
    for addr in cfg
        .tablets
        .values()
        .filter_map(|p| p.wifi_address.clone())
        .chain(top)
    {
        if let Some(port) = addr
            .rsplit_once(':')
            .and_then(|(_, p)| p.parse::<u16>().ok())
        {
            ports.push(port);
        }
    }
    ports
}

/// What the user is told, once per device, before plain `adb tcpip` is used (record 111).
pub const LEGACY_WARNING: &str = "This device runs Android 10 or older, which has no encrypted \
wireless debugging. UScreen will use plain adb over Wi-Fi on its own port: anyone on the same \
network can connect to that port and control the device while it is open. Use it only on a \
network you trust, and run `uscreen wifi --off` (or reboot the device) to close it. This is \
your call: UScreen allows it so old devices stay usable.";

/// Shows [`LEGACY_WARNING`] once for a device: on the desktop (notify-send, if present) and in
/// the log. Returns true when it was shown now. The caller saves `cfg`.
pub fn warn_legacy_once(cfg: &mut crate::config::FileConfig, key: &str) -> bool {
    let profile = cfg.tablets.entry(key.to_string()).or_default();
    if profile.legacy_warning_shown == Some(true) {
        return false;
    }
    profile.legacy_warning_shown = Some(true);
    warn!("{} ({})", LEGACY_WARNING, key);
    let _ = std::process::Command::new("notify-send")
        .args([
            "-a",
            "UScreen",
            "UScreen: unencrypted Wi-Fi link",
            LEGACY_WARNING,
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    true
}

// PLATFORM(android): `adb tcpip <port>` on an Android 10 or older device
/// Configures legacy ADB over TCP/IP on a specific dynamic port.
pub async fn enable_legacy_tcpip(serial: &str, port: u16) -> Result<()> {
    info!("Setting legacy ADB tcpip port for {} to {}", serial, port);
    let out = tokio::process::Command::new("adb")
        .args(["-s", serial, "tcpip", &port.to_string()])
        .output()
        .await
        .context("Failed to execute `adb tcpip`")?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("Failed to set tcpip {}: {}", port, err);
    }
    Ok(())
}

/// Queries the IP of a connected Android device over USB adb shell.
pub async fn get_device_wlan_ip(serial: &str) -> Option<String> {
    let out = tokio::process::Command::new("adb")
        .args([
            "-s", serial, "shell", "ip", "-f", "inet", "addr", "show", "wlan0",
        ])
        .output()
        .await
        .ok()?;

    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("inet ") {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 2 {
                let cidr = parts[1];
                if let Some((ip, _)) = cidr.split_once('/') {
                    return Some(ip.to_string());
                }
                return Some(cidr.to_string());
            }
        }
    }
    None
}

/// adbd's listening TCP ports, read over USB from the kernel's socket table (record 109).
///
/// Android 16 refuses `getprop service.adb.tls.port` to the shell, but `/proc/net/tcp6` still
/// lists listening sockets with their owner. adbd runs as the shell user (uid 2000), so its
/// wireless-debugging port is a listener of uid 2000 on every address. The plain `adb tcpip`
/// port, if one was ever turned on, is left out so it is never chosen.
pub async fn usb_adbd_listen_ports(serial: &str) -> Vec<u16> {
    let Ok(out) = tokio::process::Command::new("adb")
        .args([
            "-s",
            serial,
            "shell",
            "cat /proc/net/tcp6 /proc/net/tcp; getprop service.adb.tcp.port",
        ])
        .output()
        .await
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let legacy: Option<u16> = text.lines().last().and_then(|l| l.trim().parse().ok());
    // adbd also owns the device side of every `adb reverse` tunnel (8890 and 8891 for UScreen).
    let reverse = match tokio::process::Command::new("adb")
        .args(["-s", serial, "reverse", "--list"])
        .output()
        .await
    {
        Ok(o) => reverse_ports(&String::from_utf8_lossy(&o.stdout)),
        Err(_) => Vec::new(),
    };
    parse_adbd_listeners(&text)
        .into_iter()
        .filter(|p| Some(*p) != legacy && *p != 5555 && !reverse.contains(p))
        .collect()
}

/// Device-side ports of `adb reverse --list` lines (`<transport> tcp:8890 tcp:8890`).
fn reverse_ports(list: &str) -> Vec<u16> {
    list.lines()
        .filter_map(|l| {
            l.split_whitespace()
                .nth(1)?
                .strip_prefix("tcp:")?
                .parse()
                .ok()
        })
        .collect()
}

/// Listening ports of uid 2000 on the wildcard address, from `/proc/net/tcp{,6}` text.
fn parse_adbd_listeners(text: &str) -> Vec<u16> {
    let mut ports = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 8 || f[3] != "0A" || f[7] != "2000" {
            continue;
        }
        let Some((addr, port)) = f[1].rsplit_once(':') else {
            continue;
        };
        if !addr.chars().all(|c| c == '0') {
            continue;
        }
        if let Ok(p) = u16::from_str_radix(port, 16) {
            if !ports.contains(&p) {
                ports.push(p);
            }
        }
    }
    ports
}

/// `adb connect` and report whether adb says it is connected.
async fn adb_connect_ok(endpoint: &str) -> bool {
    let out = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        tokio::process::Command::new("adb")
            .args(["connect", endpoint])
            .output(),
    )
    .await;
    match out {
        Ok(Ok(o)) => {
            let said = String::from_utf8_lossy(&o.stdout);
            said.contains("connected to") && !said.contains("failed")
        }
        _ => false,
    }
}

/// Remember where `serial` was reached over Wi-Fi. `secure_port` is the wireless-debugging port;
/// `None` (the legacy `adb tcpip` route) leaves the saved one alone.
fn save_wifi_endpoint(serial: &str, endpoint: &str, secure_port: Option<u16>) {
    let saved = crate::config::FileConfig::update(|cfg| {
        let profile = cfg.tablets.entry(serial.to_string()).or_default();
        let secure_port = secure_port.or(profile.secure_port);
        if profile.wifi_address.as_deref() == Some(endpoint) && profile.secure_port == secure_port {
            return false;
        }
        profile.wifi_address = Some(endpoint.to_string());
        profile.secure_port = secure_port;
        true
    });
    if let Err(e) = saved {
        warn!("Could not save the Wi-Fi address of {}: {}", serial, e);
    }
}

/// Find the tablet's wireless-debugging (TLS) port and connect to it (record 109).
///
/// This is Android's own secure wireless debugging: the link is encrypted and only a computer
/// whose adb key the tablet already trusts (allowed once over USB, or paired with a code) gets
/// in. No `adb tcpip` port is opened. Candidates come from mDNS first and, while the cable is in,
/// from the tablet's socket table; each is tried until adb says it is connected. The endpoint is
/// saved as the device's Wi-Fi address and secure port, so the watchdog can reconnect to it.
pub async fn connect_wireless_debugging(serial: &str, ip: &str) -> Result<Option<String>> {
    for attempt in 0..3 {
        let mut ports: Vec<u16> =
            crate::net::mdns::find_adb_tls(std::time::Duration::from_millis(1500))
                .await
                .into_iter()
                .filter(|e| e.serial == serial && e.ip == ip)
                .map(|e| e.port)
                .collect();
        // The newest announcement is listed last; try it first.
        ports.reverse();
        for p in usb_adbd_listen_ports(serial).await {
            if !ports.contains(&p) {
                ports.push(p);
            }
        }
        for port in ports {
            let endpoint = format!("{}:{}", ip, port);
            if crate::net::handover::port_open(ip, port).await && adb_connect_ok(&endpoint).await {
                save_wifi_endpoint(serial, &endpoint, Some(port));
                info!(
                    "Wireless debugging link ready for {}: {} (TLS)",
                    serial, endpoint
                );
                return Ok(Some(endpoint));
            }
        }
        if attempt < 2 {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    }
    warn!(
        "No wireless debugging port answered for {} at {}. On the tablet: Settings > Developer \
         options > Wireless debugging, turn it on and allow this network (\"Always allow on this \
         network\"). If this computer was never allowed over USB, pair it there with a code.",
        serial, ip
    );
    Ok(None)
}

/// Reconnect devices whose saved Wi-Fi address stopped answering, by asking mDNS for their
/// current wireless-debugging port (it changes when the tablet's Wi-Fi reconnects). Needs no
/// cable. At most once every 30 seconds.
pub async fn rediscover_wireless_debugging(stale: Vec<(String, String)>) {
    if stale.is_empty()
        || !crate::net::handover::not_within("rediscover", std::time::Duration::from_secs(30))
    {
        return;
    }
    let found = crate::net::mdns::find_adb_tls(std::time::Duration::from_millis(1500)).await;
    for (serial, old) in stale {
        let ip = old
            .rsplit_once(':')
            .map(|(h, _)| h.to_string())
            .unwrap_or_default();
        for ep in found.iter().rev().filter(|e| e.serial == serial) {
            let endpoint = format!("{}:{}", ep.ip, ep.port);
            if endpoint == old || !crate::net::handover::port_open(&ep.ip, ep.port).await {
                continue;
            }
            if adb_connect_ok(&endpoint).await {
                info!(
                    "Wireless debugging for {} moved from {} to {} (found over mDNS{})",
                    serial,
                    old,
                    endpoint,
                    if ep.ip != ip { ", new IP" } else { "" }
                );
                save_wifi_endpoint(&serial, &endpoint, Some(ep.port));
                break;
            }
        }
    }
}

/// Version-aware automatic provisioning pipeline called when a device connects via USB.
/// - If API >= 30: Enables wireless debugging and connects to its TLS port
///   ([`connect_wireless_debugging`]). Never opens a plain `adb tcpip` port.
/// - If API < 30: Gates on allow_legacy_fallback and allocates a unique non-colliding port.
pub async fn provision_wifi_for_device(
    serial: &str,
    auto_enable_wifi_adb: bool,
    allow_legacy_fallback: bool,
) -> Result<Option<String>> {
    if !auto_enable_wifi_adb {
        info!(
            "Auto-enable Wi-Fi ADB is disabled in config. Skipping provisioning for {}",
            serial
        );
        return Ok(None);
    }

    let api_level = match query_device_api_level(serial).await {
        Some(lvl) => lvl,
        None => {
            warn!(
                "Could not determine Android API level for device {}",
                serial
            );
            return Ok(None);
        }
    };

    info!(
        "Device {} is running Android API level {}",
        serial, api_level
    );

    // Cache the API level in the profile, if the device has one.
    let cached = crate::config::FileConfig::update(|cfg| {
        let Some(profile) = cfg.tablets.get_mut(serial) else {
            return false;
        };
        profile.api_level.replace(api_level) != Some(api_level)
    });
    if let Err(e) = cached {
        warn!("Could not save the Android version of {}: {}", serial, e);
    }

    if api_level >= 30 {
        // Android 11+: Secure Pairing Architecture
        info!(
            "Device {} (API {}) supports Secure TLS Wireless Debugging",
            serial, api_level
        );

        // Ensure Wireless Debugging is enabled on the device
        let _ = tokio::process::Command::new("adb")
            .args([
                "-s",
                serial,
                "shell",
                "settings",
                "put",
                "global",
                "adb_wifi_enabled",
                "1",
            ])
            .output()
            .await;

        if let Some(ip) = get_device_wlan_ip(serial).await {
            info!("Device {} wlan0 IP: {}", serial, ip);
            // Record 109: find the TLS port ourselves (mDNS, then the socket table over USB)
            // instead of `adb mdns services`, which finds nothing on Debian's adb.
            return connect_wireless_debugging(serial, &ip).await;
        }
        Ok(None)
    } else {
        // Android <11: Legacy Fallback Architecture
        if !allow_legacy_fallback {
            warn!(
                "Device {} runs Android API {} (<30). 'allow_legacy_fallback' is false — Wi-Fi ADB provisioning blocked.",
                serial, api_level
            );
            return Ok(None);
        }

        info!(
            "Device {} runs Android API {} (<30). Provisioning via dynamic legacy port.",
            serial, api_level
        );

        // Collect existing assigned legacy ports to prevent port collision
        let existing_ports = legacy_ports_in_use(&crate::config::FileConfig::load());
        if let Err(e) = crate::config::FileConfig::update(|cfg| warn_legacy_once(cfg, serial)) {
            warn!("Could not save that the warning was shown: {}", e);
        }

        let dynamic_port = allocate_unique_legacy_port(&existing_ports);
        enable_legacy_tcpip(serial, dynamic_port).await?;

        if let Some(ip) = get_device_wlan_ip(serial).await {
            let endpoint = format!("{}:{}", ip, dynamic_port);
            info!(
                "Legacy device {} provisioned on unique port: {}",
                serial, endpoint
            );
            save_wifi_endpoint(serial, &endpoint, None);

            let _ = tokio::process::Command::new("adb")
                .args(["connect", &endpoint])
                .output()
                .await;
            return Ok(Some(endpoint));
        }

        Ok(None)
    }
}

#[cfg(test)]
mod adbd_port_tests {
    use super::parse_adbd_listeners;

    #[test]
    fn each_old_device_gets_its_own_port() {
        let mut cfg = crate::config::FileConfig::default();
        let first = super::allocate_unique_legacy_port(&super::legacy_ports_in_use(&cfg));
        cfg.tablets.entry("OLD1".into()).or_default().wifi_address =
            Some(format!("192.168.1.20:{}", first));
        cfg.wifi_address = "192.168.1.21:5557".into();
        let second = super::allocate_unique_legacy_port(&super::legacy_ports_in_use(&cfg));
        assert_eq!(first, 5556);
        assert_eq!(second, 5558);
    }

    #[test]
    fn legacy_warning_is_shown_once_per_device() {
        let mut cfg = crate::config::FileConfig::default();
        assert!(super::warn_legacy_once(&mut cfg, "OLD1"));
        assert!(!super::warn_legacy_once(&mut cfg, "OLD1"));
        assert!(super::warn_legacy_once(&mut cfg, "OLD2"));
    }

    #[test]
    fn finds_adbd_listeners_only() {
        // Real lines from the tablet, 17 December 2026: 35721 (another app), 5555 and 37129 (adbd),
        // 53601 bound to one address.
        let text = "  sl  local_address remote_address st tx rx tr tm retr uid timeout inode
   0: 00000000000000000000000000000000:8B89 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000 10315        0 2292827
   1: 00000000000000000000000000000000:15B3 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  2000        0 2958856
   2: 0000000000000000FFFF00000601A8C0:D161 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000 10240        0 2973186
   3: 00000000000000000000000000000000:9109 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  2000        0 2989793
";
        assert_eq!(parse_adbd_listeners(text), vec![5555, 37129]);
    }

    #[test]
    fn reads_reverse_tunnel_ports() {
        let list = "UsbFfs tcp:8890 tcp:8890\nUsbFfs tcp:8891 tcp:8891\n";
        assert_eq!(super::reverse_ports(list), vec![8890, 8891]);
    }
}
