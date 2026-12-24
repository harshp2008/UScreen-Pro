//! Launching `evdi_helper`: the child that creates the EVDI virtual monitor and writes its raw
//! frames into the FIFO. Handles argument construction, the stdout handshake (card index and the
//! mode the compositor actually picked) and cleanup of a helper that failed to start.

use super::*;

/// Aborts the task it holds when dropped, so a helper-bound watcher dies with the helper's stdout task.
struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    /// Stop the held task.
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl CaptureManager {
    // PLATFORM(evdi): spawns the C evdi_helper process; it must be stopped by pid, never by name, because other tablets run their own
    /// Start the EVDI helper process that writes the virtual display's frames into the FIFO, after
    /// killing any stray helper left from a previous run.
    pub(super) async fn start_helper(&mut self) -> Result<()> {
        let fifo = fifo_path_for(self.config.instance);
        Self::ensure_fifo(&fifo)?;

        // Kill any stray helper from a previous run before spawning a new one.
        // kill_on_drop only fires on a graceful exit; if the daemon was
        // SIGKILLed, pkill'd, or crashed, its helper is orphaned and keeps
        // writing full frames into the shared FIFO. Several such orphans
        // interleave their output, which the encoder reads as a single
        // stream — producing torn, banded frames mixing several captures.
        // Only a helper writing this session's FIFO is ours to kill: with
        // several tablets each has its own helper, and a plain
        // `pkill -x evdi_helper` here took down every other tablet's screen
        // whenever one of them (re)started. The daemon's own command line
        // never contains the FIFO path, so this cannot match the daemon.
        let killed_helper = Command::new("pkill")
            .args(["-f", &format!("evdi_helper .*--capture-fifo {}( |$)", fifo)])
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false);
        // A stray ffmpeg reading the same FIFO is just as bad as a stray
        // helper writing it — two readers/writers on one pipe interleave at
        // pipe granularity and corrupt frames. Match on the FIFO path so we
        // never touch an unrelated ffmpeg invocation.
        let killed_ffmpeg = Command::new("pkill")
            .args(["-f", &format!("ffmpeg.*{}", fifo)])
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false);
        if killed_helper || killed_ffmpeg {
            warn!("Killed stray evdi_helper/ffmpeg process(es) before starting");
            // Give the kernel a moment to release the EVDI device(s) and
            // drop the old FIFO write end before we open a fresh one.
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        }

        // EDID 1.4 pixel-clock field is 16-bit (max 655 MHz).
        // 2960×1848 @120 Hz needs ~706 MHz which overflows.
        // Cap the EDID at 90 Hz so KDE can render at 90 fps; the helper
        // captures at the configured fps independently via clock_nanosleep.
        let edid_fps = self.config.fps.min(90);
        let edid_path = match &self.config.edid_path {
            Some(p) => p.clone(),
            None => crate::display::edid::ensure_edid_sized(
                self.config.width,
                self.config.height,
                edid_fps,
                self.config.width_mm,
                self.config.height_mm,
                self.config.instance + 1,
            )?,
        };

        let mut cmd = Command::new(&self.config.helper_path);
        cmd.args(["--edid", &edid_path.to_string_lossy()]);
        cmd.args(["--fps", &self.config.fps.to_string()]);
        if self.config.stream_scale > 1 {
            cmd.args(["--scale", &self.config.stream_scale.to_string()]);
        }

        cmd.args(["--capture-fifo", &fifo]);
        let timing_shm = crate::daemon::runtime::timing_path_for(self.config.instance);
        cmd.args(["--timing-shm", &timing_shm.to_string_lossy()]);
        // Used only when the helper encodes (USCREEN_HELPER_ENCODE=1): the same constant
        // quality the ffmpeg path passes as -qp.
        cmd.env("USCREEN_HELPER_QP", self.config.quality.to_string());
        // Set explicitly, never inherited, so the helper and spawn_encoder_child agree.
        let encodes = helper_encodes(&self.config);
        cmd.env("USCREEN_HELPER_ENCODE", if encodes { "1" } else { "0" });
        if let Some(card) = self.config.card {
            cmd.args(["--card", &card.to_string()]);
        }

        if self.config.max_performance_mode {
            let mut query = Command::new("powerprofilesctl");
            query.arg("get");
            match command_word(query, POWER_PROFILE_TIMEOUT).await {
                Some(current) => {
                    info!("Checked power profile: '{}'", current);
                    if current == "performance" {
                        info!("Max Performance Mode active (performance profile detected): appending --max-performance to evdi_helper arguments");
                        cmd.arg("--max-performance");
                    } else {
                        info!("Max Performance Mode configured, but power profile is '{}' (not 'performance') - running standard pacing", current);
                    }
                }
                None => {
                    warn!(
                        "Failed or timed out querying powerprofilesctl - running standard pacing"
                    );
                }
            }
        }

        // Mouse cursor mode, read fresh so a GUI change applies at the next respawn.
        // Compatibility mode: composited cursor only (USCREEN_CURSOR_EVENTS=0, no nudge).
        // Otherwise (record 112): when GNOME draws the pointer on its normal hardware cursor
        // plane, the tablet draws the pointer itself (USCREEN_CURSOR_EVENTS=1). That is the
        // mode Harsh tested as "like a native display" (record 107, zc1), but until now it was
        // only ever switched on by hand for test runs, so the installed service fell back to a
        // cursor burned into the picture, which leaves a copy of the arrow behind when the
        // pointer leaves the tablet (the compositor repaints nothing on a still output).
        // An explicit USCREEN_CURSOR_EVENTS in the daemon's environment still wins.
        if crate::config::FileConfig::load().software_cursor {
            cmd.env("USCREEN_CURSOR_EVENTS", "0")
                .env("USCREEN_BOUNDARY_NUDGE", "0");
            info!("Software mouse cursor (compatibility) mode: boundary nudge disabled");
        } else if std::env::var_os("USCREEN_CURSOR_EVENTS").is_none() {
            match compositor_uses_hw_cursor() {
                Some(true) => {
                    cmd.env("USCREEN_CURSOR_EVENTS", "1");
                    info!("Mouse cursor: drawn by the tablet (the compositor uses a hardware cursor, record 112)");
                }
                Some(false) => info!(
                    "Mouse cursor: in the picture (the compositor is forced to software cursors)"
                ),
                None => info!("Mouse cursor: in the picture (no GNOME Shell found to ask)"),
            }
        }

        cmd.stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .stdin(Stdio::null())
            .kill_on_drop(true);

        #[cfg(unix)]
        unsafe {
            cmd.pre_exec(|| {
                // Set evdi_helper to nice +1 to prioritize GNOME Mutter compositor
                libc::setpriority(libc::PRIO_PROCESS, 0, 1);
                Ok(())
            });
        }

        let mut child = cmd.spawn().context("Failed to spawn evdi-helper")?;
        // A fresh helper has not reported the pointer yet; never dim on stale information.
        crate::config::options::set_pointer(self.config.instance, true);

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow::anyhow!("No stdout from helper"))?;

        let reader = BufReader::new(stdout);
        let mut lines = reader.lines();

        let card: u32;
        loop {
            match lines.next_line().await {
                Ok(Some(l)) => {
                    if let Some(rest) = l.strip_prefix("EVDI_CONNECTED card") {
                        card = rest.trim().parse()?;
                        info!("Helper connected on card{}", card);
                        break;
                    }
                }
                Ok(None) => {
                    anyhow::bail!("evdi-helper exited prematurely");
                }
                Err(e) => {
                    anyhow::bail!("evdi-helper stdout error: {}", e);
                }
            }
        }

        self.helper_card = Some(card);
        let _ = self.card_tx.send(Some(card));
        // A fresh helper has not negotiated a mode yet.
        let _ = self.mode_tx.send(None);
        let _ = self.stream_tx.send(None);

        // Keep draining stdout for the life of the helper. Dropping the reader
        // here (as this code used to) closes the pipe, so every later
        // MODE_CHANGED line dies with EPIPE and the host never learns what the
        // compositor really picked.
        if let Some(task) = self.helper_stdout_task.take() {
            task.abort();
        }
        let mode_tx = self.mode_tx.clone();
        let stream_tx = self.stream_tx.clone();
        let instance = self.config.instance;
        // On Wayland the compositor is asked where the pointer is (the helper's X pointer goes
        // stale over native windows); the watcher ends with this task.
        let compositor_pointer = crate::desktop::gnome::pointer::available();
        let mode_rx = self.mode_tx.subscribe();
        self.helper_stdout_task = Some(tokio::spawn(async move {
            let _watch = compositor_pointer.then(|| {
                AbortOnDrop(tokio::spawn(crate::desktop::gnome::pointer::watch_pointer(
                    instance, mode_rx,
                )))
            });
            // Pointer pictures the helper already sent once (tablet-drawn cursor, experiment 107).
            let mut cursor_cache = crate::net::cursor::ShapeCache::default();
            while let Ok(Some(line)) = lines.next_line().await {
                // Cursor events come first: at up to 60 a second they are most of the traffic.
                if crate::net::cursor::handle_helper_line(instance, &line, &mut cursor_cache) {
                    continue;
                }
                // Without the compositor's answer, the helper watches the X pointer against this
                // output's rectangle and reports each crossing; the idle-dim timer starts when the
                // pointer leaves.
                if let Some(rest) = line.strip_prefix("POINTER_IN_TABLET ") {
                    if !compositor_pointer {
                        crate::config::options::set_pointer(instance, rest.trim() == "1");
                    }
                    continue;
                }
                if let Some(rest) = line.strip_prefix("STREAM_SIZE ") {
                    let mut p = rest.split_whitespace();
                    if let (Some(Ok(w)), Some(Ok(h))) = (
                        p.next().map(str::parse::<u32>),
                        p.next().map(str::parse::<u32>),
                    ) {
                        if w > 0 && h > 0 {
                            info!("Helper emits {}x{} frames to the encoder", w, h);
                            let _ = stream_tx.send(Some((w, h)));
                        }
                    }
                    continue;
                }
                let Some(rest) = line.strip_prefix("MODE_CHANGED ") else {
                    continue;
                };
                let mut parts = rest.split_whitespace();
                let parsed = (|| {
                    Some(DetectedMode {
                        width: parts.next()?.parse().ok()?,
                        height: parts.next()?.parse().ok()?,
                        refresh: parts.next()?.parse().ok()?,
                    })
                })();
                let Some(mode) = parsed else {
                    warn!("Unparseable MODE_CHANGED from helper: {}", rest);
                    continue;
                };
                if mode.width == 0 || mode.height == 0 {
                    continue;
                }
                info!(
                    "Compositor negotiated {}x{}@{}Hz on the virtual output",
                    mode.width, mode.height, mode.refresh
                );
                let _ = mode_tx.send(Some(mode));
            }
            // The helper is gone: nothing reports the pointer any more, so the tablet must not
            // keep drawing the last one.
            crate::net::cursor::hide(instance);
        }));

        self.helper_child = Some(child);
        Ok(())
    }
}

