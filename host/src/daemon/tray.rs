//! System tray icon.
//!
//! The daemon starts with the desktop, which means it otherwise runs with
//! nothing to show for itself: no way to see whether a tablet is attached, and
//! no way to change what it is doing without opening the GUI or a terminal.
//!
//! This is a StatusNotifierItem over D-Bus. On a Wayland session that is the
//! only tray protocol there is — XEmbed is X11-only — so there is no fallback
//! to write, and a desktop without a StatusNotifierWatcher simply gets no icon.
//! That is not an error worth failing the daemon over.

use crate::config::{FileConfig, InputMode};
use ksni::menu::{MenuItem, RadioGroup, RadioItem, StandardItem, SubMenu};
use ksni::{Handle, Status, ToolTip, Tray, TrayMethods};
use tokio::sync::watch;
use tracing::{info, warn};

/// The emerald UScreen Pro icons, embedded as pixmaps. The tray deliberately names no theme icon:
/// an old `uscreen` icon left in the hicolor theme by a previous install would otherwise win over the
/// pixmap and show the retired logo. The pen variant carries the mode at a glance without a tooltip.
const PIXMAP_SCREEN: &[u8] = include_bytes!("../../../packaging/icons/uscreen-64.rgba");
/// Raw RGBA pixels (64 x 64) of the pen icon shown while slot 0 is in graphics tablet mode.
const PIXMAP_TABLET: &[u8] = include_bytes!("../../../packaging/icons/uscreen-pen-64.rgba");
/// Side length in pixels of the tray icon bitmaps.
const PIXMAP_SIDE: i32 = 64;

/// RGBA as ImageMagick wrote it → ARGB32 in network byte order, which is
/// what StatusNotifierItem expects.
fn pixmap(rgba: &[u8]) -> ksni::Icon {
    let mut data = Vec::with_capacity(rgba.len());
    for px in rgba.as_chunks::<4>().0 {
        data.extend_from_slice(&[px[3], px[0], px[1], px[2]]);
    }
    ksni::Icon {
        width: PIXMAP_SIDE,
        height: PIXMAP_SIDE,
        data,
    }
}

/// The Tauri settings app. The retired `uscreen-gui` must never be launched from here.
const GUI_BIN: &str = "uscreen-pro-gui";

/// What the tray shows as chosen: slot 0's live input mode and pen style (`tablet`, `mouse`, `auto`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayMode {
    pub mode: InputMode,
    pub style: String,
}

/// A choice made in the tray menu, sent to the daemon, which saves it (the connected tablet's own
/// setting when it has one, the global default otherwise).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayRequest {
    Mode(InputMode),
    PenStyle(String),
    /// Make the laptop's own screen the main screen (GNOME only).
    LaptopMain,
}

/// Apply a mode or pen style picked in the tray. `keys` are the profile keys of the connected
/// tablet (empty when none is connected): its own saved value changes when it has one, the global
/// default otherwise (exp 107). Returns whether there is anything to save; nothing else is touched.
pub fn apply_request(cfg: &mut FileConfig, keys: &[String], req: &TrayRequest) -> bool {
    let profile = keys.iter().find(|k| cfg.tablets.contains_key(*k));
    let who = profile.map_or("?", String::as_str);
    let own = profile.and_then(|k| cfg.tablets.get_mut(k));
    match req {
        TrayRequest::LaptopMain => false,
        TrayRequest::Mode(want) => match own.filter(|p| p.input_mode.is_some()) {
            Some(p) if p.input_mode == Some(*want) => false,
            Some(p) => {
                info!(
                    "Tray: tablet {} switched to {:?} (its own saved mode)",
                    who, want
                );
                p.input_mode = Some(*want);
                true
            }
            None => {
                let changed = cfg.set_global_mode(*want);
                if changed {
                    info!("Tray: default mode set to {:?}", want);
                }
                changed
            }
        },
        TrayRequest::PenStyle(style) => {
            let style = crate::config::clean_stylus_style(style);
            match own.filter(|p| p.stylus_style.is_some()) {
                Some(p) if p.stylus_style.as_deref() == Some(style.as_str()) => false,
                Some(p) => {
                    info!(
                        "Tray: tablet {} pen style set to {} (its own saved style)",
                        who, style
                    );
                    p.stylus_style = Some(style);
                    true
                }
                None if cfg.stylus_style == style => false,
                None => {
                    info!("Tray: default pen style set to {}", style);
                    cfg.stylus_style = style;
                    true
                }
            }
        }
    }
}

