//! Persistent configuration (`~/.config/uscreen/config.toml`) shared with the host daemon.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// A fade curve saved by the user: a CSS-style cubic Bezier through (0,0) and (1,1).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct CurvePreset {
    pub name: String,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

/// Per-device section (`[tablets.<serial>]`) of config.toml; mirrors the host's `TabletProfile`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct TabletProfile {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nickname: Option<String>,
    pub width: u32,
    pub height: u32,
    pub width_mm: u32,
    pub height_mm: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    /// Highest refresh rate the tablet's panel reports (Hz), written by the daemon; the frame rate is capped at it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_refresh_hz: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bitrate: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_scale: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interface_scale: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ten_bit: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wifi_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_alive: Option<bool>,
    /// Minutes `keep_alive` lasts, 0 for no limit (record 134).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_alive_minutes: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_display_in_background: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked_apps: Option<Vec<String>>,
    /// Input mode of this device (`display`, `touchpad`, `stylus`); unset inherits the global one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_mode: Option<String>,
    /// Per-device overrides of the global power, input and tablet-app settings of the same name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub immersive_mode: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_stats: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touch_input: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touch_on_lock_screen: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_display_alive_when_locked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_connected_in_background: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blank_pen_only: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orientation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_saver_on_disconnect: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_saver_lock: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idle_dim_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idle_dim_timeout_secs: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dim_curve: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undim_curve: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dim_duration_ms: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undim_duration_ms: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touchpad_haptics: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touchpad_haptic_strength: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touchpad_click_sound: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touchpad_style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touchpad_middle_button: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touchpad_classic_tap: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_gestures: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touchpad_sensitivity: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right_click_method: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touchpad_shape: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stylus_style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stylus_button_primary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stylus_button_secondary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secure_port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred_transport: Option<String>,
    /// `Some(false)` when the user skipped wireless setup; `None` (older profiles) counts as configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wireless_configured: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_level: Option<u32>,
    #[serde(flatten)]
    pub extra: toml::value::Table,
}

