//! `uscreen tune`: try encoder settings on the connected tablet and keep the best one.
//!
//! For each candidate (encoder, 10-bit, quality, bitrate ceiling) it writes the tablet's profile,
//! restarts that tablet's stream (`RESTART_WAIT`, so the tablet shows "Settings updating" for a
//! second or two), lets it settle, and reads the daemon's own measurements (`LATENCY`): frames that
//! reached the tablet per second and the true end-to-end lag (screen change on the laptop to the
//! frame shown on the tablet). Moving test content is shown on the tablet with mpv when it is
//! installed, because a still desktop says little about an encoder.
//!
//! The winner is the candidate with the lowest median lag among those that held at least 90 % of
//! the target frame rate; ties (within 2 ms) go to the sharper quality. Without `--apply` the
//! tablet's original settings are put back at the end and the winner is only printed. A backup of
//! the original profile is written to ~/.local/share/uscreen/tune-backup-SERIAL.toml first.

use crate::config::FileConfig;
use anyhow::{bail, Context, Result};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

#[derive(Clone, Debug, PartialEq)]
struct Candidate {
    encoder: String,
    ten_bit: bool,
    quality: u32,
    bitrate: u32,
}

impl std::fmt::Display for Candidate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}{} quality {} ceiling {} Mbit/s",
            self.encoder,
            if self.ten_bit { " 10-bit" } else { "" },
            self.quality,
            self.bitrate / 1000
        )
    }
}

#[derive(Clone, Debug)]
struct Measured {
    c: Candidate,
    fps: f64,
    e2e_p50: f64,
    e2e_p95: f64,
}

impl Measured {
    /// The lag figure to rank by: true end-to-end when the tablet reported it, else encode-to-display.
    fn lag(&self) -> f64 {
        self.e2e_p50
    }
}

async fn control(cmd: &str, timeout: Duration) -> Result<String> {
    let path = crate::daemon::runtime::runtime_dir().join("control.sock");
    let fut = async {
        let mut s = UnixStream::connect(&path)
            .await
            .with_context(|| format!("uscreen daemon is not running ({:?})", path))?;
        s.write_all(format!("{}\n", cmd).as_bytes()).await?;
        let mut line = String::new();
        BufReader::new(s).read_line(&mut line).await?;
        Ok::<_, anyhow::Error>(line.trim().to_string())
    };
    tokio::time::timeout(timeout, fut)
        .await
        .with_context(|| format!("no answer to {} within {:?}", cmd, timeout))?
}

/// The first adb device that has a saved profile (or the one asked for).
async fn connected_serial(cfg: &FileConfig, want: Option<&str>) -> Result<String> {
    if let Some(w) = want {
        if !cfg.tablets.contains_key(w) {
            bail!(
                "no saved profile for {} in config.toml; connect it once first",
                w
            );
        }
        return Ok(w.to_string());
    }
    let out = tokio::process::Command::new("adb")
        .arg("devices")
        .output()
        .await?;
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines().skip(1) {
        let mut parts = line.split_whitespace();
        if let (Some(serial), Some("device")) = (parts.next(), parts.next()) {
            if cfg.tablets.contains_key(serial) {
                return Ok(serial.to_string());
            }
        }
    }
    bail!("no connected tablet with a saved profile; pass --serial")
}

/// Encoders this computer can plausibly run, cheapest first. Software x264 is left out by default:
/// at 2560x1600 it loads the CPU enough to make the rest of the desktop stutter.
fn encoders_here(software: bool) -> Vec<(String, bool)> {
    let mut v = Vec::new();
    if std::path::Path::new("/dev/dri/renderD128").exists() {
        v.push(("h264_vaapi".to_string(), false));
        v.push(("hevc_vaapi".to_string(), false));
        v.push(("hevc_vaapi".to_string(), true));
    }
    if std::path::Path::new("/dev/nvidia0").exists() {
        v.push(("h264_nvenc".to_string(), false));
        v.push(("hevc_nvenc".to_string(), false));
        v.push(("hevc_nvenc".to_string(), true));
    }
    if software || v.is_empty() {
        v.push(("libx264".to_string(), false));
    }
    v
}