/// The three modes in the order the menu lists them.
const MODES: [(InputMode, &str); 3] = [
    (InputMode::Display, "Screen"),
    (InputMode::Touchpad, "Touchpad"),
    (InputMode::Stylus, "Graphics tablet"),
];

/// The three pen styles of graphics tablet mode, with the settings window's names for them.
const PEN_STYLES: [(&str, &str); 3] = [("tablet", "Pen"), ("mouse", "Mouse"), ("auto", "Dynamic")];

/// Short name of a mode, as the menu shows it.
fn mode_name(mode: InputMode) -> &'static str {
    MODES
        .iter()
        .find(|(m, _)| *m == mode)
        .map(|(_, n)| *n)
        .unwrap_or("Screen")
}

/// Short name of a pen style, as the menu shows it.
fn style_name(style: &str) -> &'static str {
    PEN_STYLES
        .iter()
        .find(|(s, _)| *s == style)
        .map(|(_, n)| *n)
        .unwrap_or("Mouse")
}

/// State behind the status-notifier tray icon: slot 0's mode and pen style, whether a tablet is connected, a newer release when one was found, and channels to the daemon.
struct UScreenTray {
    current: TrayMode,
    tablet_present: bool,
    /// Newer release, when the daily check found one.
    update: Option<String>,
    /// Asks the daemon to save a mode or pen style chosen in the menu.
    mode_request_tx: tokio::sync::mpsc::UnboundedSender<TrayRequest>,
    shutdown_tx: watch::Sender<bool>,
}

impl UScreenTray {
    /// The icon for the current mode (tablet or screen).
    fn current_pixmap(&self) -> ksni::Icon {
        pixmap(if self.current.mode == InputMode::Stylus {
            PIXMAP_TABLET
        } else {
            PIXMAP_SCREEN
        })
    }

    /// One short line: is a tablet connected. The chosen mode is the ticked radio item below it,
    /// so the line does not repeat it (exp 107 round 6: the old line ran to 45 characters).
    fn state_line(&self) -> String {
        if self.tablet_present {
            "Tablet connected".to_string()
        } else {
            "No tablet connected".to_string()
        }
    }

    /// The mode in a few words, for the tooltip: "Screen", or "Graphics tablet, Pen: Dynamic".
    fn mode_line(&self) -> String {
        if self.current.mode == InputMode::Stylus {
            format!(
                "{}, Pen: {}",
                mode_name(self.current.mode),
                style_name(&self.current.style)
            )
        } else {
            mode_name(self.current.mode).to_string()
        }
    }
}

impl Tray for UScreenTray {
    /// StatusNotifierItem id of the tray icon.
    fn id(&self) -> String {
        "uscreen-pro".into()
    }

    /// Title shown by the desktop for the tray icon.
    fn title(&self) -> String {
        "UScreen Pro".into()
    }

    /// Empty on purpose, so the desktop uses [`Self::icon_pixmap`] (see the pixmap constants).
    fn icon_name(&self) -> String {
        String::new()
    }