/// The GUI's view of config.toml: global stream settings plus the per-device profiles. Unknown keys are tolerated so host-side additions never break the GUI.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    pub encoder: String,
    pub fps: u32,
    pub bitrate: u32,
    pub width: u32,
    pub height: u32,
    pub quality: u32,
    pub stream_scale: u32,
    pub pen_only: bool,
    pub position: String,
    /// Interface scale of the virtual display in percent, 0 for automatic.
    pub interface_scale: u32,
    pub ten_bit: bool,
    pub require_token: bool,
    pub check_updates: bool,
    pub max_tablets: u32,
    pub wifi_address: String,
    pub vaapi_device: String,
    pub pointer_handoff: bool,
    pub auto_resolution: bool,
    pub video_port: u16,
    pub input_port: u16,
    pub auto_open_app: String,
    pub max_performance_mode: bool,
    pub hevc_low_latency_tuning: bool,
    #[serde(default)]
    pub software_cursor: bool,
    pub keep_alive: bool,
    /// Minutes `keep_alive` lasts after an unplug, 0 for no limit (record 134).
    pub keep_alive_minutes: u32,
    /// Keep the tablet's screen while its app is in the background (record 134). The struct's
    /// default (true) fills it in for a config written before it existed.
    pub keep_display_in_background: bool,
    #[serde(default)]
    pub locked_apps: Vec<String>,
    pub allow_legacy_fallback: bool,
    pub auto_enable_wifi_adb: bool,
    /// Global default input mode: `display`, `touchpad` or `stylus`. Empty in files from before the
    /// enum; `load()` fills it from the legacy `pen_only` / `touchpad_mode` flags.
    pub input_mode: String,
    /// Global defaults of the power, input and tablet-app settings; a device may override each one.
    pub immersive_mode: bool,
    pub show_stats: bool,
    pub touch_input: bool,
    pub touch_on_lock_screen: bool,
    pub keep_display_alive_when_locked: bool,
    pub keep_connected_in_background: bool,
    pub blank_pen_only: bool,
    pub orientation: String,
    pub theme_mode: String,
    pub battery_saver_on_disconnect: bool,
    pub battery_saver_lock: bool,
    pub idle_dim_enabled: bool,
    pub idle_dim_timeout_secs: u32,
    pub dim_curve: String,
    pub undim_curve: String,
    pub dim_duration_ms: u32,
    pub undim_duration_ms: u32,
    /// Vibration on touchpad clicks.
    pub touchpad_haptics: bool,
    /// Strength of that vibration: `light`, `medium` or `strong`.
    pub touchpad_haptic_strength: String,
    /// A short click sound on the tablet for touchpad clicks.
    pub touchpad_click_sound: bool,
    /// `clickpad` (tap anywhere) or `classic` (a pad that moves the pointer plus real buttons).
    pub touchpad_style: String,
    /// Classic style: a middle button.
    pub touchpad_middle_button: bool,
    /// Classic style: tapping the pad clicks.
    pub touchpad_classic_tap: bool,
    /// Use native gestures (Wayland / libinput): the tablet's fingers are replayed on a virtual touchpad.
    pub native_gestures: bool,
    /// Touchpad sensitivity in percent (50-200).
    pub touchpad_sensitivity: u32,
    /// `bottom_right_zone` or `two_finger_tap`.
    pub right_click_method: String,
    /// `full_screen`, `standard_rectangle` or `wide_rectangle`.
    pub touchpad_shape: String,
    /// What the pen does in Stylus mode: `mouse` or `tablet`.
    pub stylus_style: String,
    /// First pen side button in `mouse` style: `right`, `middle` or `none`.
    pub stylus_button_primary: String,
    /// Second pen side button in `mouse` style.
    pub stylus_button_secondary: String,
    /// Apps that get the pressure-sensitive pen under `auto`; the daemon owns the default list.
    pub stylus_art_apps: Vec<String>,
    /// Read a plugged-in drawing tablet (XP-Pen, Wacom, ...) through the daemon.
    pub physical_tablet_support: bool,
    /// `vendor:product` hex of the tablet to use; empty = first pen found.
    pub physical_tablet_device: String,
    /// Grab the physical tablet exclusively so the desktop does not also see it.
    pub physical_tablet_grab: bool,
    /// Fade curves saved in the curve editor (usable as `preset:<name>`).
    pub curve_presets: Vec<CurvePreset>,
    pub version: String,
    #[serde(default, alias = "devices")]
    pub tablets: HashMap<String, TabletProfile>,
    #[serde(flatten)]
    pub extra: toml::value::Table,
}

