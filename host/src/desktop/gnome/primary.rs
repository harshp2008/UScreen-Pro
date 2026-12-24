//! Keep the desktop's main screen (GNOME's top bar and dock) on a real screen when a UScreen screen goes away.
//!
//! Super+P (or Settings > Displays) can leave the tablet as the main screen, or as the only screen with the laptop
//! panel switched off. Mutter keeps that layout while the virtual display stays connected, which it does after a
//! disconnect with `keep_alive` on, so the top bar ended up on a screen nobody could see (record 128). This module
//! reads Mutter's `GetCurrentState`, finds UScreen's screens by their EDID vendor (never by "not primary"), and applies
//! a temporary layout with the laptop's built-in panel as the main screen, switching it back on if it was off.
//!
//! Automatic callers (tablet disconnect, daemon exit, the service's stop hook) only act when the departing screen is
//! the main one or the only one. The explicit action (`uscreen display reset-primary`, the tray, the desktop app)
//! always makes the built-in panel the main screen.
// PLATFORM(gnome): Mutter DisplayConfig over busctl, temporary layouts only (nothing is written to monitors.xml)

use super::scale::{busctl_args, parse_state, Logical, State};
use std::time::Duration;
use tracing::{info, warn};

/// EDID vendor of every UScreen virtual display (`scripts/gen-edid.py`, `capture/edid.rs`).
const VENDOR: &str = "USC";

/// Which UScreen screens are going away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    /// The screen of one tablet slot (0 for the first), by its EDID serial.
    Slot(u32),
    /// Every UScreen screen (the daemon is stopping or gone).
    All,
}

/// What [`reset`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A new layout was applied.
    Moved,
    /// The main screen is already where it should be.
    Unchanged,
    /// The built-in panel is off because the lid is closed; it was left alone.
    LidClosed,
    /// The layout could not be read or Mutter refused it.
    Failed,
}

fn vendor<'a>(state: &'a State, connector: &str) -> &'a str {
    state.ids.get(connector).map_or("", |id| id[0].as_str())
}

fn leaves(state: &State, connector: &str, leaving: Leaving) -> bool {
    if vendor(state, connector) != VENDOR {
        return false;
    }
    match leaving {
        Leaving::All => true,
        Leaving::Slot(i) => state.ids[connector][2] == format!("0x{:08x}", i + 1),
    }
}

/// Where the screen of tablet slot `instance` sits in the layout, found by its connector's EDID serial.
pub fn screen_position(state: &State, instance: u32) -> Option<(i32, i32)> {
    state
        .logical
        .iter()
        .find(|l| {
            l.monitors
                .iter()
                .any(|(c, _)| leaves(state, c, Leaving::Slot(instance)))
        })
        .map(|l| (l.x, l.y))
}

/// The screen the main role goes back to: the built-in panel, else the first enabled screen that is not UScreen's,
/// else the first connected one. `None` when UScreen's screens are all there is.
fn home_screen(state: &State) -> Option<String> {
    let mut real: Vec<&String> = state
        .ids
        .keys()
        .filter(|c| vendor(state, c) != VENDOR)
        .collect();
    real.sort();
    let enabled = |c: &&String| {
        state
            .logical
            .iter()
            .any(|l| l.monitors.iter().any(|(m, _)| m == *c))
    };
    real.iter()
        .find(|c| state.builtin.contains(**c))
        .or_else(|| real.iter().find(|c| enabled(c)))
        .or_else(|| real.first())
        .map(|c| (*c).clone())
}

