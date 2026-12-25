//! What a connected device tells the daemon, and where it is saved.
//!
//! Only what the device itself sends is written back: its panel size, the stream settings picked
//! on it and the transport picked on it. Values derived from the config when a device connects are
//! never saved, so connecting a device does not rewrite the global settings (records 110, 112).
//!
//! `keys` are the names the device's profile may be stored under, best first (hardware serial,
//! then adb serial). The first that has a profile is the device's; a device without one (never
//! paired, or just forgotten) gets nothing saved to a profile.

use super::{FileConfig, TabletProfile};

/// Which settings the command line fixed for this run; those are never written to the global
/// config.
#[derive(Debug, Clone, Copy, Default)]
pub struct CliOverrides {
    pub encoder: bool,
    pub fps: bool,
    pub bitrate: bool,
    pub width: bool,
    pub height: bool,
}

/// The virtual display a device's panel report led to.
#[derive(Debug, Clone, Copy)]
pub struct Panel {
    pub width: u32,
    pub height: u32,
    pub width_mm: u32,
    pub height_mm: u32,
}

/// Stream settings changed on a device; `None` where the device did not send one.
#[derive(Debug, Clone, Default)]
pub struct StreamPush {
    pub bitrate: Option<u32>,
    pub fps: Option<u32>,
    pub encoder: Option<String>,
}

/// The profile of the device known by `keys`.
fn profile_mut<'a>(cfg: &'a mut FileConfig, keys: &[String]) -> Option<&'a mut TabletProfile> {
    let key = keys.iter().find(|k| cfg.tablets.contains_key(*k))?;
    cfg.tablets.get_mut(key)
}

/// Remember the panel a device reported. The first slot's device (`global`) is also the
/// resolution the daemon starts with next time. Returns whether anything changed.
pub fn remember_panel(
    cfg: &mut FileConfig,
    keys: &[String],
    panel: Panel,
    global: bool,
    cli: CliOverrides,
) -> bool {
    let mut changed = false;
    if let Some(p) = profile_mut(cfg, keys) {
        let before = (p.width, p.height, p.width_mm, p.height_mm);
        (p.width, p.height) = (panel.width, panel.height);
        (p.width_mm, p.height_mm) = (panel.width_mm, panel.height_mm);
        changed = before != (p.width, p.height, p.width_mm, p.height_mm);
    }
    if global && !cli.width && cfg.width != panel.width {
        cfg.width = panel.width;
        changed = true;
    }
    if global && !cli.height && cfg.height != panel.height {
        cfg.height = panel.height;
        changed = true;
    }
    changed
}

/// Save stream settings changed on a device: in its own profile where that already pins the
/// setting, else (first slot only) in the global settings. Returns whether anything changed.
pub fn remember_push(
    cfg: &mut FileConfig,
    keys: &[String],
    push: &StreamPush,
    global: bool,
    cli: CliOverrides,
) -> bool {
    /// Put `new` where this setting lives.
    fn put<T: PartialEq + Clone>(
        pin: Option<&mut Option<T>>,
        global: Option<&mut T>,
        new: &T,
    ) -> bool {
        if let Some(pin @ Some(_)) = pin {
            return pin.replace(new.clone()).as_ref() != Some(new);
        }
        match global {
            Some(g) if g != new => {
                *g = new.clone();
                true
            }
            _ => false,
        }
    }
    let profile_key = keys.iter().find(|k| cfg.tablets.contains_key(*k));
    let mut pins = profile_key
        .and_then(|k| cfg.tablets.get(k))
        .cloned()
        .unwrap_or_default();
    let mut changed = false;
    if let Some(v) = push.bitrate {
        let g = (global && !cli.bitrate).then_some(&mut cfg.bitrate);
        changed |= put(Some(&mut pins.bitrate), g, &v);
    }
    if let Some(v) = push.fps {
        let g = (global && !cli.fps).then_some(&mut cfg.fps);
        changed |= put(Some(&mut pins.fps), g, &v);
    }
    if let Some(v) = &push.encoder {
        let g = (global && !cli.encoder).then_some(&mut cfg.encoder);
        changed |= put(Some(&mut pins.encoder), g, v);
    }
    if let Some(k) = profile_key {
        cfg.tablets.insert(k.clone(), pins);
    }
    changed
}