/// Experiment 107 round 5: whether the EVDI helper encodes H.264 itself (zero-copy path, round 4).
/// On by default when the encoder is h264_vaapi and the helper binary was built with
/// libavcodec (it carries the marker string from helper_encode.h). USCREEN_HELPER_ENCODE=0 turns
/// it off, =1 forces it on. The helper launch and the encoder spawn both ask this, so they can
/// never disagree about what goes through the FIFO.
pub(super) fn helper_encodes(cfg: &CaptureConfig) -> bool {
    // h264_vaapi never streams 10-bit (encoders::uses_ten_bit), so the 10-bit setting is moot here.
    if cfg.encoder != "h264_vaapi" || super::encoders::uses_ten_bit(&cfg.encoder, cfg.ten_bit) {
        return false;
    }
    match std::env::var("USCREEN_HELPER_ENCODE").as_deref() {
        Ok("1") => true,
        Ok(_) => false,
        Err(_) => helper_has_encoder(&cfg.helper_path),
    }
}

/// Whether this user's GNOME Shell draws the pointer on a hardware cursor plane (record 112).
/// `Some(false)` when its environment carries `MUTTER_DEBUG_DISABLE_HW_CURSORS` (set and not "0"),
/// which forces software cursors so the pointer is painted into every output's picture;
/// `None` when no GNOME Shell of ours is running (another desktop: keep the old default).
// PLATFORM(gnome): reads gnome-shell's environment from /proc
fn compositor_uses_hw_cursor() -> Option<bool> {
    use std::os::unix::fs::MetadataExt;
    let uid = unsafe { libc::getuid() };
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let dir = entry.path();
        match std::fs::metadata(&dir) {
            Ok(m) if m.uid() == uid => {}
            _ => continue,
        }
        let comm = std::fs::read_to_string(dir.join("comm")).unwrap_or_default();
        if comm.trim() != "gnome-shell" {
            continue;
        }
        if let Ok(env) = std::fs::read(dir.join("environ")) {
            return Some(!environ_forces_sw_cursor(&env));
        }
    }
    None
}