impl Default for AppConfig {
    /// Defaults of the desktop app's copy of the config: `h264_nvenc`, 60 fps, 20000 kbit/s.
    fn default() -> Self {
        Self {
            encoder: "h264_nvenc".into(),
            fps: 60,
            bitrate: 20000,
            width: 2960,
            height: 1848,
            quality: 18,
            stream_scale: 1,
            pen_only: false,
            position: "right".into(),
            interface_scale: 0,
            ten_bit: false,
            require_token: true,
            check_updates: true,
            max_tablets: 1,
            wifi_address: String::new(),
            vaapi_device: String::new(),
            pointer_handoff: true,
            auto_resolution: true,
            video_port: 8890,
            input_port: 8891,
            auto_open_app: "never".into(),
            max_performance_mode: false,
            hevc_low_latency_tuning: true,
            software_cursor: false,
            keep_alive: false,
            keep_alive_minutes: 0,
            keep_display_in_background: true,
            locked_apps: Vec::new(),
            allow_legacy_fallback: false,
            auto_enable_wifi_adb: true,
            input_mode: "display".into(),
            immersive_mode: false,
            show_stats: false,
            touch_input: true,
            touch_on_lock_screen: false,
            keep_display_alive_when_locked: true,
            keep_connected_in_background: false,
            blank_pen_only: true,
            orientation: "auto".into(),
            theme_mode: "system".into(),
            battery_saver_on_disconnect: false,
            battery_saver_lock: false,
            idle_dim_enabled: false,
            idle_dim_timeout_secs: 60,
            dim_curve: "ease_out".into(),
            undim_curve: "ease_in".into(),
            dim_duration_ms: 3000,
            undim_duration_ms: 500,
            touchpad_haptics: true,
            touchpad_haptic_strength: "medium".into(),
            touchpad_click_sound: false,
            touchpad_style: "clickpad".into(),
            touchpad_middle_button: false,
            touchpad_classic_tap: false,
            native_gestures: true,
            touchpad_sensitivity: 100,
            right_click_method: "bottom_right_zone".into(),
            touchpad_shape: "full_screen".into(),
            stylus_style: "auto".into(),
            stylus_button_primary: "right".into(),
            stylus_button_secondary: "middle".into(),
            stylus_art_apps: [
                "krita",
                "gimp",
                "inkscape",
                "blender",
                "xournalpp",
                "rnote",
                "mypaint",
                "aseprite",
                "pinta",
                "darktable",
                "freecad",
                "onlyoffice",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            physical_tablet_support: false,
            physical_tablet_device: String::new(),
            physical_tablet_grab: true,
            curve_presets: Vec::new(),
            version: env!("GIT_VERSION_STRING").to_string(),
            tablets: HashMap::new(),
            extra: toml::value::Table::new(),
        }
    }
}

// PLATFORM(linux): $HOME; the config lives in ~/.config/uscreen
/// The user's home directory (`$HOME`), or an empty path if unset.
pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// Same file the host daemon reads: `~/.config/uscreen/config.toml`.
pub fn config_path() -> PathBuf {
    home_dir().join(".config/uscreen/config.toml")
}

/// Read the config, falling back to defaults when missing or unparsable.
pub async fn load() -> AppConfig {
    let mut cfg: AppConfig = match tokio::fs::read_to_string(config_path()).await {
        Ok(content) => toml::from_str(&content).unwrap_or_default(),
        Err(_) => AppConfig::default(),
    };
    migrate_input_mode(&mut cfg);
    cfg
}

/// Fill `input_mode` from the two booleans it replaced (`pen_only`, and `touchpad_mode` kept in the
/// unknown-keys table), the same one-time migration the daemon does.
fn migrate_input_mode(cfg: &mut AppConfig) {
    let legacy_touchpad = |extra: &mut toml::value::Table| {
        extra
            .remove("touchpad_mode")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    };
    let global_touchpad = legacy_touchpad(&mut cfg.extra);
    if !matches!(cfg.input_mode.as_str(), "display" | "touchpad" | "stylus") {
        cfg.input_mode = if global_touchpad {
            "touchpad"
        } else if cfg.pen_only {
            "stylus"
        } else {
            "display"
        }
        .into();
    }
    cfg.pen_only = cfg.input_mode == "stylus";
    for p in cfg.tablets.values_mut() {
        if legacy_touchpad(&mut p.extra) && p.input_mode.is_none() {
            p.input_mode = Some("touchpad".into());
        }
    }
}

/// The lock the daemon takes too: hold it from a load to the `store` of what was loaded, so
/// neither side reverts the other's change. Released when dropped.
pub fn lock() -> Result<std::fs::File, String> {
    lock_at(&config_path())
}

/// [`lock`] for the config at `path`.
fn lock_at(path: &std::path::Path) -> Result<std::fs::File, String> {
    let fail = |e: std::io::Error| format!("Failed to lock the config file: {e}");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(fail)?;
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path.with_extension("toml.lock"))
        .map_err(fail)?;
    // SAFETY: flock on a descriptor that `file` keeps open.
    if unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&file), libc::LOCK_EX) } != 0 {
        return Err(fail(std::io::Error::last_os_error()));
    }
    Ok(file)
}

