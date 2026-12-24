//! What the desktop says about the virtual displays, for the Interface size setting, and the "Make laptop the main
//! screen" action.

/// The scale GNOME would pick on its own for a UScreen virtual display, in percent, so "Custom" can start where "Automatic" already is
/// and picking it changes nothing on screen. [width] and [height] (a device's panel size, if known) pick the display with that mode;
/// without them the first UScreen display is used. `None` when the layout cannot be read or no such display is up.
fn auto_percent_from(json: &str, width: Option<u32>, height: Option<u32>) -> Option<u32> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    for m in v.get("data")?.get(1)?.as_array()? {
        if m.get(0)?.get(1)?.as_str()? != "USC" {
            continue;
        }
        for mode in m.get(1)?.as_array()? {
            let current = mode
                .get(6)
                .and_then(|p| p.get("is-current"))
                .and_then(|c| c.get("data").or(Some(c)))
                .and_then(|b| b.as_bool())
                .unwrap_or(false);
            if !current {
                continue;
            }
            let (w, h) = (mode.get(1)?.as_u64()? as u32, mode.get(2)?.as_u64()? as u32);
            if width.is_some_and(|x| x != w) || height.is_some_and(|y| y != h) {
                continue;
            }
            return Some((mode.get(4)?.as_f64()? * 100.0).round() as u32);
        }
    }
    None
}

// PLATFORM(gnome): asks Mutter (busctl DisplayConfig.GetCurrentState) for the preferred scale; on other desktops the call fails and there is no answer
/// Tauri command: the automatic interface scale in percent of the virtual display of a device with this panel size.
#[tauri::command]
pub async fn display_auto_percent(width: Option<u32>, height: Option<u32>) -> Option<u32> {
    let out = tokio::process::Command::new("busctl")
        .args([
            "--user",
            "--json=short",
            "call",
            "org.gnome.Mutter.DisplayConfig",
            "/org/gnome/Mutter/DisplayConfig",
            "org.gnome.Mutter.DisplayConfig",
            "GetCurrentState",
        ])
        .output()
        .await
        .ok()?;
    auto_percent_from(&String::from_utf8_lossy(&out.stdout), width, height)
}

// PLATFORM(gnome): the daemon binary does this through Mutter; it prints a line and does nothing on other desktops
/// Tauri command: make the laptop's own screen the main screen (top bar and dock) again, switching it on if Super+P
/// turned it off. Runs `uscreen display reset-primary`, which also works while the daemon is stopped.
#[tauri::command]
pub async fn make_laptop_primary() -> Result<String, String> {
    let bin = crate::daemon::daemon_binary().ok_or("uscreen daemon binary not found")?;
    let out = tokio::process::Command::new(bin)
        .args(["display", "reset-primary"])
        .output()
        .await
        .map_err(|e| format!("Failed to run uscreen: {e}"))?;
    if out.status.success() {
        Ok(last_line(&out.stdout))
    } else {
        Err(last_line(&out.stderr))
    }
}

/// The message a command ends with. The binary also writes log lines to stdout, ahead of it.
fn last_line(out: &[u8]) -> String {
    String::from_utf8_lossy(out)
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Mutter `GetCurrentState` reply: the built-in panel and two UScreen displays of different sizes.
    const STATE: &str = r#"{"data":[3,[
      [["eDP-1","AUO","0x6db2","0x0"],[["1920x1080@60.000",1920,1080,60.0,1.0,[1.0],{"is-current":{"type":"b","data":true}}]],{}],
      [["DVI-I-1","USC","UScreen","0x00000001"],[["2340x1080@90.000",2340,1080,90.0,2.5,[1.0,2.5],{"is-current":{"type":"b","data":true}}]],{}],
      [["DVI-I-2","USC","UScreen","0x00000002"],[["2560x1600@90.000",2560,1600,90.0,1.748633861541748,[1.0,1.7486],{"is-current":{"type":"b","data":true}}]],{}]],[],{}]}"#;

    /// The button shows the command's message, not the log line printed before it.
    #[test]
    fn the_commands_last_line_is_the_message() {
        let out = b"\x1b[2m2026\x1b[0m INFO main screen moved\nThe laptop's screen is the main screen again.\n\n";
        assert_eq!(
            last_line(out),
            "The laptop's screen is the main screen again."
        );
        assert_eq!(last_line(b""), "");
    }

    /// The panel size picks the display; without it the first UScreen display answers; the laptop is never one.
    #[test]
    fn the_matching_display_gives_its_preferred_percent() {
        assert_eq!(auto_percent_from(STATE, Some(2560), Some(1600)), Some(175));
        assert_eq!(auto_percent_from(STATE, Some(2340), None), Some(250));
        assert_eq!(auto_percent_from(STATE, None, None), Some(250));
        assert_eq!(auto_percent_from(STATE, Some(800), Some(600)), None);
        assert_eq!(auto_percent_from("not json", None, None), None);
    }
}

// PLATFORM(wayland): Dynamic needs the GNOME Shell extension's focus reports, so only GNOME on Wayland offers it
/// Whether the Dynamic pen style can work in this session: GNOME on Wayland. `session` is `XDG_SESSION_TYPE`, `desktop` is
/// `XDG_CURRENT_DESKTOP` (a colon-separated list such as `ubuntu:GNOME`). Mirrors the daemon's own check.
fn dynamic_pen_from(session: &str, desktop: &str) -> bool {
    session.eq_ignore_ascii_case("wayland")
        && desktop
            .split(':')
            .any(|d| d.trim().eq_ignore_ascii_case("GNOME"))
}

/// Tauri command: whether to offer the Dynamic pen style in this session.
#[tauri::command]
pub fn dynamic_pen_available() -> bool {
    dynamic_pen_from(
        &std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
        &std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
    )
}

#[cfg(test)]
mod dynamic_pen_tests {
    use super::dynamic_pen_from;

    /// Only GNOME under Wayland offers Dynamic.
    #[test]
    fn offered_on_gnome_wayland_only() {
        assert!(dynamic_pen_from("wayland", "ubuntu:GNOME"));
        assert!(!dynamic_pen_from("x11", "ubuntu:GNOME"));
        assert!(!dynamic_pen_from("wayland", "KDE"));
        assert!(!dynamic_pen_from("", ""));
    }
}
