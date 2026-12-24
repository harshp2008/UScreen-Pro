//! Command-line interface of the `uscreen` binary: global stream overrides plus the subcommands
//! (`start`, `stop`, `status`, `doctor`, ...). Flags override `config.toml` for one run only.

pub mod commands;
pub mod doctor;
pub mod tune;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// Command-line argument specifications for the UScreen host service.
#[derive(Parser)]
#[command(
    name = "uscreen",
    version = env!("GIT_VERSION_STRING"),
    about = "USB second-screen server for Linux"
)]
/// Parsed command line: an optional subcommand, and the options for running the daemon (display, EDID file, helper path, encoder, fps, bitrate, size). Options override `config.toml`.
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Option<Commands>,

    #[arg(long = "display")]
    pub(crate) display: Option<String>,

    /// Explicit EDID override. By default an EDID is generated at runtime
    /// for the configured (or tablet-reported) resolution.
    #[arg(long = "edid")]
    pub(crate) edid: Option<PathBuf>,

    #[arg(long = "helper", default_value = "host/evdi/evdi_helper")]
    pub(crate) helper: PathBuf,

    #[arg(long = "auto-vdisplay", default_value_t = true)]
    pub(crate) auto_vdisplay: bool,

    /// Defaults come from ~/.config/uscreen/config.toml; CLI flags override.
    #[arg(long = "encoder")]
    pub(crate) encoder: Option<String>,

    #[arg(long = "fps")]
    pub(crate) fps: Option<u32>,

    #[arg(long = "bitrate")]
    pub(crate) bitrate: Option<u32>,

    #[arg(long = "width")]
    pub(crate) width: Option<u32>,

    #[arg(long = "height")]
    pub(crate) height: Option<u32>,

    #[arg(long = "quality")]
    pub(crate) quality: Option<u32>,

    /// Integer downscale for the stream only; the desktop keeps its native mode.
    #[arg(long = "stream-scale")]
    pub(crate) stream_scale: Option<u32>,

    /// Drive the laptop's own screen with the pen instead of streaming a second
    /// display to the tablet.
    #[arg(long = "pen-only")]
    pub(crate) pen_only: bool,

    #[arg(long = "video-port")]
    pub(crate) video_port: Option<u16>,

    #[arg(long = "input-port")]
    pub(crate) input_port: Option<u16>,

    /// Force 60 FPS stream on performance power profile.
    #[arg(long = "max-performance")]
    pub(crate) max_performance: bool,
}

/// `uscreen display ...`
#[derive(Subcommand)]
pub(crate) enum DisplayAction {
    /// Make the laptop's own screen the main screen again (top bar and dock), switching it on if it is off
    ResetPrimary {
        /// Only when a UScreen screen is the main or the only one (the service's stop hook uses this)
        #[arg(long)]
        if_tablet: bool,
    },
}

/// Daemon operational subcommands.
#[derive(Subcommand)]
pub(crate) enum Commands {
    /// Start the uscreen daemon
    Start {
        #[arg(long = "daemon", short = 'd')]
        daemonize: bool,
    },
    /// Stop the uscreen daemon
    Stop,
    /// Show daemon status
    Status,
    /// List available displays
    ListDisplays,
    /// Desktop layout actions (GNOME)
    Display {
        #[command(subcommand)]
        action: DisplayAction,
    },
    /// Set the tablet up to connect over Wi-Fi, so the cable becomes optional
    Wifi {
        /// Forget the remembered address and stop reconnecting
        #[arg(long = "off")]
        off: bool,
    },
    /// Pause a device's display and capture session for surgical update
    PauseDevice { serial: String },
    /// Resume a device's display and capture session after surgical update
    ResumeDevice { serial: String },
    /// Check that an encoder can encode a test frame, without starting the daemon
    CheckEncoder {
        encoder: String,
        /// Render node to check; an explicit empty value selects a device automatically
        #[arg(long)]
        vaapi_device: Option<String>,
        /// Check 10-bit (HEVC Main10) encoding instead, as the stream uses it with 10-bit on
        #[arg(long)]
        ten_bit: bool,
    },
    /// Try encoders, quality and bitrate ceilings on the connected tablet and pick the setting with
    /// the least lag that still holds the frame rate (the tablet blanks briefly at each change)
    Tune {
        /// Tablet to tune; the connected one with a saved profile when omitted
        #[arg(long)]
        serial: Option<String>,
        /// Seconds to measure each setting
        #[arg(long, default_value_t = 8)]
        secs: u64,
        /// Keep the winner (otherwise the original settings are put back and the winner is printed)
        #[arg(long)]
        apply: bool,
        /// Also try software x264 (heavy on the CPU)
        #[arg(long)]
        software: bool,
        /// Do not show the moving mpv test picture
        #[arg(long)]
        no_content: bool,
        /// Monitor connector of the tablet's screen, for the test picture
        #[arg(long, default_value = "DVI-I-1")]
        screen: String,
    },
    /// Diagnose the whole setup and report what is wrong
    Doctor {
        /// Instead: sweep a synthetic mouse across both screens for a few
        /// seconds and report the frame-path latency percentiles
        #[arg(long)]
        latency: bool,
        /// Length of the --latency run in seconds
        #[arg(long, default_value_t = 10)]
        secs: u64,
        /// With --latency: one small mouse step every 100 ms (isolated screen
        /// updates) instead of continuous motion
        #[arg(long)]
        sparse: bool,
    },
    /// Print the udev rules for a physical drawing tablet: pen access without root and, with
    /// `--hide`, the rule that hides it from the desktop (`LIBINPUT_IGNORE_DEVICE`). Nothing is
    /// installed; the output says where each file goes.
    TabletRules {
        /// Vendor id in hex (e.g. 28bd); the first pen tablet found when omitted
        #[arg(long)]
        vid: Option<String>,
        /// Product id in hex (e.g. 0931)
        #[arg(long)]
        pid: Option<String>,
        /// Also print the hide rule
        #[arg(long)]
        hide: bool,
    },
    /// Flip the pen between pressure-tablet and mouse routing for the focused app (the same as
    /// Ctrl+Alt+P with the GNOME extension); bind this to a key on desktops without the extension
    ToggleTablet,
    /// Write the pen recorder (the last few thousand pen samples and what the router did with
    /// them) to ~/.local/share/uscreen/pen_dump.txt; run it right after the pen misbehaves
    DebugDump,
    /// Clear the compositor-safety record so the virtual display may be created
    /// again after a safe-mode start (restart the daemon afterwards)
    ResetGuard,
}
