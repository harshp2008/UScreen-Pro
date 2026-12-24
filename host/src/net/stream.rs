//! Video socket: fans encoded access units out to attached clients over loopback TCP.
//!
//! Loopback-only on purpose: the tablet reaches it through `adb reverse`, and the first client
//! message must be the session token. A client that falls behind skips to the latest keyframe
//! rather than accumulating latency.

use crate::capture::VideoPacket;
use anyhow::Result;
use bytes::Bytes;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, watch};
use tracing::{error, info, warn};

/// Packet type byte of a codec-config packet (SPS/PPS/VPS).
const PACKET_TYPE_CONFIG: u8 = 0;
/// Packet type byte of a video frame packet.
const PACKET_TYPE_FRAME: u8 = 1;
/// Sent once to every attached client as the daemon exits cleanly, so the app can say
/// "Host Offline" at once instead of guessing from a dropped socket.
const PACKET_TYPE_HOST_SHUTDOWN: u8 = 2;
/// Body of the message sent with `PACKET_TYPE_HOST_SHUTDOWN`.
const HOST_SHUTDOWN_JSON: &[u8] = br#"{"type":"host_shutdown"}"#;

/// If more than this many frames are queued for a client, skip ahead to the
/// most recent IDR instead of letting latency accumulate.
const MAX_BACKLOG: usize = 2;

/// Kernel send-buffer cap, in bytes. Roughly a couple of frames' worth at the
/// rates this streams at — enough to absorb scheduling jitter, too small to
/// hide a genuinely slow link.
const SEND_BUFFER_BYTES: libc::c_int = 128 * 1024;

/// Listener settings for the video socket.
pub struct StreamConfig {
    pub video_port: u16,
    /// This run's session token; `None` disables the check.
    pub token: Option<String>,
}

impl Default for StreamConfig {
    /// Defaults to video port 8890 and no token.
    fn default() -> Self {
        Self {
            video_port: 8890,
            token: None,
        }
    }
}

/// How long a client gets to present the token before the socket is closed.
const AUTH_TIMEOUT: tokio::time::Duration = tokio::time::Duration::from_secs(3);

/// Loopback TCP server that fans the encoded video out to attached clients (the tablet, via `adb reverse`), with token authentication and per-client backlog trimming.
pub struct StreamServer {
    config: StreamConfig,
    running: Arc<AtomicBool>,
    codec_config: Arc<Mutex<Option<Bytes>>>,
    /// Raised when a client attaches so the encoder makes the next frame a
    /// keyframe. Without it a client joining an idle screen waits for the
    /// scheduled one, which on a mostly-static desktop can be seconds of black.
    idr_wanted: Arc<AtomicBool>,
    /// Flips to true when the daemon is stopping (Ctrl+C, SIGTERM, tray or UI Stop).
    shutdown: Option<watch::Receiver<bool>>,
}

impl StreamServer {
    /// Create a server sharing the codec-config slot and keyframe flag with the capture manager.
    pub fn new(
        config: StreamConfig,
        codec_config: Arc<Mutex<Option<Bytes>>>,
        idr_wanted: Arc<AtomicBool>,
    ) -> Self {
        Self {
            config,
            running: Arc::new(AtomicBool::new(false)),
            codec_config,
            idr_wanted,
            shutdown: None,
        }
    }

    /// Attach the daemon's shutdown signal so clients are told `host_shutdown` before the socket closes.
    pub fn with_shutdown(mut self, rx: watch::Receiver<bool>) -> Self {
        self.shutdown = Some(rx);
        self
    }

    /// Accept clients and serve them `video_rx` until shutdown.
    pub async fn run(&self, video_rx: broadcast::Receiver<VideoPacket>) -> Result<()> {
        self.running.store(true, Ordering::SeqCst);

        // Loopback only. The tablet reaches us through `adb reverse`, where the
        // adb server on this machine opens the connection locally — binding all
        // interfaces would put an unauthenticated live view of the screen on
        // the LAN for anyone who cares to connect.
        let addr = format!("127.0.0.1:{}", self.config.video_port);
        let listener = TcpListener::bind(&addr).await?;

        info!("Stream server on tcp://{}", addr);

        let running = self.running.clone();

        loop {
            let accept = tokio::select! {
                res = listener.accept() => res,
                _ = async {
                    while running.load(Ordering::SeqCst) {
                        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                    }
                } => break,
            };

            let (socket, peer) = match accept {
                Ok(s) => s,
                Err(e) => {
                    error!("Accept failed: {}", e);
                    continue;
                }
            };

            info!("Client connected: {}", peer);
            let rx = video_rx.resubscribe();
            let cc = self.codec_config.clone();
            let token = self.config.token.clone();
            let sd = self.shutdown.clone();
            let idr_wanted = self.idr_wanted.clone();
            let moved = crate::net::handover::subscribe(self.config.video_port);
            tokio::spawn(async move {
                if let Err(e) =
                    Self::handle_client(socket, rx, cc, token, sd, idr_wanted, moved).await
                {
                    warn!("Client {} disconnected: {}", peer, e);
                }
                info!("Client {} session ended", peer);
            });
        }

        Ok(())
    }

