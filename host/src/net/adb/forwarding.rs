//! The `adb reverse` tunnels for video and input: which device ports map to which host ports for a session, and
//! setting them up and tearing them down. Owns the port mapping; discovery and launching the app are elsewhere.

use super::*;

/// The device-side ports the Android app falls back to when it is launched without port extras.
const APP_VIDEO_PORT: u16 = 8890;

/// The device-side input port the Android app falls back to when it is launched without port extras.
const APP_INPUT_PORT: u16 = 8891;

/// `(device port, host port)` pairs to reverse for one tablet.
///
/// The app is launched with the host's ports as extras, so each tablet's own ports are mapped
/// to themselves. The app's fixed defaults (8890/8891) are mapped to this tablet's host ports as
/// well: `adb reverse` is per device, so two tablets can both own device port 8890 while their
/// host listeners differ, and an app started by hand (without extras) still reaches its own
/// host session. Ported from upstream UScreen 1.2.14 ("fixed device ports").
fn reverse_pairs(video_port: u16, input_port: u16) -> Vec<(u16, u16)> {
    let mut pairs = vec![
        (video_port, video_port),
        (input_port, input_port),
        (APP_VIDEO_PORT, video_port),
        (APP_INPUT_PORT, input_port),
    ];
    let mut seen = Vec::new();
    pairs.retain(|p| {
        let new = !seen.contains(p);
        seen.push(*p);
        new
    });
    pairs
}

