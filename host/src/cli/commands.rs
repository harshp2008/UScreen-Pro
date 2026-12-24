//! One-shot subcommands that talk to an already-running daemon (`stop`, `status`) or inspect the
//! system (`list-displays`).

use anyhow::Result;
use tracing::info;

use crate::config::handler::{get_pid_path, other_daemons};
use crate::desktop::gnome::primary::{self, Leaving, Outcome};

/// Send SIGTERM to any running uscreen daemon process owned by the current user.
pub(crate) async fn stop_daemon() -> Result<()> {
    let pid_path = get_pid_path();

    if pid_path.exists() {
        let pid_str = std::fs::read_to_string(&pid_path)?;
        let pid: u32 = pid_str.trim().parse()?;
        info!("Stopping uscreen daemon (PID: {})", pid);

        let result = tokio::process::Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .output()
            .await?;

        if result.status.success() {
            let _ = std::fs::remove_file(&pid_path);
            info!("uscreen daemon stopped");
        } else {
            for p in other_daemons() {
                unsafe {
                    libc::kill(p as i32, libc::SIGTERM);
                }
            }
            let _ = std::fs::remove_file(&pid_path);
            info!("uscreen daemon stopped (fallback)");
        }
    } else {
        for p in other_daemons() {
            unsafe {
                libc::kill(p as i32, libc::SIGTERM);
            }
        }
        info!("uscreen daemon stopped (no PID file)");
    }

    Ok(())
}

/// Inspect the filesystem and `/proc` to report daemon execution status and active PID.
pub(crate) async fn show_status() -> Result<()> {
    let pid_path = get_pid_path();
    let my_pid = std::process::id();

    if pid_path.exists() {
        let pid_str = std::fs::read_to_string(&pid_path)?;
        let pid: u32 = pid_str.trim().parse().unwrap_or(0);

        if pid > 0 && pid != my_pid {
            let proc_path = format!("/proc/{}", pid);
            if std::path::Path::new(&proc_path).exists() {
                println!(
                    "uscreen is running (PID: {}, version: {})",
                    pid,
                    env!("GIT_VERSION_STRING")
                );
            } else {
                println!("uscreen is not running (stale PID file)");
                let _ = std::fs::remove_file(&pid_path);
            }
        } else {
            println!(
                "uscreen is not running (version: {})",
                env!("GIT_VERSION_STRING")
            );
        }
    } else {
        let pids = other_daemons()
            .iter()
            .map(|p| p.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        if !pids.is_empty() {
            println!(
                "uscreen is running (PID: {}, version: {})",
                pids,
                env!("GIT_VERSION_STRING")
            );
        } else {
            println!(
                "uscreen is not running (version: {})",
                env!("GIT_VERSION_STRING")
            );
        }
    }
    Ok(())
}

/// Query desktop display subsystems (KScreen, PipeWire) to list detected video outputs.
pub(crate) async fn list_displays() -> Result<()> {
    println!("=== Available displays ===");
    if let Ok(out) = tokio::process::Command::new("kscreen-doctor")
        .args(["-o"])
        .output()
        .await
    {
        println!("{}", String::from_utf8_lossy(&out.stdout));
    }

    if let Ok(out) = tokio::process::Command::new("wpctl")
        .args(["status"])
        .output()
        .await
    {
        println!("--- PipeWire ---");
        println!("{}", String::from_utf8_lossy(&out.stdout));
    }
    Ok(())
}

/// `uscreen check-encoder <encoder>`: encode one test frame and report why not if it fails.
///
/// Does not touch the config file or any running daemon, so a GUI can ask "would this encoder
/// work?" before it applies the setting. `vaapi_device` pins the render node for VAAPI encoders
/// (an empty string means "choose automatically"). `ten_bit` checks the 10-bit (Main10) encode
/// the stream would use with 10-bit ticked; an encoder that stays 8-bit fails with that reason.
pub(crate) async fn check_encoder(
    encoder: &str,
    vaapi_device: Option<&str>,
    ten_bit: bool,
) -> Result<()> {
    // The old gstreamer-style alias.
    let encoder = if encoder == "vaapih264enc" {
        "h264_vaapi"
    } else {
        encoder
    };
    if encoder.contains("vaapi") {
        if let Some(device) = vaapi_device {
            crate::capture::encoders::ensure_vaapi_device(device).await;
        }
    }
    let checked = if ten_bit {
        crate::capture::encoders::probe_ten_bit(encoder).await
    } else {
        crate::capture::encoders::probe(encoder).await
    };
    checked.map_err(anyhow::Error::msg)?;
    println!("{encoder}{}: ok", if ten_bit { " (10-bit)" } else { "" });
    Ok(())
}

/// `uscreen display reset-primary`: give the laptop's own screen the main role (top bar and dock) again. With
/// `if_tablet`, only when a UScreen screen holds it, so the service's stop hook leaves the user's other choices alone.
pub async fn reset_primary(if_tablet: bool) -> Result<()> {
    if !crate::desktop::gnome::display::active() {
        println!(
            "Only GNOME on Wayland is supported; change the main screen in your display settings."
        );
        return Ok(());
    }
    match primary::reset(Leaving::All, !if_tablet).await {
        Outcome::Moved => println!("The laptop's screen is the main screen again."),
        Outcome::Unchanged => println!("Nothing to change."),
        Outcome::LidClosed => println!("The lid is closed, so the laptop's screen was left off."),
        Outcome::Failed => {
            anyhow::bail!("could not change the layout through Mutter's DisplayConfig")
        }
    }
    Ok(())
}