    /// Serve one video client: authenticate it, send the codec config, then stream packets.
    async fn handle_client(
        mut socket: TcpStream,
        mut rx: broadcast::Receiver<VideoPacket>,
        codec_config: Arc<Mutex<Option<Bytes>>>,
        token: Option<String>,
        mut shutdown: Option<watch::Receiver<bool>>,
        idr_wanted: Arc<AtomicBool>,
        mut moved: watch::Receiver<u64>,
    ) -> Result<()> {
        moved.borrow_and_update();
        // Disable Nagle's algorithm for lower latency
        socket.set_nodelay(true)?;

        // Nothing leaves this socket until the client has proved it is the
        // tablet we launched. The first 64 bytes are the session token in
        // hex; anything else, or silence, and the connection is dropped.
        if let Some(expected) = token.as_deref() {
            use tokio::io::AsyncReadExt;
            // The tablet's reachability probe connects, sends nothing and hangs up.
            // That is not a failed login: stay quiet about it.
            let mut one = [0u8; 1];
            if let Ok(Ok(0)) = tokio::time::timeout(AUTH_TIMEOUT, socket.peek(&mut one)).await {
                return Ok(());
            }
            let mut buf = [0u8; 64];
            let read = tokio::time::timeout(AUTH_TIMEOUT, socket.read_exact(&mut buf)).await;
            let ok = matches!(read, Ok(Ok(_)))
                && std::str::from_utf8(&buf)
                    .map(|t| crate::daemon::runtime::token_matches(expected, t))
                    .unwrap_or(false);
            if !ok {
                warn!(
                    "Video client did not present a valid session token — dropped. \
                       An app older than 1.1.0 cannot authenticate: update it."
                );
                return Ok(());
            }
        }

        // Ask for a keyframe now rather than letting this client stare at nothing until
        // the next scheduled one. Only after it has authenticated: any local process can
        // open this port, and before the check it could force a keyframe, which costs the
        // real tablet a burst of bitrate, as often as it liked.
        idr_wanted.store(true, Ordering::SeqCst);
        static ATTACHES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let attach_no = ATTACHES.fetch_add(1, Ordering::Relaxed) + 1;
        let attached_at = std::time::Instant::now();
        info!(
            "Video client attached (#{} since the daemon started), keyframe requested",
            attach_no
        );

        // Cap the kernel send buffer. Linux auto-tunes this into the megabytes,
        // which on a link slower than the encoder means frames sit invisibly in
        // the socket instead of surfacing as backpressure — the skip-ahead
        // logic below never sees them, and the delay lands on screen instead.
        // A small buffer makes a slow link show up immediately as a blocked
        // write, which is exactly what the backlog handling needs to react to.
        Self::set_send_buffer(&socket, SEND_BUFFER_BYTES);

        let mut last_sent_config: Option<Bytes> = None;

        // Send cached codec config (SPS/PPS) so MediaCodec can configure.
        // If not yet available, wait briefly for it.
        let mut retries = 0;
        loop {
            let codec_data: Option<Bytes> = codec_config.lock().ok().and_then(|g| g.clone());
            if let Some(config) = codec_data {
                info!("Sending codec config to client ({} bytes)", config.len());
                Self::write_packet(&mut socket, PACKET_TYPE_CONFIG, &config).await?;
                socket.flush().await?;
                last_sent_config = Some(config);
                break;
            }
            retries += 1;
            if retries > 50 {
                // 5 seconds
                warn!("Codec config not available after 5s, starting stream without it");
                break;
            }
            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        }

        // New clients can only start decoding at an IDR
        let mut wait_for_idr = true;
        let mut dropped: u64 = 0;
        // When the current wait for a keyframe began, and whether it is this client's first.
        let mut waiting_since = attached_at;
        let mut first_keyframe = true;

        loop {
            let next = tokio::select! {
                r = Self::recv_or_shutdown(&mut rx, shutdown.as_mut()) => r,
                _ = moved.changed() => {
                    info!("Video client closed: the tablet moved to another link (record 109)");
                    return Ok(());
                }
            };
            let first = match next {
                Some(r) => match r {
                    Ok(d) => d,
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        warn!("Client lagged {} frames, asking for a keyframe", n);
                        wait_for_idr = true;
                        // Record 114: ask for one now instead of waiting for the next
                        // scheduled keyframe, which cost up to two seconds of frozen picture.
                        idr_wanted.store(true, Ordering::SeqCst);
                        waiting_since = std::time::Instant::now();
                        continue;
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                },
                None => {
                    // Daemon is stopping: tell the app, then let the socket close.
                    let _ = Self::write_packet(
                        &mut socket,
                        PACKET_TYPE_HOST_SHUTDOWN,
                        HOST_SHUTDOWN_JSON,
                    )
                    .await;
                    let _ = socket.flush().await;
                    break;
                }
            };

            // Drain whatever else is already queued so we can see how far
            // behind this client is.
            let mut batch = vec![first];
            loop {
                match rx.try_recv() {
                    Ok(p) => batch.push(p),
                    Err(broadcast::error::TryRecvError::Lagged(n)) => {
                        warn!("Client lagged {} frames, asking for a keyframe", n);
                        wait_for_idr = true;
                        // Record 114: ask for one now instead of waiting for the next
                        // scheduled keyframe, which cost up to two seconds of frozen picture.
                        idr_wanted.store(true, Ordering::SeqCst);
                        waiting_since = std::time::Instant::now();
                        batch.clear();
                    }
                    Err(_) => break,
                }
            }

            // Too far behind: jump to the freshest IDR if one is queued.
            // Frames before an IDR are never needed to decode what follows it.
            if batch.len() > MAX_BACKLOG {
                if let Some(pos) = batch.iter().rposition(|p| p.is_idr) {
                    dropped += pos as u64;
                    batch.drain(..pos);
                }
            }

            let current_config = codec_config.lock().ok().and_then(|g| g.clone());
            if let Some(config) = current_config {
                if last_sent_config.as_ref() != Some(&config) {
                    info!(
                        "Sending refreshed codec config to client ({} bytes)",
                        config.len()
                    );
                    Self::write_packet(&mut socket, PACKET_TYPE_CONFIG, &config).await?;
                    last_sent_config = Some(config);
                    wait_for_idr = true;
                }
            }

            for packet in batch {
                if wait_for_idr {
                    if !packet.is_idr {
                        dropped += 1;
                        continue;
                    }
                    let waited_ms = waiting_since.elapsed().as_millis();
                    if first_keyframe {
                        info!(
                            "First keyframe sent to client #{} {} ms after it attached ({} frames skipped)",
                            attach_no, waited_ms, dropped
                        );
                        first_keyframe = false;
                        dropped = 0;
                    } else if dropped > 0 {
                        info!(
                            "Resumed at IDR after dropping {} frames ({} ms)",
                            dropped, waited_ms
                        );
                        dropped = 0;
                    }
                    wait_for_idr = false;
                }
                Self::write_frame(&mut socket, packet.seq, &packet.data).await?;
            }

            // Flush once per batch for lowest latency without extra syscalls
            socket.flush().await?;
        }

        Ok(())
    }