    /// The tray icon as pixel data, chosen by the current state.
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.current_pixmap()]
    }

    /// Always visible. Passive lets the desktop hide the icon, and an icon you
    /// have to go looking for defeats the point of adding one.
    fn status(&self) -> Status {
        Status::Active
    }

    /// Tooltip: the state line, plus the newer release when one was found.
    fn tool_tip(&self) -> ToolTip {
        let mut description = format!("{}\n{}", self.state_line(), self.mode_line());
        if let Some(v) = &self.update {
            description.push_str(&format!("\nUpdate available: {}", v));
        }
        ToolTip {
            icon_name: String::new(),
            icon_pixmap: vec![self.current_pixmap()],
            title: "UScreen Pro".into(),
            description,
        }
    }

    /// Left click opens the settings window, which is what a tray icon for a
    /// background service is normally expected to do.
    fn activate(&mut self, _x: i32, _y: i32) {
        open_settings();
    }

    /// The tray menu: a disabled state line, then the actions.
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut items: Vec<MenuItem<Self>> = vec![StandardItem {
            label: self.state_line(),
            enabled: false,
            ..Default::default()
        }
        .into()];
        if let Some(v) = &self.update {
            items.push(
                StandardItem {
                    label: format!("Update {} available", v),
                    icon_name: "system-software-update".into(),
                    activate: Box::new(|_: &mut Self| open_release_page()),
                    ..Default::default()
                }
                .into(),
            );
        }
        // Exp 107 round 6 (17 Dec 2026): three modes as radio items, in place of one long
        // "Graphics tablet mode (pen only, no second screen)" checkbox that could not show
        // Touchpad at all. Choosable with no tablet attached: the mode is a saved choice that
        // decides what the tablet does the moment it connects. The menu only asks; the daemon
        // saves the choice, the config watcher applies it, and the update task in `run` sets the
        // tick from slot 0's real mode, so the menu only ever shows a mode the daemon entered.
        items.push(MenuItem::Separator);
        items.push(
            RadioGroup {
                selected: MODES
                    .iter()
                    .position(|(m, _)| *m == self.current.mode)
                    .unwrap_or(0),
                select: Box::new(|t: &mut Self, i| {
                    if let Some((mode, _)) = MODES.get(i) {
                        let _ = t.mode_request_tx.send(TrayRequest::Mode(*mode));
                    }
                }),
                options: MODES
                    .iter()
                    .map(|(_, name)| RadioItem {
                        label: (*name).into(),
                        ..Default::default()
                    })
                    .collect(),
            }
            .into(),
        );
        // The pen's three styles belong to graphics tablet mode only, so the submenu shows only
        // there; its label carries the current style so it reads without opening it.
        let dynamic_ok = crate::config::options::dynamic_pen_available();
        items.push(
            SubMenu {
                label: format!("Pen: {}", style_name(&self.current.style)),
                visible: self.current.mode == InputMode::Stylus,
                submenu: vec![RadioGroup {
                    selected: PEN_STYLES
                        .iter()
                        .position(|(s, _)| *s == self.current.style)
                        .unwrap_or(1),
                    select: Box::new(|t: &mut Self, i| {
                        if let Some((style, _)) = PEN_STYLES.get(i) {
                            let _ = t
                                .mode_request_tx
                                .send(TrayRequest::PenStyle((*style).to_string()));
                        }
                    }),
                    options: PEN_STYLES
                        .iter()
                        .map(|(style, name)| RadioItem {
                            label: (*name).into(),
                            // Dynamic needs focus reporting, which only GNOME on Wayland has.
                            enabled: *style != "auto" || dynamic_ok,
                            ..Default::default()
                        })
                        .collect(),
                }
                .into()],
                ..Default::default()
            }
            .into(),
        );
        // Record 128: Super+P can leave the tablet as the main screen; this puts the top bar back on the laptop.
        if crate::desktop::gnome::display::active() {
            items.push(MenuItem::Separator);
            items.push(
                StandardItem {
                    label: "Make laptop the main screen".into(),
                    icon_name: "computer".into(),
                    activate: Box::new(|t: &mut Self| {
                        let _ = t.mode_request_tx.send(TrayRequest::LaptopMain);
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }
        items.extend([
            MenuItem::Separator,
            StandardItem {
                label: "Show Settings".into(),
                icon_name: "configure".into(),
                activate: Box::new(|_: &mut Self| open_settings()),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Stop Daemon (Quit)".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|t: &mut Self| {
                    info!("Quit requested from the tray");
                    let _ = t.shutdown_tx.send(true);
                }),
                ..Default::default()
            }
            .into(),
        ]);
        items
    }
}

/// Open the releases page in the default browser.
fn open_release_page() {
    match std::process::Command::new("xdg-open")
        .arg(crate::daemon::update::RELEASES_PAGE)
        .spawn()
    {
        Ok(_) => info!("Opened the release page"),
        Err(e) => warn!(
            "Could not open {}: {}",
            crate::daemon::update::RELEASES_PAGE,
            e
        ),
    }
}