/// Serialise and write the config. The caller holds [`lock`].
pub async fn store(config: &AppConfig) -> Result<(), String> {
    store_at(&config_path(), config)
}

/// Write `config` beside `path` and rename it over, unless the file there cannot be read or
/// parsed: `load` gives defaults then, and saving them would reset every setting.
fn store_at(path: &std::path::Path, config: &AppConfig) -> Result<(), String> {
    match std::fs::read_to_string(path) {
        Ok(old) => {
            toml::from_str::<AppConfig>(&old).map_err(|e| {
                format!(
                    "{} is not valid, so it was left as it is (fix or delete it): {}",
                    path.display(),
                    e.message()
                )
            })?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Cannot read {}: {e}", path.display())),
    }
    let text =
        toml::to_string_pretty(config).map_err(|e| format!("Failed to serialize config: {e}"))?;
    let tmp = path.with_extension(format!("toml.{}.tmp", std::process::id()));
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|e| format!("Failed to write config: {e}"))
}

/// Tauri command: current config for the settings views.
#[tauri::command]
pub async fn get_config() -> Result<AppConfig, String> {
    Ok(load().await)
}

/// Settings that change the arguments of ffmpeg or evdi_helper.
fn stream_args_differ(a: &AppConfig, b: &AppConfig) -> bool {
    (
        &a.encoder,
        a.fps,
        a.bitrate,
        a.quality,
        a.stream_scale,
        a.ten_bit,
        a.width,
        a.height,
        a.hevc_low_latency_tuning,
        a.software_cursor,
    ) != (
        &b.encoder,
        b.fps,
        b.bitrate,
        b.quality,
        b.stream_scale,
        b.ten_bit,
        b.width,
        b.height,
        b.hevc_low_latency_tuning,
        b.software_cursor,
    )
}

/// Whether the stream-affecting settings of `b` differ from `a`; a missing `a` counts as different.
fn profile_args_differ(a: Option<&TabletProfile>, b: &TabletProfile) -> bool {
    let key = |p: &TabletProfile| {
        (
            p.encoder.clone(),
            p.fps,
            p.bitrate,
            p.quality,
            p.stream_scale,
            p.ten_bit,
            p.width,
            p.height,
            p.width_mm,
            p.height_mm,
        )
    };
    a.map(key) != Some(key(b))
}

/// Profile keys that describe the device itself; a change to a global value never clears these.
const DEVICE_OWN_KEYS: &[&str] = &[
    "label",
    "nickname",
    "width",
    "height",
    "width_mm",
    "height_mm",
    "wifi_address",
    "preferred_transport",
    "wireless_configured",
    "app_version",
    "secure_port",
    "api_level",
    "touchpad_mode",
];

/// What a save of the global settings writes, "last change wins":
/// * the device profiles on disk are kept as they are (the tablet app may have changed them since
///   this window loaded its copy; a global save must not overwrite that), and
/// * every global setting that changed has its per-device override cleared, so the change reaches
///   every device (a tablet pins a value to itself only by changing it afterwards).
fn apply_global_change(previous: &AppConfig, mut config: AppConfig) -> Result<AppConfig, String> {
    config.tablets = previous.tablets.clone();
    let (Ok(serde_json::Value::Object(old)), Ok(serde_json::Value::Object(new))) = (
        serde_json::to_value(previous),
        serde_json::to_value(&config),
    ) else {
        return Ok(config);
    };
    let changed: Vec<&String> = new
        .iter()
        .filter(|(k, v)| k.as_str() != "tablets" && old.get(*k) != Some(*v))
        .map(|(k, _)| k)
        .filter(|k| !DEVICE_OWN_KEYS.contains(&k.as_str()))
        .collect();
    if changed.is_empty() {
        return Ok(config);
    }
    let mut tablets = serde_json::to_value(&config.tablets).map_err(|e| e.to_string())?;
    if let Some(map) = tablets.as_object_mut() {
        for profile in map.values_mut() {
            if let Some(fields) = profile.as_object_mut() {
                for k in &changed {
                    fields.remove(k.as_str());
                }
            }
        }
    }
    config.tablets = serde_json::from_value(tablets).map_err(|e| e.to_string())?;
    Ok(config)
}

