//! Moving a live tablet session between USB and Wi-Fi (record 109).
//!
//! The tablet always dials 127.0.0.1 on its side; `adb reverse` carries that to the daemon over
//! whichever adb link has the tunnel. Moving the tunnel does not move sockets that are already
//! open: they keep running over the old link for as long as it lives. So after a switch the
//! monitor calls [`move_clients`], and the stream and input handlers for those ports close their
//! sockets; the app reconnects in about half a second, this time through the new tunnel.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use tracing::info;

/// Port used for the standby Wi-Fi adb link when no other way gives one.
pub const STANDBY_PORT: u16 = 5555;

/// Shortest gap between two `adb tcpip` calls for one device. Each call restarts adbd, which
/// drops the USB link for about a second, so it must never run in a loop.
const REARM_GAP: Duration = Duration::from_secs(10 * 60);

fn senders() -> &'static Mutex<HashMap<u16, watch::Sender<u64>>> {
    static S: OnceLock<Mutex<HashMap<u16, watch::Sender<u64>>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

/// A receiver that changes each time clients on `port` should reconnect.
pub fn subscribe(port: u16) -> watch::Receiver<u64> {
    let mut map = senders().lock().unwrap_or_else(|e| e.into_inner());
    map.entry(port).or_insert_with(|| watch::channel(0).0).subscribe()
}

/// Ask every stream and input client on these ports to close so the app reconnects.
pub fn move_clients(ports: &[u16], why: &str) {
    info!("[HANDOVER] closing clients on ports {:?} so the app reconnects: {}", ports, why);
    let mut map = senders().lock().unwrap_or_else(|e| e.into_inner());
    for p in ports {
        map.entry(*p)
            .or_insert_with(|| watch::channel(0).0)
            .send_modify(|e| *e += 1);
    }
}

/// True (and remembered) when `adb tcpip` may run for this device now.
pub fn may_rearm(serial: &str) -> bool {
    static LAST: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    let mut map = LAST
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    match map.get(serial) {
        Some(t) if t.elapsed() < REARM_GAP => false,
        _ => {
            map.insert(serial.to_string(), Instant::now());
            true
        }
    }
}

/// True when something accepts a TCP connection at ip:port within a second.
pub async fn port_open(ip: &str, port: u16) -> bool {
    matches!(
        tokio::time::timeout(
            Duration::from_secs(1),
            tokio::net::TcpStream::connect((ip, port))
        )
        .await,
        Ok(Ok(_))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_clients_wakes_only_its_ports() {
        let mut a = subscribe(40001);
        let mut b = subscribe(40002);
        move_clients(&[40001], "test");
        assert!(a.has_changed().unwrap());
        assert!(!b.has_changed().unwrap());
        a.borrow_and_update();
        b.borrow_and_update();
    }

    #[test]
    fn rearm_is_rate_limited() {
        assert!(may_rearm("test-serial-rearm"));
        assert!(!may_rearm("test-serial-rearm"));
        assert!(may_rearm("test-serial-other"));
    }
}