// PLATFORM(systemd): starts the settings app outside uscreen.service's cgroup so `systemctl stop` does not kill it
/// Best effort: a missing GUI binary is worth a log line, not a crash in the
/// middle of a menu callback.
fn open_settings() {
    // A second window of the same app is never what a click on the tray means.
    let running = std::process::Command::new("pgrep")
        .args(["-x", GUI_BIN])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if running {
        // Ask the window manager to raise the existing window; harmless if wmctrl is absent.
        let _ = std::process::Command::new("wmctrl")
            .args(["-x", "-a", GUI_BIN])
            .status();
        info!("{} is already running; raised its window", GUI_BIN);
        return;
    }
    // Next to this binary first. Under systemd --user the PATH usually lacks
    // ~/.local/bin, where the installer puts both binaries, so a bare name would
    // fail for exactly the installs that start the daemon at login.
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(GUI_BIN)))
        .filter(|p| p.exists());
    let program = sibling.unwrap_or_else(|| std::path::PathBuf::from(GUI_BIN));
    // The window must outlive "Stop Daemon". A plain child of this process sits
    // in uscreen.service's cgroup, and `systemctl stop` (KillMode=control-group)
    // kills it along with the daemon, so stopping the daemon from inside the GUI
    // closed the GUI (RCA 58). Start it as its own transient unit instead.
    let unit = format!(
        "uscreen-pro-gui-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    );
    let mut sr = std::process::Command::new("systemd-run");
    sr.args(["--user", "--collect", "--quiet", "--unit", &unit]);
    for var in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_TYPE",
        "DBUS_SESSION_BUS_ADDRESS",
    ] {
        if std::env::var_os(var).is_some() {
            sr.arg(format!("--setenv={var}"));
        }
    }
    sr.arg(&program);
    match sr.status() {
        Ok(s) if s.success() => {
            info!("Opened settings from the tray (detached unit {})", unit);
            return;
        }
        other => warn!(
            "systemd-run could not detach {} ({:?}); starting it directly",
            GUI_BIN, other
        ),
    }
    match std::process::Command::new(&program).spawn() {
        Ok(_) => info!("Opened settings from the tray"),
        Err(e) => warn!("Could not launch {}: {}", GUI_BIN, e),
    }
}