/// Whether `transport` is one of the link preferences the app has.
fn is_transport(transport: &str) -> bool {
    matches!(transport, "auto" | "usb" | "wifi")
}

/// The transport (`auto`, `usb`, `wifi`) in the report a device sends on every connect. It is the
/// device's own setting, not a new choice, so it replaces the device's preference only when it
/// differs from what the device said last time (the user changed it there, perhaps while not
/// connected). The first report counts as a choice only if it is not the default, `auto`.
pub fn report_transport(cfg: &mut FileConfig, keys: &[String], transport: &str) -> bool {
    if !is_transport(transport) {
        return false;
    }
    let Some(p) = profile_mut(cfg, keys) else {
        return false;
    };
    let seen = p.tablet_transport.replace(transport.to_string());
    match seen.as_deref() {
        Some(seen) if seen == transport => false,
        None if transport == "auto" => true,
        _ => {
            p.preferred_transport = Some(transport.to_string());
            true
        }
    }
}

/// The transport just picked on the device: it is now that device's preference.
pub fn choose_transport(cfg: &mut FileConfig, keys: &[String], transport: &str) -> bool {
    if !is_transport(transport) {
        return false;
    }
    let Some(p) = profile_mut(cfg, keys) else {
        return false;
    };
    let new = Some(transport.to_string());
    let changed = p.preferred_transport != new || p.tablet_transport != new;
    p.preferred_transport = new.clone();
    p.tablet_transport = new;
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Record 112: USB picked on the computer must survive the tablet's next connect, whose
    /// report still carries the tablet's own default, `auto`.
    #[test]
    fn the_computers_choice_survives_the_tablets_report() {
        let mut cfg = config();
        cfg.tablets.get_mut("HW").unwrap().preferred_transport = Some("usb".into());
        report_transport(&mut cfg, &keys(), "auto");
        report_transport(&mut cfg, &keys(), "auto");
        assert_eq!(
            cfg.tablets["HW"].preferred_transport.as_deref(),
            Some("usb")
        );
        assert_eq!(cfg.tablets["OTHER"].preferred_transport, None);
    }

    /// A setting changed on the tablet, even while it was not connected, arrives with the next
    /// report and wins, being the newer choice; the same report again does not.
    #[test]
    fn a_change_made_on_the_tablet_is_taken_once() {
        let mut cfg = config();
        let pref = |c: &FileConfig| c.tablets["HW"].preferred_transport.clone();
        report_transport(&mut cfg, &keys(), "auto");
        assert_eq!(pref(&cfg), None, "a default is not a choice");
        assert!(report_transport(&mut cfg, &keys(), "wifi"));
        assert_eq!(pref(&cfg).as_deref(), Some("wifi"));
        // Then USB is picked on the computer.
        cfg.tablets.get_mut("HW").unwrap().preferred_transport = Some("usb".into());
        assert!(!report_transport(&mut cfg, &keys(), "wifi"));
        assert_eq!(pref(&cfg).as_deref(), Some("usb"));
        // And back to auto on the tablet: a change there, so it wins.
        report_transport(&mut cfg, &keys(), "auto");
        assert_eq!(pref(&cfg).as_deref(), Some("auto"));
    }

    /// A tap on the tablet applies at once to that tablet only, and rubbish is ignored.
    #[test]
    fn a_choice_on_the_tablet_applies_to_that_tablet() {
        let mut cfg = config();
        assert!(choose_transport(&mut cfg, &keys(), "usb"));
        assert_eq!(
            cfg.tablets["HW"].preferred_transport.as_deref(),
            Some("usb")
        );
        assert_eq!(cfg.tablets["OTHER"].preferred_transport, None);
        assert!(!choose_transport(&mut cfg, &keys(), "usb"));
        assert!(!choose_transport(&mut cfg, &keys(), "carrier pigeon"));
        assert!(!report_transport(&mut cfg, &keys(), ""));
        // The next report repeats the choice and changes nothing.
        assert!(!report_transport(&mut cfg, &keys(), "usb"));
    }

    /// The first report of a tablet that was already set to something else is a choice.
    #[test]
    fn a_first_report_that_is_not_the_default_is_taken() {
        let mut cfg = config();
        report_transport(&mut cfg, &keys(), "usb");
        assert_eq!(
            cfg.tablets["HW"].preferred_transport.as_deref(),
            Some("usb")
        );
    }

    /// A tablet with a profile under its hardware serial that pins nothing but the frame rate, and
    /// a second tablet.
    fn config() -> FileConfig {
        let mut cfg: FileConfig = toml::from_str(
            "fps = 90\nbitrate = 20000\nwidth = 1472\nheight = 920\n\
             [tablets.HW]\nfps = 60\n[tablets.OTHER]\nwidth = 800\nheight = 600\n",
        )
        .unwrap();
        cfg.sanitize();
        cfg
    }

    fn keys() -> Vec<String> {
        vec!["HW".into(), "10.0.0.2:5555".into()]
    }

    const PANEL: Panel = Panel {
        width: 2560,
        height: 1600,
        width_mm: 280,
        height_mm: 175,
    };

    /// Over Wi-Fi the report lands in the hardware profile: no `ip:port` profile appears, and
    /// no other setting or device changes.
    #[test]
    fn a_panel_report_goes_to_the_devices_own_profile() {
        let mut cfg = config();
        let none = CliOverrides::default();
        assert!(remember_panel(&mut cfg, &keys(), PANEL, false, none));
        assert_eq!(cfg.tablets.len(), 2);
        let p = &cfg.tablets["HW"];
        assert_eq!(
            (p.width, p.height, p.width_mm, p.height_mm),
            (2560, 1600, 280, 175)
        );
        assert_eq!(p.fps, Some(60));
        assert_eq!((cfg.width, cfg.height, cfg.fps), (1472, 920, 90));
        assert_eq!(cfg.tablets["OTHER"].width, 800);
        assert!(
            !remember_panel(&mut cfg, &keys(), PANEL, false, none),
            "no news"
        );
    }

    /// The first slot's panel is the start-up resolution, unless the command line set one.
    #[test]
    fn the_first_slot_also_sets_the_start_up_resolution() {
        let mut cfg = config();
        let cli = CliOverrides {
            height: true,
            ..Default::default()
        };
        assert!(remember_panel(&mut cfg, &keys(), PANEL, true, cli));
        assert_eq!((cfg.width, cfg.height), (2560, 920));
    }

    /// A device without a profile (forgotten while still connected) is not saved again.
    #[test]
    fn a_device_without_a_profile_gets_none() {
        let mut cfg = config();
        let gone = vec!["GONE".to_string()];
        let none = CliOverrides::default();
        assert!(!remember_panel(&mut cfg, &gone, PANEL, false, none));
        assert!(!cfg.tablets.contains_key("GONE"));
    }

    /// A pinned setting stays the device's; an unpinned one is the global setting.
    #[test]
    fn pushed_settings_go_where_the_setting_lives() {
        let mut cfg = config();
        let push = StreamPush {
            bitrate: Some(30000),
            fps: Some(30),
            encoder: None,
        };
        let none = CliOverrides::default();
        assert!(remember_push(&mut cfg, &keys(), &push, true, none));
        assert_eq!(cfg.tablets["HW"].fps, Some(30));
        assert_eq!(cfg.fps, 90, "the global frame rate is not the pinned one");
        assert_eq!(cfg.bitrate, 30000);
        assert_eq!(cfg.tablets["HW"].bitrate, None);
        assert!(!remember_push(&mut cfg, &keys(), &push, true, none));
    }

    /// A second slot's device does not change the global settings, and neither does anything the
    /// command line fixed.
    #[test]
    fn other_slots_and_command_line_settings_leave_the_global_values() {
        let push = StreamPush {
            bitrate: Some(30000),
            fps: Some(30),
            encoder: Some("libx264".into()),
        };
        let mut cfg = config();
        remember_push(&mut cfg, &keys(), &push, false, CliOverrides::default());
        assert_eq!((cfg.bitrate, cfg.fps), (20000, 90));
        assert_eq!(cfg.encoder, "h264_nvenc");
        let cli = CliOverrides {
            bitrate: true,
            encoder: true,
            ..Default::default()
        };
        remember_push(&mut cfg, &keys(), &push, true, cli);
        assert_eq!(cfg.bitrate, 20000);
        assert_eq!(cfg.encoder, "h264_nvenc");
    }
}