    /// Next video packet, or `None` once the daemon has been told to stop.
    async fn recv_or_shutdown(
        rx: &mut broadcast::Receiver<VideoPacket>,
        shutdown: Option<&mut watch::Receiver<bool>>,
    ) -> Option<Result<VideoPacket, broadcast::error::RecvError>> {
        match shutdown {
            None => Some(rx.recv().await),
            Some(sd) => {
                if *sd.borrow() {
                    return None;
                }
                tokio::select! {
                    r = rx.recv() => Some(r),
                    _ = async { while sd.changed().await.is_ok() && !*sd.borrow() {} } => None,
                }
            }
        }
    }

    /// Best-effort: a kernel that refuses the hint is not a reason to fail the
    /// connection, it just means latency behaves as it did before.
    fn set_send_buffer(socket: &TcpStream, bytes: libc::c_int) {
        use std::os::fd::AsRawFd;
        let fd = socket.as_raw_fd();
        let rc = unsafe {
            libc::setsockopt(
                fd,
                libc::SOL_SOCKET,
                libc::SO_SNDBUF,
                &bytes as *const libc::c_int as *const libc::c_void,
                std::mem::size_of::<libc::c_int>() as libc::socklen_t,
            )
        };
        if rc != 0 {
            warn!(
                "Could not set SO_SNDBUF: {}",
                std::io::Error::last_os_error()
            );
        }
    }

    /// Write one length-prefixed packet (a type byte plus the payload).
    async fn write_packet(socket: &mut TcpStream, packet_type: u8, payload: &[u8]) -> Result<()> {
        let packet_len = payload.len() + 1;
        let len_buf = (packet_len as u32).to_be_bytes();
        socket.write_all(&len_buf).await?;
        socket.write_all(&[packet_type]).await?;
        socket.write_all(payload).await?;
        Ok(())
    }

    /// Frame packets carry a 4-byte big-endian sequence number after the type
    /// byte. The tablet hands it to the decoder as the presentation timestamp
    /// and echoes it back once the frame is on screen, which is what makes
    /// end-to-end latency measurable on a single clock.
    async fn write_frame(socket: &mut TcpStream, seq: u32, payload: &[u8]) -> Result<()> {
        let packet_len = payload.len() + 1 + 4;
        socket.write_all(&(packet_len as u32).to_be_bytes()).await?;
        socket.write_all(&[PACKET_TYPE_FRAME]).await?;
        socket.write_all(&seq.to_be_bytes()).await?;
        socket.write_all(payload).await?;
        Ok(())
    }
}