fn set_profile(serial: &str, c: &Candidate) -> Result<()> {
    let written = FileConfig::update(|cfg| {
        let Some(p) = cfg.tablets.get_mut(serial) else {
            return false;
        };
        p.encoder = Some(c.encoder.clone());
        p.ten_bit = Some(c.ten_bit);
        p.quality = Some(c.quality);
        p.bitrate = Some(c.bitrate);
        true
    })?;
    written
        .then_some(())
        .context("profile vanished from config.toml")
}

async fn measure(serial: &str, c: &Candidate, secs: u64) -> Result<Measured> {
    set_profile(serial, c)?;
    let r = control(&format!("RESTART_WAIT {}", serial), Duration::from_secs(40)).await?;
    if let Some(e) = r.strip_prefix("ERR ") {
        bail!("restart refused: {}", e);
    }
    // A restart takes several seconds before frames reach the tablet again (about 8 s measured on
    // the zero-copy path, round 5), so wait until the tablet reports frames, then give the decoder
    // two more seconds to warm up. Measuring right away read the restart gap as a slow encoder.
    if !wait_live(Duration::from_secs(25)).await {
        bail!("the stream did not come back within 25 s");
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
    tokio::time::sleep(Duration::from_secs(secs)).await;
    let j: serde_json::Value = serde_json::from_str(
        &control(&format!("LATENCY {}", secs), Duration::from_secs(5)).await?,
    )?;
    let f = |k: &str| j.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
    let samples = f("samples");
    let (p50, p95) = if f("true_e2e_samples") > 0.0 {
        (f("true_e2e_p50_ms"), f("true_e2e_p95_ms"))
    } else {
        (f("encode_to_display_p50_ms"), f("encode_to_display_p95_ms"))
    };
    Ok(Measured {
        c: c.clone(),
        fps: samples / secs as f64,
        e2e_p50: p50,
        e2e_p95: p95,
    })
}

/// True once the tablet has reported frames during the last second.
async fn wait_live(limit: Duration) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed() < limit {
        tokio::time::sleep(Duration::from_millis(500)).await;
        if let Ok(r) = control("LATENCY 1", Duration::from_secs(3)).await {
            if let Ok(j) = serde_json::from_str::<serde_json::Value>(&r) {
                if j.get("samples").and_then(|v| v.as_f64()).unwrap_or(0.0) > 0.0 {
                    return true;
                }
            }
        }
    }
    false
}

/// Pick the winner: held >= 90 % of the target, then the lowest lag; within 2 ms the sharper quality.
fn best(results: &[Measured], target_fps: u32) -> Option<&Measured> {
    // Held 90 % of the target; if nothing did (a full-screen moving picture over Wi-Fi can be
    // heavier than real use), held 95 % of the best frame rate any setting reached.
    let top = results.iter().map(|m| m.fps).fold(0.0, f64::max);
    let floor = (target_fps as f64 * 0.9).min(top * 0.95).max(1.0);
    results
        .iter()
        .filter(|m| m.fps >= floor && m.lag() > 0.0)
        .min_by(|a, b| {
            if (a.lag() - b.lag()).abs() <= 2.0 {
                a.c.quality.cmp(&b.c.quality)
            } else {
                a.lag()
                    .partial_cmp(&b.lag())
                    .unwrap_or(std::cmp::Ordering::Equal)
            }
        })
}