/// Tauri command: persist global settings and, if any of them changes the pipeline arguments, restart the affected pipelines.
#[tauri::command]
pub async fn save_config(app: tauri::AppHandle, config: AppConfig) -> Result<(), String> {
    let guard = lock()?;
    let previous = load().await;
    let config = apply_global_change(&previous, config)?;
    store(&config).await?;
    drop(guard);
    // Placebo-settings fix: the daemon only read config.toml on tablet connect, so a save has
    // to tell it to respawn the pipelines of every device using the global values.
    if stream_args_differ(&previous, &config) {
        crate::daemon::restart_pipeline(&app, None).await?;
    }
    Ok(())
}

/// Keys only the daemon writes: the window's copy of them may be old, so the file's stay.
fn keep_daemon_keys(on_disk: &TabletProfile, edited: &mut TabletProfile) {
    edited.max_refresh_hz = on_disk.max_refresh_hz;
    edited.secure_port = on_disk.secure_port;
    edited.api_level = on_disk.api_level;
    for key in ["tablet_transport", "legacy_warning_shown"] {
        match on_disk.extra.get(key) {
            Some(value) => edited.extra.insert(key.into(), value.clone()),
            None => edited.extra.remove(key),
        };
    }
}

/// Tauri command: persist one device's profile and restart only that device's pipeline if its stream arguments changed.
#[tauri::command]
pub async fn save_device_profile(
    app: tauri::AppHandle,
    serial: String,
    profile: TabletProfile,
) -> Result<(), String> {
    let guard = lock()?;
    let mut cfg = load().await;
    let mut profile = profile;
    if let Some(on_disk) = cfg.tablets.get(&serial) {
        keep_daemon_keys(on_disk, &mut profile);
    }
    let changed = profile_args_differ(cfg.tablets.get(&serial), &profile);
    cfg.tablets.insert(serial.clone(), profile);
    store(&cfg).await?;
    drop(guard);
    if changed {
        crate::daemon::restart_pipeline(&app, Some(&serial)).await?;
    }
    Ok(())
}

/// Tauri command: store the user's saved fade curves right away (they are shared by every device page, which saves only its own profile).
#[tauri::command]
pub async fn save_curve_presets(presets: Vec<CurvePreset>) -> Result<(), String> {
    let _guard = lock()?;
    let mut cfg = load().await;
    cfg.curve_presets = presets;
    store(&cfg).await
}

/// Tests for last-change-wins between global and per-device settings.
#[cfg(test)]
mod last_change_wins_tests {
    use super::*;

    /// A default profile changed by `f`.
    fn profile(f: impl FnOnce(&mut TabletProfile)) -> TabletProfile {
        let mut p = TabletProfile::default();
        f(&mut p);
        p
    }

    /// Changing a global setting clears that pin on every device and keeps the other pins.
    #[test]
    fn a_global_change_clears_that_pin_on_every_device_and_keeps_the_rest() {
        let mut previous = AppConfig::default();
        previous.tablets.insert(
            "A".into(),
            profile(|p| {
                p.label = "Tab".into();
                p.show_stats = Some(true);
                p.fps = Some(60);
            }),
        );
        let mut edited = previous.clone();
        edited.show_stats = !previous.show_stats;
        let out = apply_global_change(&previous, edited).unwrap();
        let p = &out.tablets["A"];
        assert_eq!(
            p.show_stats, None,
            "the changed setting follows the global value again"
        );
        assert_eq!(p.fps, Some(60), "untouched pins stay");
        assert_eq!(p.label, "Tab", "device identity is never cleared");
    }