/// Establish reverse port forwarding tunnels via ADB to route client TCP connections back to host ports.
///
/// Retries up to 3 times with a short backoff to handle transient ADB daemon restarts. See
/// [`reverse_pairs`] for what is mapped.
pub async fn setup_adb_forwarding(serial: &str, video_port: u16, input_port: u16) -> Result<()> {
    info!(
        "[ADB-FORWARD] Setting up reverse port forwarding for {} (video={}, input={})",
        serial, video_port, input_port
    );
    for (device_port, host_port) in reverse_pairs(video_port, input_port) {
        let remote = format!("tcp:{}", device_port);
        let local = format!("tcp:{}", host_port);
        let mut last_err = String::new();
        let mut success = false;
        for attempt in 1..=3 {
            let r = tokio::time::timeout(
                Duration::from_secs(2),
                Command::new("adb")
                    .args(["-s", serial, "reverse", &remote, &local])
                    .output(),
            )
            .await;
            match r {
                Ok(Ok(output)) if output.status.success() => {
                    success = true;
                    break;
                }
                Ok(Ok(output)) => {
                    last_err = String::from_utf8_lossy(&output.stderr).trim().to_string();
                }
                Ok(Err(e)) => {
                    last_err = e.to_string();
                }
                Err(_) => {
                    last_err = format!("adb reverse {} {} timed out", remote, local);
                }
            }
            if attempt < 3 {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        }
        if !success {
            anyhow::bail!(
                "adb reverse {} {} failed after 3 attempts: {}",
                remote,
                local,
                last_err
            );
        }
    }
    info!(
        "[ADB-FORWARD] Successfully established reverse port forwarding for {}",
        serial
    );
    Ok(())
}

/// Whether `adb reverse --list` output shows every tunnel this session needs ([`reverse_pairs`]).
///
/// A line reads `<transport> tcp:<device port> tcp:<host port>` (for example
/// `UsbFfs tcp:8890 tcp:8890`); only the last two words are compared, so the transport name and
/// any other tablet's tunnels do not matter.
fn reverse_present(list: &str, video_port: u16, input_port: u16) -> bool {
    reverse_pairs(video_port, input_port)
        .into_iter()
        .all(|(device_port, host_port)| {
            let device = format!("tcp:{}", device_port);
            let host = format!("tcp:{}", host_port);
            list.lines().any(|line| {
                let words: Vec<&str> = line.split_whitespace().collect();
                words.len() >= 3
                    && words[words.len() - 2] == device
                    && words[words.len() - 1] == host
            })
        })
}

/// Set the tunnels up again when they have disappeared from a tablet that is still attached.
///
/// A killed or restarted adb server (`adb kill-server`, an IDE or another tool restarting it)
/// drops every `adb reverse` while the tablet stays plugged in, so nothing else in the monitor
/// notices: the stream just stops and the app sits on "connecting". The app keeps retrying, so
/// putting the tunnels back is enough for it to reconnect by itself. Does nothing when the
/// tunnels are there or adb cannot answer. Ported from upstream UScreen 1.2.16 (#60).
pub async fn restore_forwarding(serial: &str, video_port: u16, input_port: u16) {
    let listed = tokio::time::timeout(
        Duration::from_secs(2),
        Command::new("adb")
            .args(["-s", serial, "reverse", "--list"])
            .output(),
    )
    .await;
    let Ok(Ok(out)) = listed else {
        return;
    };
    if !out.status.success()
        || reverse_present(
            &String::from_utf8_lossy(&out.stdout),
            video_port,
            input_port,
        )
    {
        return;
    }
    match setup_adb_forwarding(serial, video_port, input_port).await {
        Ok(()) => info!(
            "[ADB-FORWARD] Port forwarding on {} was gone (adb server restarted?) — set up again",
            serial
        ),
        Err(e) => warn!(
            "[ADB-FORWARD] Port forwarding on {} is gone and could not be restored: {}",
            serial, e
        ),
    }
}

/// Teardown reverse port forwarding tunnels for the given serial.
pub async fn teardown_adb_forwarding(serial: &str, video_port: u16, input_port: u16) {
    info!(
        "[ADB-FORWARD] Tearing down reverse port forwarding for {} (video={}, input={})",
        serial, video_port, input_port
    );
    let mut ports_to_remove: Vec<u16> = reverse_pairs(video_port, input_port)
        .into_iter()
        .map(|(device_port, _)| device_port)
        .collect();
    ports_to_remove.sort_unstable();
    ports_to_remove.dedup();
    for port in ports_to_remove {
        let arg = format!("tcp:{}", port);
        let _ = tokio::time::timeout(
            Duration::from_millis(500),
            Command::new("adb")
                .args(["-s", serial, "reverse", "--remove", &arg])
                .output(),
        )
        .await;
    }
}

/// Tests for the port mapping of `adb reverse`.
#[cfg(test)]
mod tests {
    use super::*;

    /// Reversed ports keep the app's fixed device ports for every host session: slot 0 maps each port once, later slots map their own ports and also the app's defaults.
    #[test]
    fn reverse_keeps_the_apps_fixed_device_ports_for_every_host_session() {
        // Slot 0 uses the defaults: nothing is mapped twice.
        assert_eq!(reverse_pairs(8890, 8891), vec![(8890, 8890), (8891, 8891)]);
        // Later slots keep their own ports and also expose the app's defaults.
        for (video, input) in [(8892, 8893), (8894, 8895), (9000, 9001)] {
            let pairs = reverse_pairs(video, input);
            assert!(pairs.contains(&(video, video)) && pairs.contains(&(input, input)));
            assert!(pairs.contains(&(8890, video)) && pairs.contains(&(8891, input)));
            assert_eq!(pairs.len(), 4);
        }
    }

    /// The tunnel check needs every pair, compares only the two port words, and tells one
    /// tablet's tunnels from another's.
    #[test]
    fn reverse_list_is_checked_for_every_tunnel() {
        let slot0 = "UsbFfs tcp:8890 tcp:8890\nUsbFfs tcp:8891 tcp:8891\n";
        assert!(reverse_present(slot0, 8890, 8891));
        // Wireless adb names the transport differently; that does not matter.
        assert!(reverse_present(
            "192.168.1.20:5555 tcp:8890 tcp:8890\n192.168.1.20:5555 tcp:8891 tcp:8891\n",
            8890,
            8891
        ));
        // Gone after an adb server restart, or only half there.
        assert!(!reverse_present("", 8890, 8891));
        assert!(!reverse_present("UsbFfs tcp:8890 tcp:8890\n", 8890, 8891));
        // A second tablet needs its own ports and the app's defaults pointing at them.
        let slot1 = "UsbFfs tcp:8892 tcp:8892\nUsbFfs tcp:8893 tcp:8893\n\
                     UsbFfs tcp:8890 tcp:8892\nUsbFfs tcp:8891 tcp:8893\n";
        assert!(reverse_present(slot1, 8892, 8893));
        assert!(!reverse_present(slot1, 8890, 8891));
        // The defaults alone are not enough for a second tablet.
        assert!(!reverse_present(
            "UsbFfs tcp:8890 tcp:8892\nUsbFfs tcp:8891 tcp:8893\n",
            8892,
            8893
        ));
    }
}