/// The new layout that makes a real screen the main one, or `None` when nothing needs to change.
/// With `force` it moves the main role even from another real screen.
pub fn plan(state: &State, leaving: Leaving, force: bool) -> Option<Vec<Logical>> {
    let home = home_screen(state)?;
    let holds = |l: &Logical, c: &str| l.monitors.iter().any(|(m, _)| m == c);
    let home_is_primary = state.logical.iter().any(|l| l.primary && holds(l, &home));
    if home_is_primary {
        return None;
    }
    if !force {
        let primary_leaves = state
            .logical
            .iter()
            .any(|l| l.primary && l.monitors.iter().any(|(c, _)| leaves(state, c, leaving)));
        let only_leaving = state
            .logical
            .iter()
            .all(|l| l.monitors.iter().all(|(c, _)| leaves(state, c, leaving)));
        if !primary_leaves && !only_leaving {
            return None;
        }
    }

    let mut out = state.logical.clone();
    if out.iter().any(|l| holds(l, &home)) {
        for l in &mut out {
            l.primary = holds(l, &home);
        }
        return Some(out);
    }

    // The panel is off: put it at the top left, and everything that is on to its right.
    let (mode_id, mode) = state.modes.get(&home)?;
    let scale = mode.preferred_scale;
    let width = state.layout_width(mode.width, scale);
    let min_x = out.iter().map(|l| l.x).min().unwrap_or(0);
    let min_y = out.iter().map(|l| l.y).min().unwrap_or(0);
    for l in &mut out {
        l.x = l.x - min_x + width;
        l.y -= min_y;
        l.primary = false;
    }
    out.insert(
        0,
        Logical {
            x: 0,
            y: 0,
            scale,
            transform: 0,
            primary: true,
            monitors: vec![(home, mode_id.clone())],
        },
    );
    Some(out)
}

/// Whether the home screen is a built-in panel that is off and cannot be switched on because the lid is closed.
fn blocked_by_lid(state: &State, lid_closed: bool) -> bool {
    let Some(home) = home_screen(state) else {
        return false;
    };
    lid_closed
        && state.builtin.contains(&home)
        && !state
            .logical
            .iter()
            .any(|l| l.monitors.iter().any(|(c, _)| *c == home))
}

// PLATFORM(linux): ACPI lid state; a machine without the file has no lid to close
fn lid_is_closed() -> bool {
    let Ok(dir) = std::fs::read_dir("/proc/acpi/button/lid") else {
        return false;
    };
    dir.flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("state")).ok())
        .any(|s| s.contains("closed"))
}

/// Read Mutter's current layout.
pub async fn current_state() -> Option<State> {
    let out = tokio::time::timeout(
        Duration::from_secs(3),
        tokio::process::Command::new("busctl")
            .args([
                "--user",
                "--json=short",
                "call",
                "org.gnome.Mutter.DisplayConfig",
                "/org/gnome/Mutter/DisplayConfig",
                "org.gnome.Mutter.DisplayConfig",
                "GetCurrentState",
            ])
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    out.status
        .success()
        .then(|| parse_state(&String::from_utf8_lossy(&out.stdout)))
        .flatten()
}

/// Apply `layout` as a temporary configuration on top of the state numbered `serial`.
async fn apply(serial: u32, layout: &[Logical]) -> Result<(), String> {
    let out = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::process::Command::new("busctl")
            .args(busctl_args(serial, 1, layout))
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| "busctl did not answer".to_string())?
    .map_err(|e| format!("could not run busctl: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let why = String::from_utf8_lossy(&out.stderr);
        Err(format!("Mutter refused the layout: {}", why.trim()))
    }
}

/// Make a real screen the main one if needed (always, with `force`). Retried a few times, because Mutter refuses a
/// layout based on an older state, which is what happens while the departing display is being unplugged.
pub async fn reset(leaving: Leaving, force: bool) -> Outcome {
    for attempt in 0..5 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
        let Some(state) = current_state().await else {
            continue;
        };
        let Some(layout) = plan(&state, leaving, force) else {
            return Outcome::Unchanged;
        };
        if blocked_by_lid(&state, lid_is_closed()) {
            info!("Main screen: the laptop lid is closed, leaving its panel off");
            return Outcome::LidClosed;
        }
        match apply(state.serial, &layout).await {
            Ok(()) => {
                info!("Main screen: moved back to the laptop (top bar and dock)");
                return Outcome::Moved;
            }
            Err(why) => warn!("Main screen: {why}"),
        }
    }
    Outcome::Failed
}

#[cfg(test)]
mod tests;