/// True when a NUL-separated environment block sets `MUTTER_DEBUG_DISABLE_HW_CURSORS` to a
/// value other than empty or "0" (mutter's own test: the variable is read as a boolean flag).
fn environ_forces_sw_cursor(env: &[u8]) -> bool {
    const KEY: &[u8] = b"MUTTER_DEBUG_DISABLE_HW_CURSORS=";
    env.split(|&b| b == 0).any(|kv| {
        kv.strip_prefix(KEY)
            .map(|v| !v.is_empty() && v != b"0")
            .unwrap_or(false)
    })
}

fn helper_has_encoder(path: &std::path::Path) -> bool {
    const MARK: &[u8] = b"USCREEN_CAPS=helper-encode-v1";
    std::fs::read(path)
        .map(|b| b.windows(MARK.len()).any(|w| w == MARK))
        .unwrap_or(false)
}

/// How long `powerprofilesctl` may take before Max Performance is given up for this helper. It is a Python script:
/// about 0.1 s on an idle laptop, several times that when the laptop is busy. With the earlier 500 ms a busy moment
/// switched Max Performance off until the helper's next start, and a still screen dropped to about 30 frames a
/// second (record 128).
const POWER_PROFILE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// What `query` prints, trimmed, or `None` when it fails or has not finished within `limit` (it is then killed).
async fn command_word(mut query: Command, limit: std::time::Duration) -> Option<String> {
    query.kill_on_drop(true);
    let output = tokio::time::timeout(limit, query.output())
        .await
        .ok()?
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(test)]
mod power_profile_tests {
    use super::*;