    /// Applying a device page writes the user's choices but not the window's old copy of what
    /// the daemon records.
    #[test]
    fn applying_a_device_page_keeps_what_the_daemon_recorded() {
        let on_disk = profile(|p| {
            p.max_refresh_hz = Some(90);
            p.extra.insert(
                "tablet_transport".into(),
                toml::Value::String("auto".into()),
            );
        });
        let mut edited = profile(|p| {
            p.preferred_transport = Some("usb".into());
            p.extra.insert(
                "tablet_transport".into(),
                toml::Value::String("wifi".into()),
            );
        });
        keep_daemon_keys(&on_disk, &mut edited);
        assert_eq!(edited.preferred_transport.as_deref(), Some("usb"));
        assert_eq!(edited.max_refresh_hz, Some(90));
        assert_eq!(edited.extra, on_disk.extra);
    }

    /// A file with a typo is left as it is instead of being replaced by defaults, and a good one
    /// is replaced whole.
    #[test]
    fn an_unparsable_file_is_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("uscreen-gui-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let broken = "fps = 90\nwifi_address = \"10.0.0.2:5555\n";
        std::fs::write(&path, broken).unwrap();
        let _guard = lock_at(&path).unwrap();
        assert!(store_at(&path, &AppConfig::default()).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
        std::fs::write(&path, "fps = 90\n").unwrap();
        store_at(&path, &AppConfig::default()).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("fps = 60"));
    }

    /// A global save keeps the device profiles that are on disk, not the window's stale copy.
    #[test]
    fn a_global_save_keeps_the_profiles_on_disk_not_the_windows_stale_copy() {
        let mut previous = AppConfig::default();
        previous.tablets.insert(
            "A".into(),
            profile(|p| {
                p.extra
                    .insert("pen_menu".into(), toml::Value::Boolean(false));
            }),
        );
        let mut stale = AppConfig::default();
        stale.tablets.insert("A".into(), profile(|_| {}));
        let out = apply_global_change(&previous, stale).unwrap();
        assert_eq!(
            out.tablets["A"].extra.get("pen_menu"),
            Some(&toml::Value::Boolean(false))
        );
    }
}

/// Tests for the keep-alive keys of record 134.
#[cfg(test)]
mod keep_alive_tests {
    use super::*;

    /// A config written before the keys existed reads as before: keep-alive with no limit, and
    /// the screen kept while the app is in the background.
    #[test]
    fn an_old_config_reads_as_before() {
        let cfg: AppConfig = toml::from_str("keep_alive = true\n").unwrap();
        assert!(cfg.keep_alive);
        assert_eq!(cfg.keep_alive_minutes, 0);
        assert!(cfg.keep_display_in_background);
    }

    /// The keys survive a save and load, globally and per device; an unset device key is not
    /// written, so it keeps following the global value.
    #[test]
    fn the_keys_round_trip() {
        let mut cfg = AppConfig {
            keep_alive: true,
            keep_alive_minutes: 15,
            keep_display_in_background: false,
            ..AppConfig::default()
        };
        cfg.tablets.insert(
            "A".into(),
            TabletProfile {
                keep_alive_minutes: Some(0),
                ..TabletProfile::default()
            },
        );
        let text = toml::to_string(&cfg).unwrap();
        assert!(!text.contains("[tablets.A]\nkeep_display_in_background"));
        let back: AppConfig = toml::from_str(&text).unwrap();
        assert_eq!(back.keep_alive_minutes, 15);
        assert!(!back.keep_display_in_background);
        assert_eq!(back.tablets["A"].keep_alive_minutes, Some(0));
        assert_eq!(back.tablets["A"].keep_display_in_background, None);
    }
}