// PLATFORM(dbus): StatusNotifierItem tray (ksni); GNOME shows it only with an AppIndicator extension
/// Publish the tray icon and keep it in step with the daemon.
///
/// Returns without an icon if no StatusNotifierWatcher answers — a desktop
/// with no tray is a perfectly ordinary thing to run on.
pub async fn run(
    mode_tx: watch::Sender<TrayMode>,
    mode_request_tx: tokio::sync::mpsc::UnboundedSender<TrayRequest>,
    mut tablet_rx: watch::Receiver<bool>,
    shutdown_tx: watch::Sender<bool>,
    mut update_rx: watch::Receiver<crate::daemon::update::Available>,
) {
    let mut mode_rx = mode_tx.subscribe();
    let mut shutdown_rx = shutdown_tx.subscribe();

    // The daemon starts with the session, usually before gnome-shell's
    // StatusNotifierWatcher (the AppIndicator extension) is on the bus. Giving
    // up on the first ServiceUnknown left the tray empty for the whole session,
    // so keep trying until a watcher answers.
    let mut delay = std::time::Duration::from_millis(500);
    let mut warned = false;
    let handle: Handle<UScreenTray> = loop {
        let tray = UScreenTray {
            current: mode_rx.borrow_and_update().clone(),
            tablet_present: *tablet_rx.borrow_and_update(),
            update: update_rx.borrow_and_update().clone(),
            mode_request_tx: mode_request_tx.clone(),
            shutdown_tx: shutdown_tx.clone(),
        };
        match tray.spawn().await {
            Ok(h) => {
                info!("Tray icon registered");
                break h;
            }
            Err(e) => {
                if !warned {
                    warned = true;
                    info!(
                        "No StatusNotifierWatcher yet ({}); retrying until one appears",
                        e
                    );
                }
                tokio::select! {
                    _ = tokio::time::sleep(delay) => {}
                    _ = shutdown_rx.changed() => return,
                }
                delay = (delay * 2).min(std::time::Duration::from_secs(5));
            }
        }
    };

    // Follow both signals for the lifetime of the daemon. The menu is rebuilt
    // from this state on every open, so an update here is all it takes for the
    // icon, the tooltip and the checkmark to agree with reality.
    loop {
        tokio::select! {
            r = mode_rx.changed() => {
                if r.is_err() { break; }
                let current = mode_rx.borrow().clone();
                handle.update(move |t: &mut UScreenTray| t.current = current).await;
            }
            r = tablet_rx.changed() => {
                if r.is_err() { break; }
                let present = *tablet_rx.borrow();
                handle.update(move |t: &mut UScreenTray| t.tablet_present = present).await;
            }
            r = update_rx.changed() => {
                if r.is_err() { break; }
                let v = update_rx.borrow().clone();
                handle.update(move |t: &mut UScreenTray| t.update = v).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every mode and pen style has a short name, and the names stay short enough for one line.
    #[test]
    fn menu_names_are_short() {
        for (m, n) in MODES {
            assert_eq!(mode_name(m), n);
            assert!(n.len() <= 16, "{n} is too long for the tray");
        }
        for (s, n) in PEN_STYLES {
            assert_eq!(style_name(s), n);
        }
        assert_eq!(style_name("bogus"), "Mouse");
    }

    /// A config with global stream settings, a Wi-Fi address and two device profiles.
    fn two_devices() -> FileConfig {
        let mut cfg: FileConfig = toml::from_str(
            "fps = 60\nwidth = 1472\nheight = 920\nwifi_address = \"10.0.0.2:5555\"\n\
             [tablets.TAB]\nfps = 90\nwidth = 2560\nheight = 1600\n\
             [tablets.PHONE]\nfps = 30\ninput_mode = \"touchpad\"\nstylus_style = \"tablet\"\n",
        )
        .unwrap();
        cfg.sanitize();
        cfg
    }

    /// The settings that differ between two configs, as the save log would name them.
    fn changed(before: &FileConfig, after: &FileConfig) -> Vec<String> {
        crate::config::describe_changes(
            &toml::to_string_pretty(before).unwrap(),
            &toml::to_string_pretty(after).unwrap(),
        )
    }

    /// Records 110 and 112: a tray switch changes the mode and nothing else.
    #[test]
    fn a_tray_mode_switch_changes_only_the_mode() {
        let before = two_devices();
        let mut after = before.clone();
        let keys = vec!["TAB".to_string()];
        let req = TrayRequest::Mode(InputMode::Stylus);
        assert!(apply_request(&mut after, &keys, &req));
        assert_eq!(
            changed(&before, &after),
            vec![
                "input_mode = \"stylus\" (was \"display\")",
                "pen_only = true (was false)"
            ]
        );
        assert!(!apply_request(&mut after, &keys, &req), "already so");
    }

    /// A tablet with its own saved mode and pen style has those changed, not the global ones,
    /// whichever of its keys (hardware serial, then adb serial) holds the profile.
    #[test]
    fn a_device_with_its_own_mode_has_that_changed() {
        let before = two_devices();
        let mut after = before.clone();
        let keys = vec!["PHONE".to_string(), "10.0.0.3:5555".to_string()];
        assert!(apply_request(
            &mut after,
            &keys,
            &TrayRequest::Mode(InputMode::Display)
        ));
        assert_eq!(
            changed(&before, &after),
            vec!["tablets.PHONE.input_mode = \"display\" (was \"touchpad\")"]
        );
        let before = after.clone();
        assert!(apply_request(
            &mut after,
            &keys,
            &TrayRequest::PenStyle("mouse".into())
        ));
        assert_eq!(
            changed(&before, &after),
            vec!["tablets.PHONE.stylus_style = \"mouse\" (was \"tablet\")"]
        );
    }

    /// With no tablet connected the global default changes.
    #[test]
    fn with_no_tablet_the_default_changes() {
        let mut cfg = two_devices();
        assert!(apply_request(
            &mut cfg,
            &[],
            &TrayRequest::PenStyle("tablet".into())
        ));
        assert_eq!(cfg.stylus_style, "tablet");
        assert!(!apply_request(&mut cfg, &[], &TrayRequest::LaptopMain));
    }
}