    /// A stand-in for `powerprofilesctl get` on a busy laptop.
    fn slow(seconds: &str) -> Command {
        let mut query = Command::new("sh");
        query.args(["-c", &format!("sleep {seconds}; echo performance")]);
        query
    }

    #[tokio::test]
    async fn an_answer_slower_than_the_old_half_second_still_counts() {
        let answer = command_word(slow("0.8"), POWER_PROFILE_TIMEOUT).await;
        assert_eq!(answer.as_deref(), Some("performance"));
    }

    #[tokio::test]
    async fn no_answer_in_time_is_none() {
        let limit = std::time::Duration::from_millis(100);
        assert_eq!(command_word(slow("2"), limit).await, None);
    }
}

#[cfg(test)]
mod helper_encode_tests {
    use super::*;

    #[test]
    fn only_vaapi_h264_can_encode_in_the_helper() {
        let mut cfg = CaptureConfig {
            helper_path: std::path::PathBuf::from("/nonexistent/evdi_helper"),
            encoder: "hevc_vaapi".into(),
            ..CaptureConfig::default()
        };
        assert!(!helper_encodes(&cfg));
        cfg.encoder = "h264_vaapi".into();
        cfg.ten_bit = true; // ignored for H.264; the missing helper is what says no here
        assert!(!helper_encodes(&cfg));
    }

    #[test]
    fn software_cursor_flag_is_read_from_the_environment_block() {
        assert!(environ_forces_sw_cursor(
            b"HOME=/home/x\0MUTTER_DEBUG_DISABLE_HW_CURSORS=1\0LANG=C\0"
        ));
        assert!(!environ_forces_sw_cursor(b"HOME=/home/x\0LANG=C\0"));
        assert!(!environ_forces_sw_cursor(
            b"MUTTER_DEBUG_DISABLE_HW_CURSORS=0\0"
        ));
        assert!(!environ_forces_sw_cursor(
            b"MUTTER_DEBUG_DISABLE_HW_CURSORS=\0"
        ));
        // A longer name that only starts the same way is not the flag.
        assert!(!environ_forces_sw_cursor(
            b"XMUTTER_DEBUG_DISABLE_HW_CURSORS=1\0"
        ));
    }

    #[test]
    fn a_missing_helper_has_no_encoder() {
        assert!(!helper_has_encoder(std::path::Path::new(
            "/nonexistent/evdi_helper"
        )));
    }
}