/// Moving test content on the tablet's screen, when mpv is installed.
fn start_content(screen: &str, fps: u32) -> Option<std::process::Child> {
    std::process::Command::new("mpv")
        .args([
            "--no-config",
            "--really-quiet",
            "--no-audio",
            "--loop=inf",
            "--fs",
            &format!("--fs-screen-name={}", screen),
            &format!("--screen-name={}", screen),
            "--title=uscreen-tune",
            &format!("av://lavfi:testsrc2=size=1280x800:rate={}", fps),
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()
}

pub async fn run(
    serial: Option<&str>,
    secs: u64,
    apply: bool,
    software: bool,
    no_content: bool,
    screen: &str,
) -> Result<()> {
    let cfg = FileConfig::load();
    let serial = connected_serial(&cfg, serial).await?;
    let original = cfg.tablets.get(&serial).cloned().context("no profile")?;
    if control("PING", Duration::from_secs(3)).await? != "PONG" {
        bail!("the daemon did not answer PING");
    }
    let target = original
        .fps
        .unwrap_or(cfg.fps)
        .min(original.max_refresh_hz.unwrap_or(u32::MAX));
    let base_quality = original.quality.unwrap_or(cfg.quality);
    let base_bitrate = original.bitrate.unwrap_or(cfg.bitrate);

    let backup = dirs_backup(&serial);
    if let Some(parent) = backup.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&backup, toml::to_string_pretty(&original)?)
        .with_context(|| format!("could not write backup {:?}", backup))?;
    println!(
        "Tuning {} at {} fps, {} s per setting. Original profile saved to {:?}.",
        serial, target, secs, backup
    );
    println!(
        "The tablet blanks for a moment on every change. Ctrl+C puts the original settings back."
    );

    let mut content = if no_content {
        None
    } else {
        start_content(screen, target)
    };
    if content.is_some() {
        println!("Moving test picture shown on {} with mpv.", screen);
    } else {
        println!("No test picture (mpv missing or --no-content): move something on the tablet while it runs.");
    }
    tokio::time::sleep(Duration::from_secs(2)).await;

    let restore = |m: &str| {
        if let Err(e) = FileConfig::update(|cfg| {
            let Some(p) = cfg.tablets.get_mut(&serial) else {
                return false;
            };
            p.encoder = original.encoder.clone();
            p.ten_bit = original.ten_bit;
            p.quality = original.quality;
            p.bitrate = original.bitrate;
            true
        }) {
            eprintln!("Could not restore the previous settings: {e}");
        }
        println!("{}", m);
    };

    let work = async {
        let mut results: Vec<Measured> = Vec::new();
        let run_one = |c: Candidate| {
            let serial = serial.clone();
            async move {
                print!("  {:<48} ", c.to_string());
                match measure(&serial, &c, secs).await {
                    Ok(m) => {
                        println!(
                            "{:5.1} fps  lag {:5.1} ms (p95 {:5.1})",
                            m.fps, m.e2e_p50, m.e2e_p95
                        );
                        Some(m)
                    }
                    Err(e) => {
                        println!("failed: {}", e);
                        None
                    }
                }
            }
        };
        // The first restart after mpv opens is slower (window going full screen, decoder cold), so
        // run the current settings once and throw the reading away; tune run 2 scored the first
        // candidate 54 fps and the same settings 85 fps later.
        println!("Warming up with the current settings...");
        let _ = measure(
            &serial,
            &Candidate {
                encoder: original
                    .encoder
                    .clone()
                    .unwrap_or_else(|| cfg.encoder.clone()),
                ten_bit: false,
                quality: base_quality,
                bitrate: base_bitrate,
            },
            3,
        )
        .await;
        println!("1/3 encoders:");
        for (enc, ten) in encoders_here(software) {
            if ten {
                if let Err(why) = crate::capture::encoders::probe_ten_bit(&enc).await {
                    println!("  {} 10-bit skipped: {}", enc, why);
                    continue;
                }
            }
            let c = Candidate {
                encoder: enc,
                ten_bit: ten,
                quality: base_quality,
                bitrate: base_bitrate,
            };
            if let Some(m) = run_one(c).await {
                results.push(m);
            }
        }
        let Some(enc_best) = best(&results, target).map(|m| m.c.clone()) else {
            return Ok::<_, anyhow::Error>(results);
        };
        println!("2/3 quality on {}:", enc_best.encoder);
        for q in [18u32, 21, 24, 27] {
            if q == enc_best.quality {
                continue;
            }
            if let Some(m) = run_one(Candidate {
                quality: q,
                ..enc_best.clone()
            })
            .await
            {
                results.push(m);
            }
        }
        let q_best = best(&results, target)
            .map(|m| m.c.clone())
            .unwrap_or(enc_best);
        if q_best.encoder == "h264_vaapi" {
            println!("3/3 bitrate ceiling: skipped, h264_vaapi runs at constant quality here, so the ceiling changes nothing");
            return Ok(results);
        }
        println!("3/3 bitrate ceiling:");
        for br in [20_000u32, 40_000, 60_000] {
            if br == q_best.bitrate {
                continue;
            }
            if let Some(m) = run_one(Candidate {
                bitrate: br,
                ..q_best.clone()
            })
            .await
            {
                results.push(m);
            }
        }
        Ok(results)
    };

    let results = tokio::select! {
        r = work => r,
        _ = tokio::signal::ctrl_c() => {
            if let Some(mut c) = content.take() { let _ = c.kill(); }
            restore("Stopped: original settings put back.");
            let _ = control(&format!("RESTART_WAIT {}", serial), Duration::from_secs(40)).await;
            return Ok(());
        }
    };
    if let Some(mut c) = content.take() {
        let _ = c.kill();
    }
    let results = match results {
        Ok(r) => r,
        Err(e) => {
            restore("Original settings put back after an error.");
            let _ = control(&format!("RESTART_WAIT {}", serial), Duration::from_secs(40)).await;
            return Err(e);
        }
    };

    match best(&results, target) {
        Some(w) if apply => {
            set_profile(&serial, &w.c)?;
            println!(
                "\nBest: {} ({:.1} fps, lag {:.1} ms). Applied to {}.",
                w.c,
                w.fps,
                w.lag(),
                serial
            );
        }
        Some(w) => {
            restore("");
            println!("Best: {} ({:.1} fps, lag {:.1} ms). Original settings kept; run with --apply to use it.", w.c, w.fps, w.lag());
        }
        None => {
            restore(&format!(
                "\nNo setting held {} fps; original settings kept.",
                target
            ));
        }
    }
    let _ = control(&format!("RESTART_WAIT {}", serial), Duration::from_secs(40)).await;
    Ok(())
}

fn dirs_backup(serial: &str) -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let safe: String = serial
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    std::path::PathBuf::from(home).join(format!(".local/share/uscreen/tune-backup-{}.toml", safe))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(enc: &str, q: u32, fps: f64, lag: f64) -> Measured {
        Measured {
            c: Candidate {
                encoder: enc.into(),
                ten_bit: false,
                quality: q,
                bitrate: 30_000,
            },
            fps,
            e2e_p50: lag,
            e2e_p95: lag + 5.0,
        }
    }

    /// A fast setting that drops frames loses to a slightly slower one that holds the rate.
    #[test]
    fn frame_rate_comes_first() {
        let r = vec![m("a", 24, 60.0, 30.0), m("b", 24, 89.0, 36.0)];
        assert_eq!(best(&r, 90).unwrap().c.encoder, "b");
    }

    /// Within 2 ms the sharper quality (lower number) wins.
    #[test]
    fn sharper_wins_a_near_tie() {
        let r = vec![m("h", 24, 88.0, 35.0), m("h", 21, 88.0, 36.5)];
        assert_eq!(best(&r, 90).unwrap().c.quality, 21);
    }

    /// Nothing holds the rate: no winner.
    #[test]
    fn slow_settings_lose_to_one_near_the_best_rate() {
        // Nothing reached 90 % of 90 fps: the floor drops to 95 % of the best rate seen (57 fps),
        // so the 40 fps setting is out even though its lag is lower.
        let r = [m("a", 24, 40.0, 20.0), m("b", 24, 60.0, 30.0)];
        assert_eq!(best(&r, 90).unwrap().c.encoder, "b");
    }

    #[test]
    fn no_winner_without_frames() {
        assert!(best(&[m("a", 24, 0.0, 0.0)], 90).is_none());
    }
}
