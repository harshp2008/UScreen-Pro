/*
 * Video path from the host: receives the stream over loopback TCP, decodes it with MediaCodec onto
 * a SurfaceView, and reconnects when the link or surface changes.
 */
package com.uscreen.video

import com.uscreen.Prefs
import com.uscreen.ReconnectPolicy

import android.media.MediaCodec
import android.media.MediaFormat
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import android.view.Surface
import android.view.SurfaceView
import kotlinx.coroutines.*
import java.io.InputStream
import java.net.Socket
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference

/**
 * Receives the host's video stream over loopback TCP (port 8890, via `adb reverse`) and decodes it
 * to a [SurfaceView] with MediaCodec.
 *
 * The wire format is length-prefixed packets of three kinds: codec config (SPS/PPS/VPS), frame,
 * and host shutdown. The first 64 bytes sent are the session token. The receiver reconnects on its
 * own, rebuilds the decoder when the surface or codec changes, and counts frames and bytes once a
 * second for the on-screen stats.
 */
class VideoReceiver {
    /**
     * Defaults and the wire format of the video link: loopback host and port 8890 (adb reverse), the two MIME types, the packet types (config 0, frame 1, host shutdown 2), and the 5-byte frame header.
     */
    companion object {
        const val HOST = "127.0.0.1"
        const val PORT = 8890
        const val MIME_TYPE = "video/avc"
        const val MIME_TYPE_HEVC = "video/hevc"
        const val TAG = "UScreenVideo"
        const val MAX_FRAME_SIZE = 8 * 1024 * 1024
        const val PACKET_TYPE_CONFIG = 0
        const val PACKET_TYPE_FRAME = 1
        /** Sent by the daemon as it exits cleanly: payload is {"type":"host_shutdown"}. */
        const val PACKET_TYPE_HOST_SHUTDOWN = 2

        /** type byte + 4-byte big-endian sequence number */
        const val FRAME_HEADER_SIZE = 5

        /**
         * Acknowledge every Nth rendered frame.
         *
         * Every frame: an idle screen only sends ~5fps, so sampling one in four
         * left 6-12 measurements per report window and percentiles that moved
         * several milliseconds run to run — enough noise to read a regression
         * into pure variance. One small websocket message per frame is
         * negligible next to the pen event rate.
         */
        const val ACK_EVERY = 1
        /** Presentation timestamp step per frame, see ptsFor(). */
        const val PTS_STEP_US = 10_000L

        /** Frames of arrival history kept for the decode-time split. */
        const val ARRIVAL_RING = 64
    }

    private var socket: Socket? = null
    private var inputStream: InputStream? = null
    private var mediaCodec: MediaCodec? = null
    private var outputThread: Thread? = null
    @Volatile private var isRunning = false
    @Volatile private var codecAlive = false

    /** Decoder an output or feed thread declared fatally broken; the receive loop owns the recovery. */
    private val failedCodec = AtomicReference<MediaCodec?>(null)
    @Volatile var host: String = HOST

    /**
     * True between [start] and [stop].
     */
    fun isRunning(): Boolean = isRunning

    var onConnected: (() -> Unit)? = null
    /** Reconnect attempts since the stream last delivered a frame; picks the wait (record 113). */
    @Volatile private var attemptsSinceLive = 0
    var onDisconnected: (() -> Unit)? = null
    var onDiagnosticUpdate: ((String) -> Unit)? = null

    /**
     * False while battery saver has given up on the host: the reconnect loop then idles until
     * [retryConnection]. Otherwise it retries every [ReconnectPolicy.RETRY_INTERVAL_MS], forever.
     */
    @Volatile var autoRetry = true

    /** User-requested retry (or the host coming back): re-arm the loop and reconnect now. */
    fun retryConnection() {
        autoRetry = true
        try { socket?.close() } catch (_: Exception) {}
    }

    /**
     * Invoked with the host's frame sequence number once that frame is
     * actually on screen. The host times the round trip on its own clock, so
     * no clock synchronisation between the two devices is needed.
     */
    var onFrameRendered: ((seq: Int, decodeUs: Int) -> Unit)? = null

    /**
     * Which bitstream the host is sending. Set from the host's greeting
     * before the stream starts; the frames carry nothing that says which
     * codec they are, so guessing wrong means a decoder that never outputs.
     */
    @Volatile var mimeType: String = MIME_TYPE

    /** Host port to connect to for video stream. Defaults to PORT (8890). */
    @Volatile var port: Int = PORT

    /**
     * Session token; written as the first 64 bytes on the socket. The host
     * sends nothing until it has seen it.
     */
    @Volatile var token: String? = null

    private var frameCallbackThread: HandlerThread? = null
    private val renderedCount = AtomicLong(0)

    /**
     * Output watchdog. The input-side check below catches a decoder that
     * stops taking frames; it does nothing for one that keeps taking them and
     * never puts any on screen, which is what a Galaxy Tab S10 FE+ on Android
     * 16 did — one frame rendered, then silence, while the host kept sending
     * (issue #10). Frames queued since the last output, and when that was.
     */
    private val queuedSinceOutput = AtomicInteger(0)
    @Volatile private var lastOutputNanos = 0L
    /** When the first frame since the decoder last showed one was queued. */
    @Volatile private var firstQueuedNanos = 0L
    /**
     * Which decoder to build and when to try the video chip again: 0 = the device's hardware
     * decoder with low-latency hints, 1 = the same without the hints (they are exactly the kind of
     * thing a decoder can accept and then misbehave on), 2 = Android's software decoder, which is
     * slow at tablet resolutions but decodes anything. The rules live in [DecoderLadder]; every
     * call to it is made under its own lock, from the receive, render and stream-size threads.
     */
    private val ladder = DecoderLadder(
        now = { System.nanoTime() / 1_000_000L },
        log = { e, d -> DecoderLog.event(e, d) },
    ).also { l -> l.onPictureOnSoftware = { on -> onSoftwareDecoding?.invoke(on) } }
    private val decoderTier: Int get() = ladder.tier
    /** The decoder in use is a software one (picked by tier, confirmed by the codec's own info). */
    @Volatile private var codecIsSoftware = false
    /** Pixels the decoder in use was configured for (the stream's size once known, else the screen's). */
    @Volatile private var configuredPixels = 0L

    /**
     * The decoder in use has had the stream's setup info (SPS/PPS), from a config packet or inside
     * a keyframe. Until then it cannot show anything, and that silence is not the chip failing:
     * on 18 Dec a decoder rebuilt mid-stream got only follow-on frames, showed nothing, and the
     * silence pushed the tablet onto the software decoder for good (record 114).
     */
    @Volatile private var decoderHasConfig = false
    /**
     * Fired with true when the picture on screen starts coming from the software decoder, and
     * with false once the video chip has shown [DecoderLadder.FRAMES_FOR_SUCCESS] frames in a row
     * again. Follows the frames actually shown, not the tier the next decoder will be built at, so
     * the note says what is on screen (record 135).
     */
    var onSoftwareDecoding: ((Boolean) -> Unit)? = null
    /**
     * Test-only failure, read from the `debug.uscreen.fake_hw` system property each time a
     * decoder is built. Only `adb shell setprop` can set a debug.* property, so a user never hits
     * it. "stall": the hardware decoder's frames are thrown away unseen; "stuck": it never frees an
     * input buffer; "refuse": it refuses to start; "slow<ms>", e.g. "slow300": once a second it
     * frees no input buffer for that many milliseconds; "pts<seconds>": every timestamp starts that
     * many seconds on (both record 135). Software decoding is never affected by the first four.
     */
    @Volatile private var fakeHw = ""
    /** From a "slow<ms>" test switch, else 0. */
    @Volatile private var fakeSlowMs = 0L
    /** When the current slow spell of the test switch began (receive thread only). */
    private var fakeSlowSinceNanos = 0L
    /** Why the decoder that failCodec reported failed, for the log. */
    @Volatile private var failedReason = ""

    // Counters for the log, since the app started.
    @Volatile private var builtThisRun = 0
    @Volatile private var releasedThisRun = 0
    @Volatile private var resetsThisRun = 0
    @Volatile private var stallsThisRun = 0
    @Volatile private var stucksThisRun = 0
    @Volatile private var codecBuiltNanos = 0L
    @Volatile private var codecShown = 0L

    /**
     * Sequence number ↔ presentation timestamp. The host's sequence number
     * rides in the PTS so the render callback can identify the frame, but a
     * PTS that advances by one microsecond per frame is not a timestamp any
     * decoder has seen before, and some treat it as the frame being late.
     * Ten milliseconds a step is monotonic, plausible, and still divides out.
     */
    private fun ptsFor(seq: Int): Long = (seq.toLong() and 0xFFFFFFFFL) * PTS_STEP_US + fakePtsOffsetUs
    /** Inverse of `ptsFor`: the sequence number carried by a presentation timestamp. */
    private fun seqFromPts(pts: Long): Int = ((pts - fakePtsOffsetUs) / PTS_STEP_US).toInt()
    /**
     * From the test switch "pts<seconds>", e.g. "pts50000" (record 135): every timestamp starts
     * that far on, as if the laptop's stream had run for that long. Else 0.
     */
    @Volatile private var fakePtsOffsetUs = 0L

    // PLATFORM(android): picks a software decoder by MediaCodecList names
    /** The software decoder for the current codec, the last tier of decoder fallback. */
    private fun softwareDecoderName(): String =
        if (mimeType == MIME_TYPE_HEVC) "c2.android.hevc.decoder" else "c2.android.avc.decoder"

    /**
     * seq → nanoTime the frame finished arriving, so the render callback can
     * report how much of the end-to-end latency was spent on this device
     * rather than on the wire. Bounded and cheap: a plain ring, since frames
     * are rendered in the order they arrive.
     */
    private val arrivalSeq = IntArray(ARRIVAL_RING)
    private val arrivalNanos = LongArray(ARRIVAL_RING)
    @Volatile private var arrivalWrite = 0

    /**
     * Splits the on-device time into "decoder produced the frame" and "the
     * compositor put it on screen". Without this the two are indistinguishable,
     * and they call for completely different fixes — decoder settings versus
     * refresh rate and composition path.
     */
    private val releaseNanos = LongArray(ARRIVAL_RING)
    private var decodeSumUs = 0L
    private var presentSumUs = 0L
    private var splitCount = 0
    private var lastSplitLogNanos = 0L
    /** This 5 s window's decode times (µs), for p95 and max in the decoder log. */
    private val decodeWindow = IntArray(1024)
    private var decodeWindowCount = 0
    /** Running decode total for the one-minute summary. */
    @Volatile private var minuteDecodeSumUs = 0L
    @Volatile private var minuteDecodeCount = 0

    /** Records when the decoder released frame [seq], searching the ring from the newest entry. */
    private fun noteReleased(seq: Int) {
        for (n in 0 until ARRIVAL_RING) {
            val i = (arrivalWrite - 1 - n + ARRIVAL_RING * 2) % ARRIVAL_RING
            if (arrivalSeq[i] == seq) {
                releaseNanos[i] = System.nanoTime()
                return
            }
        }
    }

    /**
     * Records when frame [seq] finished arriving; the index wraps at a multiple of the ring size so the modulo lookups stay valid.
     */
    private fun noteArrival(seq: Int) {
        val i = arrivalWrite % ARRIVAL_RING
        arrivalSeq[i] = seq
        arrivalNanos[i] = System.nanoTime()
        // Wrapped at a multiple of the ring so the lookups' modulo arithmetic
        // stays valid; unbounded, it would go negative after 2^31 frames and
        // index the arrays out of range.
        arrivalWrite = (arrivalWrite + 1) % (ARRIVAL_RING * 1024)
    }

    /** Microseconds between the frame arriving and it being on screen, or -1. */
    private fun decodeMicrosFor(seq: Int): Int {
        for (n in 0 until ARRIVAL_RING) {
            val i = (arrivalWrite - 1 - n + ARRIVAL_RING * 2) % ARRIVAL_RING
            if (arrivalSeq[i] == seq && arrivalNanos[i] != 0L) {
                val now = System.nanoTime()
                val total = ((now - arrivalNanos[i]) / 1000L)
                    .coerceIn(0L, Int.MAX_VALUE.toLong()).toInt()

                // Attribute the time: decode = arrival → buffer released,
                // present = released → actually on screen (composition+vsync).
                val rel = releaseNanos[i]
                if (rel > arrivalNanos[i]) {
                    val decodeUs = (rel - arrivalNanos[i]) / 1000L
                    decodeSumUs += decodeUs
                    minuteDecodeSumUs += decodeUs
                    minuteDecodeCount++
                    if (decodeWindowCount < decodeWindow.size) {
                        decodeWindow[decodeWindowCount++] = decodeUs.coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
                    }
                    presentSumUs += (now - rel) / 1000L
                    splitCount++
                    if (now - lastSplitLogNanos > 5_000_000_000L && splitCount > 0) {
                        Log.i(
                            TAG,
                            "on-device split: decode ${decodeSumUs / splitCount / 1000.0}ms " +
                                "present ${presentSumUs / splitCount / 1000.0}ms " +
                                "($splitCount frames)"
                        )
                        val sorted = decodeWindow.copyOf(decodeWindowCount).also { it.sort() }
                        if (sorted.isNotEmpty()) {
                            DecoderLog.stats(
                                "tier $decoderTier decode avg ${decodeSumUs / splitCount / 1000.0} " +
                                    "p95 ${sorted[(sorted.size * 95 / 100).coerceAtMost(sorted.size - 1)] / 1000.0} " +
                                    "max ${sorted.last() / 1000.0} present ${presentSumUs / splitCount / 1000.0} ms, " +
                                    "$splitCount frames"
                            )
                        }
                        decodeWindowCount = 0
                        lastSplitLogNanos = now
                        decodeSumUs = 0; presentSumUs = 0; splitCount = 0
                    }
                }
                return total
            }
        }
        return -1
    }

    /** Initial decoder format hint; the decoder adapts to the SPS anyway. */
    @Volatile var formatWidth = 1920
    @Volatile var formatHeight = 1080

    /** The real picture size, from the decoder's output crop; 0 until the first frame says. */
    @Volatile private var streamW = 0
    @Volatile private var streamH = 0
    /** The input size the sharpen pass was built for at the last setup (0 when it is off). */
    @Volatile private var sharpenInW = 0
    @Volatile private var sharpenInH = 0
    /** Set when the GL pass could not start on this device; stops a rebuild loop. */
    @Volatile private var sharpenBroken = false

    /** Frame rate the host is configured to send, used to size decoder hints. */
    @Volatile var streamFps = Prefs.DEFAULT_FPS

    // Stats
    private val frameCounter = AtomicInteger(0)
    private val byteCounter = AtomicLong(0)
    @Volatile var currentFps = 0f; private set
    @Volatile var currentMbps = 0f; private set

    private val surfaceReady = AtomicBoolean(false)
    /** Size of the SurfaceView in pixels, to tell whether the stream is smaller than the screen. */
    @Volatile private var outputPixels = 0L
    /** Upscale and sharpen pass between the decoder and the screen, when one is running (record 119). */
    private var sharpen: SharpenRenderer? = null
    /** The owner's choice from Settings: true = sharpen a stream smaller than the screen. */
    @Volatile var sharpenWanted = true
    private val pendingSurface = AtomicReference<Surface?>(null)

    /**
     * Recreated on every [start].
     *
     * These must NOT be `val`s initialised once: [stop] cancels the job, and a
     * cancelled [SupervisorJob] stays cancelled forever, so every later
     * `scope.launch {}` returns an already-dead coroutine whose body never
     * runs. That is what left the tablet on a black screen after the app had
     * been backgrounded once — the only cure was force-stopping it.
     */
    private var job: Job? = null
    private var scope: CoroutineScope? = null

    /**
     * Provide the surface to decode onto; decoding starts once it is valid.
     */
    fun setSurface(surfaceView: SurfaceView) {
        val surface = surfaceView.holder.surface
        if (surface == null || !surface.isValid) {
            Log.w(TAG, "Surface not ready yet")
            return
        }
        pendingSurface.set(surface)
        outputPixels = surfaceView.width.toLong() * surfaceView.height.toLong()
        surfaceReady.set(true)
        Log.i(TAG, "Surface stored, ready for codec setup")

        synchronized(this) {
            if (mediaCodec == null && surfaceReady.get()) {
                setupCodec(surface)
            }
        }
    }

    /**
     * The surface backing the decoder is going away. Release the codec here
     * rather than letting it keep rendering into a destroyed surface, which
     * throws from the render thread on the way to the background.
     */
    fun onSurfaceDestroyed() {
        surfaceReady.set(false)
        pendingSurface.set(null)
        releaseCodec("surface gone")
    }

    // PLATFORM(android): MediaCodec; KEY_LOW_LATENCY needs Android 11 (API 30), and vendor-specific keys cover some Samsung decoders
    /**
     * Creates and starts the decoder for the current codec and size on [surface], returning false if that failed; the decoder tier chooses between hardware low-latency, hardware and software.
     */
    private fun setupCodec(surface: Surface, reason: String = "surface ready"): Boolean {
        var created: MediaCodec? = null
        fakeHw = readFakeHw()
        fakePtsOffsetUs = if (fakeHw.startsWith("pts")) (fakeHw.removePrefix("pts").toLongOrNull()?.coerceIn(0L, 1_000_000L) ?: 0L) * 1_000_000L else 0L
        fakeSlowMs = if (fakeHw.startsWith("slow")) fakeHw.removePrefix("slow").toLongOrNull()?.coerceIn(0L, 10_000L) ?: 0L else 0L
        decoderHasConfig = false
        // The stream's own size once a decoder has reported it, else the screen's as a guess.
        // At 2560x1600 and 90 fps this tablet's chip refuses the low-latency setup (error 1100,
        // "failed to get real time resource"); at the stream's 1472x920 it accepts it (record 135).
        val known = streamW > 0 && streamH > 0
        val cfgW = if (known) streamW else formatWidth
        val cfgH = if (known) streamH else formatHeight
        configuredPixels = cfgW.toLong() * cfgH.toLong()
        try {
            val format = MediaFormat.createVideoFormat(mimeType, cfgW, cfgH)
            // Follow the stream's real frame rate rather than a hardcoded
            // guess: telling the decoder 90 when the host sends 60 skews its
            // internal pacing and power/clock decisions.
            format.setInteger(MediaFormat.KEY_FRAME_RATE, streamFps)
            format.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1)

            // State the colour space explicitly rather than relying on the SPS
            // alone. A/B measured: no latency cost either way, and being
            // explicit means the decoder cannot guess wrong.
            try {
                format.setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED)
                format.setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709)
                format.setInteger(MediaFormat.KEY_COLOR_TRANSFER, MediaFormat.COLOR_TRANSFER_SDR_VIDEO)
            } catch (_: Exception) {}

            // Low latency flags (safe to set, ignored if unsupported) — unless
            // this decoder has already stalled on them, see lowLatencyHints.
            if (decoderTier == 0) {
                if (android.os.Build.VERSION.SDK_INT >= 30) {
                    try {
                        format.setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
                    } catch (_: Exception) {}
                    try {
                        // KEY_LATENCY: 0 requests immediate presentation with zero frame buffer delay
                        format.setInteger(MediaFormat.KEY_LATENCY, 0)
                    } catch (_: Exception) {}
                }
                try {
                    format.setInteger("low-latency", 1)
                } catch (_: Exception) {}
                try {
                    format.setInteger("latency", 0)
                } catch (_: Exception) {}
                try {
                    // Instruct decoder to drop delayed/buffered B-frames immediately
                    format.setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0)
                } catch (_: Exception) {}
                try {
                    // Realtime priority: tells Android framework and Codec2 to prioritize
                    // frame scheduling over power saving.
                    format.setInteger(MediaFormat.KEY_PRIORITY, 0)
                } catch (_: Exception) {}
                try {
                    // Operating rate: request the target stream rate without exceeding hardware
                    // limits on high-resolution displays (e.g. 2560x1600 / 2880x1800).
                    format.setInteger(MediaFormat.KEY_OPERATING_RATE, streamFps)
                } catch (_: Exception) {}
                try {
                    // Samsung Exynos low-latency decoder mode
                    format.setInteger("vendor.sec-ext-dec-low-latency.enable", 1)
                } catch (_: Exception) {}
                try {
                    format.setInteger("vendor.sec-dec-low-latency.enable", 1)
                } catch (_: Exception) {}
                try {
                    // Qualcomm Snapdragon low-latency decoder mode
                    format.setInteger("vendor.qti-ext-dec-low-latency.enable", 1)
                } catch (_: Exception) {}
                try {
                    // Realtek / MediaTek low-latency decoder mode
                    format.setInteger("vendor.rtc-ext-dec-low-latency.enable", 1)
                } catch (_: Exception) {}
            } else {
                Log.w(TAG, "Configuring decoder without low-latency hints")
            }
            queuedSinceOutput.set(0)
            lastOutputNanos = System.nanoTime()

            val codec = try {
                if (decoderTier >= 2) MediaCodec.createByCodecName(softwareDecoderName())
                else MediaCodec.createDecoderByType(mimeType)
            } catch (e: Exception) {
                Log.w(TAG, "Software decoder unavailable, using the device default", e)
                MediaCodec.createDecoderByType(mimeType)
            }
            created = codec
            codecIsSoftware = decoderTier >= DecoderLadder.SOFTWARE || isSoftwareCodec(codec)
            Log.i(TAG, "Decoder ${codec.name} for $mimeType, tier $decoderTier")
            builtThisRun++
            DecoderLog.event(
                "create",
                "${codec.name} $mimeType ${cfgW}x$cfgH@$streamFps tier $decoderTier " +
                    "(${if (codecIsSoftware) "software" else "video chip"}${if (known) ", stream size" else ", screen size"}) " +
                    "($reason), #$builtThisRun this run, #${DecoderLog.countCreated()} since boot" +
                    (if (fakeHw.isNotEmpty()) ", test switch fake_hw=$fakeHw" else "")
            )
            if (fakeHw == "refuse" && decoderTier < 2) {
                throw IllegalStateException("test switch debug.uscreen.fake_hw=refuse")
            }
            // A stream smaller than the screen goes through the sharpen pass, which then draws
            // onto the SurfaceView; otherwise the decoder draws onto it directly as before.
            // formatWidth/formatHeight is only the screen-size hint; the real stream size is known
            // once the decoder's first output format arrives (see INFO_OUTPUT_FORMAT_CHANGED).
            val sharpenMode = effectiveSharpenMode()
            val inW = streamW
            val inH = streamH
            sharpenInW = 0
            sharpenInH = 0
            val target = if (sharpenMode != SharpenRenderer.MODE_OFF && inW > 0 && inH > 0 &&
                inW.toLong() * inH.toLong() < outputPixels
            ) {
                sharpen = SharpenRenderer.create(surface, inW, inH, sharpenMode)
                if (sharpen != null) { sharpenInW = inW; sharpenInH = inH } else sharpenBroken = true
                sharpen?.inputSurface ?: surface
            } else surface
            DecoderLog.event(
                "sharpen",
                if (sharpen != null) "${SharpenRenderer.modeName(sharpenMode)} ${inW}x$inH to the screen"
                else "off (${SharpenRenderer.modeName(sharpenMode)} asked, stream ${inW}x$inH, screen $outputPixels px)"
            )
            codec.configure(format, target, null, 0)
            codec.setVideoScalingMode(MediaCodec.VIDEO_SCALING_MODE_SCALE_TO_FIT)

            // Fires when a frame has actually reached the output surface —
            // the true "it is on screen" moment, rather than the earlier
            // moment we handed the buffer back. The host's sequence number
            // rides along as the presentation timestamp.
            val cbThread = HandlerThread("uscreen-frame-cb").apply { start() }
            frameCallbackThread = cbThread
            codec.setOnFrameRenderedListener({ _, presentationTimeUs, _ ->
                if (renderedCount.incrementAndGet() % ACK_EVERY == 0L) {
                    val seq = seqFromPts(presentationTimeUs)
                    onFrameRendered?.invoke(seq, decodeMicrosFor(seq))
                }
            }, Handler(cbThread.looper))

            codec.start()
            if (decoderTier == 0 && android.os.Build.VERSION.SDK_INT >= 30) {
                try {
                    val bundle = android.os.Bundle().apply {
                        putInt(MediaCodec.PARAMETER_KEY_LOW_LATENCY, 1)
                    }
                    codec.setParameters(bundle)
                    Log.i(TAG, "Applied PARAMETER_KEY_LOW_LATENCY=1 to codec runtime parameters")
                } catch (e: Exception) {
                    Log.w(TAG, "Could not set PARAMETER_KEY_LOW_LATENCY", e)
                }
            }
            mediaCodec = codec
            codecAlive = true
            codecBuiltNanos = System.nanoTime()
            codecShown = 0L
            startOutputThread(codec)
            Log.i(TAG, "Codec configured and started with surface")
            return true
        } catch (e: Exception) {
            Log.e(TAG, "Failed to setup codec", e)
            // CodecException's message is often empty; the code and the
            // vendor's diagnostic string are what say why (#10).
            if (e is MediaCodec.CodecException) {
                Log.e(TAG, "Codec error ${e.errorCode} (${e.diagnosticInfo}), " +
                    "transient=${e.isTransient} recoverable=${e.isRecoverable}")
            }
            // A decoder that was created but refused its configuration still
            // holds one of the chip's few hardware instances. Retrying every
            // half second without releasing it used the rest up, so a single
            // refusal became permanent.
            DecoderLog.event("configure_failed", "${created?.name ?: "no decoder"} tier $decoderTier: ${describe(e)}")
            try { created?.release() } catch (_: Exception) {}
            sharpen?.release()
            sharpen = null
            frameCallbackThread?.quitSafely()
            frameCallbackThread = null
            // Step down the same ladder a stalling decoder does, instead of
            // asking for the refused configuration again forever — the video
            // socket is only opened once a decoder exists, so that loop kept
            // the app on "Waiting for the host" with nothing in the host log
            // (#10: a Tab S10 FE+ at 2880x1800, 90 fps, where the low-latency
            // hints ask for an operating rate of 180).
            synchronized(ladder) {
                ladder.onRefused(configuredPixels, "decoder refused its configuration at ${cfgW}x$cfgH")
            }
            Log.w(TAG, "Decoder refused its configuration — retrying at tier $decoderTier")
            return false
        }
    }

    /**
     * Dedicated render thread: drains decoded frames and releases them to the
     * surface as soon as they're ready, independent of network reads. This is
     * what keeps the display latency at "one frame", not "one network stall".
     */
    private fun startOutputThread(codec: MediaCodec) {
        outputThread = Thread({
            val info = MediaCodec.BufferInfo()
            var rendered = 0L
            while (codecAlive) {
                try {
                    val index = codec.dequeueOutputBuffer(info, 10_000) // 10ms
                    if (index >= 0) {
                        if (fakeHw == "stall" && decoderTier < 2) {
                            // Test switch: the frame is decoded but never shown, so the real
                            // output-stall path sees exactly what it saw on 18 Dec.
                            codec.releaseOutputBuffer(index, false)
                            continue
                        }
                        val seq = seqFromPts(info.presentationTimeUs)
                        codec.releaseOutputBuffer(index, true)
                        codecShown++
                        decoderHasConfig = true
                        lastOutputNanos = System.nanoTime()
                        queuedSinceOutput.set(0)
                        // One frame out is not recovery: a decoder that only ever produces
                        // keyframes shows exactly one frame per restart. Thirty in a row is; the
                        // ladder counts them, ends a try of the chip and clears the note.
                        synchronized(ladder) { ladder.onFrameShown(codecIsSoftware) }
                        noteReleased(seq)
                        frameCounter.incrementAndGet()
                        rendered++
                        if (rendered <= 2) Log.i(TAG, "Rendered output frame #$rendered")
                    } else if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                        Log.i(TAG, "Decoder output format: ${codec.outputFormat}")
                        noteStreamSize(codec.outputFormat)
                    }
                } catch (e: Exception) {
                    failCodec(codec, e)
                    break
                }
            }
        }, "uscreen-render").apply {
            priority = Thread.MAX_PRIORITY
            start()
        }
    }

    /**
     * A decoder died under us (vendor decoders report fatal native errors in several shapes).
     * Mark it failed and close the socket so the receive coroutine wakes up; that coroutine owns
     * recovery because the render thread must never try to join itself in [releaseCodec].
     */
    private fun failCodec(codec: MediaCodec, error: Exception) {
        synchronized(this) {
            // A surface teardown or an old render thread must not invalidate the replacement
            // decoder or close its new connection.
            if (!codecAlive || mediaCodec !== codec) return
            Log.w(TAG, "Decoder failed; reconnecting at the next fallback tier", error)
            failedReason = describe(error)
            DecoderLog.event("codec_error", "${codec.name} tier $decoderTier: $failedReason")
            failedCodec.set(codec)
            try { socket?.close() } catch (_: Exception) {}
        }
    }

    /**
     * Launch the connect/receive loop and the once-a-second FPS and bitrate counter. Idempotent.
     */
    fun start() {
        synchronized(this) {
            if (isRunning) return
            isRunning = true
            // Fresh job/scope per start — see the field docs.
            val newJob = SupervisorJob()
            val newScope = CoroutineScope(Dispatchers.IO + newJob)
            job = newJob
            scope = newScope

            newScope.launch {
                connectAndReceive()
            }

            newScope.launch {
                var seconds = 0
                while (isRunning) {
                    delay(1000)
                    currentFps = frameCounter.getAndSet(0).toFloat()
                    currentMbps = byteCounter.getAndSet(0) * 8f / 1_000_000f
                    if (++seconds % 60 == 0) logSummary()
                }
            }
        }
    }

    /**
     * The receive loop: waits for a surface, honours the battery-saver pause, sets up the decoder (stepping down a tier after a failure), connects to the host, and reads packets until stopped.
     */
    private suspend fun connectAndReceive() {
        while (isRunning) {
            try {
                // Wait for surface to be ready before connecting
                while (isRunning && !surfaceReady.get()) {
                    Log.d(TAG, "Waiting for surface...")
                    delay(200)
                }
                if (!isRunning) return

                // Battery saver gave up on the host: stay quiet until the user retries.
                if (!autoRetry) {
                    delay(250)
                    continue
                }

                // Ensure codec is set up
                val codecReady = synchronized(this@VideoReceiver) {
                    val failed = failedCodec.getAndSet(null)
                    if (failed != null && mediaCodec === failed) {
                        // Step down a decoder tier (hardware low-latency -> hardware -> software).
                        synchronized(ladder) { ladder.onCodecFailed("decoder failed: $failedReason") }
                        releaseCodec("decoder failed")
                    }
                    if (mediaCodec == null) {
                        val surface = pendingSurface.get()
                        if (surface != null && surface.isValid) {
                            setupCodec(surface, "connect")
                        } else {
                            false
                        }
                    } else {
                        true
                    }
                }
                if (!codecReady) {
                    Log.w(TAG, "Codec/surface not ready, retrying...")
                    delay(500)
                    continue
                }

                Log.i(TAG, "Connecting to $host:$port...")
                socket = Socket(host, port).apply {
                    tcpNoDelay = true
                    soTimeout = 10000 // 10s read timeout
                    // Small on purpose. A 1 MB receive buffer let the host run
                    // ahead and park whole frames here, where they are pure
                    // delay that neither side can see or skip past. Keeping it
                    // shallow pushes backpressure back to the host, which does
                    // know how to drop stale frames.
                    receiveBufferSize = 128 * 1024
                }
                inputStream = socket?.getInputStream()
                token?.let { t ->
                    socket?.getOutputStream()?.apply {
                        write(t.toByteArray(Charsets.US_ASCII))
                        flush()
                    }
                }
                Log.i(TAG, "Connected to video stream")

                val sizeHeader = ByteArray(4)
                // Reused across frames to avoid 60 allocations/s of multi-MB arrays
                var packetBuf = ByteArray(512 * 1024)
                var firstFrame = true

                receiveLoop@ while (isRunning) {
                    if (maybeRetryHardware()) break@receiveLoop
                    val codec = mediaCodec ?: break

                    readExact(inputStream!!, sizeHeader, 4)

                    val frameSize = ((sizeHeader[0].toInt() and 0xFF) shl 24) or
                            ((sizeHeader[1].toInt() and 0xFF) shl 16) or
                            ((sizeHeader[2].toInt() and 0xFF) shl 8) or
                            (sizeHeader[3].toInt() and 0xFF)

                    if (frameSize <= 1 || frameSize > MAX_FRAME_SIZE + 1) {
                        Log.w(TAG, "Invalid packet size: $frameSize, reconnecting")
                        DecoderLog.event("reconnect", "invalid packet size $frameSize")
                        break // Reconnect
                    }

                    if (packetBuf.size < frameSize) {
                        packetBuf = ByteArray(frameSize + frameSize / 2)
                    }
                    readExact(inputStream!!, packetBuf, frameSize)
                    byteCounter.addAndGet(frameSize.toLong())

                    val packetType = packetBuf[0].toInt() and 0xFF
                    when (packetType) {
                        PACKET_TYPE_CONFIG -> {
                            val payloadSize = frameSize - 1
                            Log.i(TAG, "Received codec config: ${payloadSize}B")
                            feedDecoder(codec, packetBuf, 1, payloadSize, true, 0L)
                        }
                        PACKET_TYPE_FRAME -> {
                            if (frameSize <= FRAME_HEADER_SIZE) {
                                Log.w(TAG, "Truncated frame packet: $frameSize, reconnecting")
                                DecoderLog.event("reconnect", "truncated frame packet $frameSize")
                                break@receiveLoop
                            }
                            // 4-byte big-endian sequence number after the type
                            // byte, carried through the decoder as the
                            // presentation timestamp and echoed to the host.
                            val seq = ((packetBuf[1].toInt() and 0xFF) shl 24) or
                                    ((packetBuf[2].toInt() and 0xFF) shl 16) or
                                    ((packetBuf[3].toInt() and 0xFF) shl 8) or
                                    (packetBuf[4].toInt() and 0xFF)
                            if (firstFrame) {
                                firstFrame = false
                                if (attemptsSinceLive > 0) {
                                    DecoderLog.event("live", "picture back after $attemptsSinceLive failed tries, tier $decoderTier")
                                }
                                attemptsSinceLive = 0
                                onConnected?.invoke()
                            }
                            noteArrival(seq)
                            feedDecoder(
                                codec, packetBuf, FRAME_HEADER_SIZE,
                                frameSize - FRAME_HEADER_SIZE, false,
                                ptsFor(seq)
                            )
                        }
                        PACKET_TYPE_HOST_SHUTDOWN -> {
                            // Not an instant "Host Offline": the host may be restarting. The link
                            // watchdog in the activity decides after two minutes of failures.
                            Log.i(TAG, "Host announced shutdown — retrying every ${ReconnectPolicy.RETRY_INTERVAL_MS} ms")
                            DecoderLog.event("reconnect", "host announced shutdown")
                            onDisconnected?.invoke()
                            onDiagnosticUpdate?.invoke("The host is shutting down. Reconnecting…")
                            delay(ReconnectPolicy.RETRY_INTERVAL_MS)
                            break@receiveLoop
                        }
                        else -> {
                            Log.w(TAG, "Unknown packet type: $packetType, reconnecting")
                            DecoderLog.event("reconnect", "unknown packet type $packetType")
                            break@receiveLoop
                        }
                    }
                }
            } catch (e: java.io.EOFException) {
                if (isRunning) {
                    Log.i(TAG, "Stream ended (server closed)")
                    noteDisconnect("stream ended (laptop closed it)")
                    onDisconnected?.invoke()
                    onDiagnosticUpdate?.invoke("Stream closed by host daemon.")
                    delay(ReconnectPolicy.retryDelayMs(attemptsSinceLive++))
                }
            } catch (e: java.net.SocketTimeoutException) {
                if (isRunning) {
                    Log.w(TAG, "Stream read timeout, reconnecting")
                    noteDisconnect("no data for 10 s")
                    onDisconnected?.invoke()
                    onDiagnosticUpdate?.invoke("USB connected, but no data received. Is the cable loose? Try a different port.")
                    delay(ReconnectPolicy.retryDelayMs(attemptsSinceLive++))
                }
            } catch (e: java.net.ConnectException) {
                if (isRunning) {
                    Log.w(TAG, "Connection refused: ${e.message}")
                    noteDisconnect("connection refused")
                    onDisconnected?.invoke()
                    onDiagnosticUpdate?.invoke("Connection refused: no link to your PC yet. Retrying…")
                    delay(ReconnectPolicy.retryDelayMs(attemptsSinceLive++))
                }
            } catch (e: Exception) {
                if (isRunning) {
                    Log.e(TAG, "Stream error: ${e.message}")
                    noteDisconnect("stream error: ${e.message}")
                    onDisconnected?.invoke()
                    onDiagnosticUpdate?.invoke(e.message ?: "Connection error")
                    delay(ReconnectPolicy.retryDelayMs(attemptsSinceLive++))
                }
            } finally {
                try {
                    socket?.close()
                } catch (_: Exception) {}
                socket = null
                inputStream = null
            }
        }
    }

    /**
     * Queue one access unit into the decoder. Never silently drops frames:
     * a dropped P-frame corrupts the picture until the next keyframe. If no
     * input buffer frees up within ~200ms the codec is genuinely stuck and we
     * reset it instead.
     */
    private fun feedDecoder(
        codec: MediaCodec, data: ByteArray, offset: Int, size: Int,
        isConfig: Boolean, presentationTimeUs: Long
    ) {
        try {
            val waitStart = System.nanoTime()
            // How long this decoder may go without freeing an input buffer (record 135: was a
            // flat 200 ms, which a chip that was only slow late in a session kept crossing).
            val limitMs = synchronized(ladder) { ladder.stuckLimitMs(codecShown) }
            // Test switch "slow<ms>" (record 135): once a second the chip frees no input buffer
            // for that long, as the real chip did late in a long session on 25 and 26 Dec.
            if (fakeSlowMs > 0 && !isConfig && !codecIsSoftware && waitStart - fakeSlowSinceNanos >= 1_000_000_000L) {
                fakeSlowSinceNanos = waitStart
            }
            while (true) {
                val inSlowSpell = fakeSlowMs > 0 && !isConfig && !codecIsSoftware &&
                    System.nanoTime() - fakeSlowSinceNanos < fakeSlowMs * 1_000_000L
                val inputIndex = if ((fakeHw == "stuck" && decoderTier < 2 || inSlowSpell) && !isConfig) {
                    Thread.sleep(20) // test switch: as if no input buffer came free
                    -1
                } else {
                    codec.dequeueInputBuffer(20_000) // 20ms
                }
                if (inputIndex >= 0) {
                    val inputBuffer = codec.getInputBuffer(inputIndex) ?: return
                    inputBuffer.clear()
                    inputBuffer.put(data, offset, size)

                    val flags = if (isConfig) MediaCodec.BUFFER_FLAG_CODEC_CONFIG else 0
                    // The host's sequence number rides in the presentation
                    // timestamp so the render callback can identify the frame.
                    codec.queueInputBuffer(
                        inputIndex,
                        0,
                        size,
                        presentationTimeUs,
                        flags
                    )
                    if (isConfig) {
                        decoderHasConfig = true
                    } else if (!decoderHasConfig && hasParameterSets(data, offset, size, mimeType == MIME_TYPE_HEVC)) {
                        decoderHasConfig = true
                        queuedSinceOutput.set(0)
                    }
                    if (!isConfig) {
                        val queued = queuedSinceOutput.incrementAndGet()
                        if (queued == 1) firstQueuedNanos = System.nanoTime()
                        // Silence is counted from the first frame the decoder
                        // was given, not from when it was created. After a
                        // reconnect on a still screen the host sends only a
                        // keepalive at 5 fps and a keyframe once per GOP —
                        // twelve seconds at that rate — so a fresh decoder
                        // sat idle for seconds before its first frame, and
                        // the moment the fourth arrived it looked like it had
                        // been stalled all that time. It restarted, the
                        // socket closed, the host waited for the next keyframe
                        // again, and the picture flashed forever (#26).
                        val silentNs = System.nanoTime() - firstQueuedNanos
                        if (!decoderHasConfig && queued >= 30 && silentNs > 3_000_000_000L) {
                            // Fix 1 (record 114): frames with no setup info can't be shown by
                            // any decoder, so this is not a stall. Reconnect, and the laptop
                            // sends the setup info and a keyframe.
                            DecoderLog.event("no_setup_info", "$queued frames in ${silentNs / 1_000_000} ms without setup info, reconnecting")
                            resetCodec("no setup info")
                            try { socket?.close() } catch (_: Exception) {}
                        } else if (decoderHasConfig && queued >= 4 && silentNs > 1_500_000_000L) {
                            synchronized(ladder) {
                                ladder.onStall("took $queued frames and showed none in ${silentNs / 1_000_000} ms")
                            }
                            stallsThisRun++
                            Log.w(
                                TAG,
                                "Decoder took $queued frames and showed none in " +
                                    "${silentNs / 1_000_000} ms — restarting as " +
                                    when (decoderTier) {
                                        0 -> "the hardware decoder"
                                        1 -> "the hardware decoder without low-latency hints"
                                        else -> "the software decoder"
                                    }
                            )
                            // A fresh decoder needs the codec config and a
                            // keyframe again, and the host sends both to a
                            // client that (re)connects — so drop the socket
                            // too, and let the read loop come back.
                            resetCodec("output stall")
                            try { socket?.close() } catch (_: Exception) {}
                        }
                    }
                    return
                }
                val waitedMs = (System.nanoTime() - waitStart) / 1_000_000L
                if (waitedMs >= limitMs) {
                    // Fix 1 (record 114): this used to rebuild the decoder and carry on with the
                    // same connection, so the new decoder only ever got follow-on frames it could
                    // not decode, sat silent, and that silence was taken for the chip failing.
                    // Reconnecting makes the laptop send the setup info and a keyframe first.
                    Log.w(TAG, "Decoder stuck for $waitedMs ms — resetting codec and reconnecting")
                    stucksThisRun++
                    synchronized(ladder) {
                        DecoderLog.event(
                            "stuck",
                            "${codec.name} gave no input buffer for $waitedMs ms (limit $limitMs, " +
                                "$codecShown frames shown), ${ladder.stucksInWindow + 1} in 20 s, tier $decoderTier"
                        )
                        // A chip that keeps refusing input is failing, reset or not.
                        if (ladder.onStuck(codecShown)) stallsThisRun++
                    }
                    resetCodec("stuck")
                    try { socket?.close() } catch (_: Exception) {}
                    return
                }
            }
        } catch (e: IllegalStateException) {
            // CodecException is an IllegalStateException too. Some vendors report a fatal
            // native error as a plain released-state exception.
            failCodec(codec, e)
        } catch (e: Exception) {
            Log.w(TAG, "Decoder feed error", e)
        }
    }

    /** Tear the decoder down without touching the surface or the socket. */
    private fun releaseCodec(reason: String = "released") {
        synchronized(this) {
            codecAlive = false
            outputThread?.join(500)
            outputThread = null
            mediaCodec?.let {
                releasedThisRun++
                val name = try { it.name } catch (_: Exception) { "decoder" }
                DecoderLog.event(
                    "release",
                    "$name ($reason) after ${(System.nanoTime() - codecBuiltNanos) / 1_000_000_000L} s, " +
                        "$codecShown frames shown"
                )
                try { it.stop() } catch (_: Exception) {}
                try { it.release() } catch (_: Exception) {}
            }
            mediaCodec = null
            // After the decoder: it must stop drawing into the pass's surface first.
            sharpen?.release()
            sharpen = null
            frameCallbackThread?.quitSafely()
            frameCallbackThread = null
        }
    }

    /**
     * The decoder told us the real picture size. When the sharpen choice for that size differs
     * from what the decoder was built with (on vs off, or a different input size), rebuild once.
     * Runs on the output thread, so the rebuild goes to its own thread.
     */
    private fun noteStreamSize(fmt: MediaFormat) {
        val w = try {
            if (fmt.containsKey("crop-right")) fmt.getInteger("crop-right") - fmt.getInteger("crop-left") + 1
            else fmt.getInteger(MediaFormat.KEY_WIDTH)
        } catch (_: Exception) { return }
        val h = try {
            if (fmt.containsKey("crop-bottom")) fmt.getInteger("crop-bottom") - fmt.getInteger("crop-top") + 1
            else fmt.getInteger(MediaFormat.KEY_HEIGHT)
        } catch (_: Exception) { return }
        if (w <= 0 || h <= 0) return
        streamW = w
        streamH = h
        val mode = effectiveSharpenMode()
        val wanted = !sharpenBroken && mode != SharpenRenderer.MODE_OFF &&
            w.toLong() * h.toLong() < outputPixels
        val active = sharpenInW > 0
        val pixels = w.toLong() * h.toLong()
        // Record 135: tier 0 refused at the screen-size guess gets one more try at the stream's
        // size, and a stream bigger than the size the decoder was set up for gets a decoder set up
        // for it (a realtime setup is granted for the size asked for).
        val tier0Again = synchronized(ladder) { ladder.onStreamSize(pixels) }
        val bigger = pixels > configuredPixels
        if (tier0Again || bigger || wanted != active || (active && (sharpenInW != w || sharpenInH != h))) {
            DecoderLog.event(
                "sharpen",
                "stream is ${w}x$h, rebuilding" + when {
                    tier0Again -> " to try tier 0 at this size"
                    bigger -> " for a stream bigger than the decoder was set up for"
                    else -> " for the sharpen choice"
                }
            )
            Thread { resetCodec("stream size ${w}x$h") }.start()
        }
    }

    /**
     * Settings changed the sharpen choice: rebuild the decoder so the new path takes effect.
     */
    fun setSharpen(wanted: Boolean) {
        if (sharpenWanted == wanted) return
        sharpenWanted = wanted
        if (mediaCodec != null) Thread { resetCodec(if (wanted) "sharpen on" else "sharpen off") }.start()
    }

    /**
     * The owner's setting, unless the test switch `debug.uscreen.sharpen` (off, sgsr or bilinear,
     * set with `adb shell setprop`) says otherwise. bilinear runs the same GL path without the
     * sharpening, to measure the path's own cost.
     */
    private fun effectiveSharpenMode(): Int {
        val prop = readProp("debug.uscreen.sharpen")
        return when (prop) {
            "off" -> SharpenRenderer.MODE_OFF
            "sgsr" -> SharpenRenderer.MODE_SGSR
            "bilinear" -> SharpenRenderer.MODE_BILINEAR
            else -> if (sharpenWanted) SharpenRenderer.MODE_SGSR else SharpenRenderer.MODE_OFF
        }
    }

    private fun readProp(name: String): String = try {
        val proc = Runtime.getRuntime().exec(arrayOf("getprop", name))
        val value = proc.inputStream.bufferedReader().readText().trim()
        proc.waitFor()
        value
    } catch (_: Exception) {
        ""
    }

    /** Rebuilds the decoder on the current surface, if there is a valid one. */
    private fun resetCodec(reason: String) {
        synchronized(this) {
            resetsThisRun++
            releaseCodec(reason)
            val surface = pendingSurface.get()
            if (surface != null && surface.isValid) {
                setupCodec(surface, reason)
            }
        }
    }

    /**
     * Fix 2 (record 114): on the software decoder for long enough, try the hardware one again
     * instead of staying slow until the app restarts. Returns true when the stream must reconnect,
     * so the new decoder starts from setup info and a keyframe.
     */
    private fun maybeRetryHardware(): Boolean {
        synchronized(ladder) {
            if (!ladder.retryDue()) return false
            ladder.startRetry()
        }
        synchronized(this) { releaseCodec("hardware retry") }
        return true
    }

    /** True for a decoder that runs on the CPU, by the platform's own flag where there is one. */
    private fun isSoftwareCodec(codec: MediaCodec): Boolean {
        // PLATFORM(android): MediaCodecInfo.isSoftwareOnly needs API 29; older ones go by name
        if (android.os.Build.VERSION.SDK_INT >= 29) {
            try { return codec.codecInfo.isSoftwareOnly } catch (_: Exception) {}
        }
        val n = codec.name.lowercase()
        return n.startsWith("c2.android.") || n.startsWith("omx.google.")
    }

    /** Logs why the stream dropped, once per outage rather than once per retry. */
    private fun noteDisconnect(cause: String) {
        if (attemptsSinceLive == 0) DecoderLog.event("disconnect", "$cause, tier $decoderTier")
    }

    /** One line a minute: where the decoder stands and how the tablet is doing. */
    private fun logSummary() {
        val n = minuteDecodeCount
        val avg = if (n > 0) "%.1f".format(minuteDecodeSumUs / n / 1000.0) else "-"
        minuteDecodeSumUs = 0L
        minuteDecodeCount = 0
        DecoderLog.event(
            "summary",
            "tier $decoderTier, decode avg $avg ms over $n frames, built $builtThisRun released $releasedThisRun " +
                "resets $resetsThisRun stalls $stallsThisRun stuck $stucksThisRun this run, " +
                "${DecoderLog.createdSinceBoot} built since boot, " +
                "device up ${android.os.SystemClock.elapsedRealtime() / 60_000} min, " +
                "${DecoderLog.memAvailable()}, thermal ${DecoderLog.thermal()}" +
                synchronized(ladder) {
                    val ms = ladder.msToRetry()
                    (if (ms >= 0) ", next hardware try in ${ms / 1000} s" else "") +
                        (if (ladder.pictureOnSoftware) ", note on" else "")
                }
        )
    }

    /** A codec error with the code and vendor text that say why (#10), or the exception's name and message. */
    private fun describe(e: Exception): String =
        if (e is MediaCodec.CodecException) {
            "CodecException code ${e.errorCode} (0x${Integer.toHexString(e.errorCode)}) ${e.diagnosticInfo} " +
                "transient=${e.isTransient} recoverable=${e.isRecoverable}"
        } else {
            "${e.javaClass.simpleName}: ${e.message}"
        }

    /** The test switch's value, or "" (see [fakeHw]). */
    private fun readFakeHw(): String = try {
        val proc = Runtime.getRuntime().exec(arrayOf("getprop", "debug.uscreen.fake_hw"))
        val value = proc.inputStream.bufferedReader().readText().trim()
        proc.waitFor()
        value
    } catch (_: Exception) {
        ""
    }

    /** Reads exactly [length] bytes into [buffer], throwing `EOFException` if the stream ends first. */
    private fun readExact(stream: InputStream, buffer: ByteArray, length: Int) {
        var offset = 0
        while (offset < length) {
            val read = stream.read(buffer, offset, length - offset)
            if (read < 0) throw java.io.EOFException("Stream closed")
            offset += read
        }
    }

    /**
     * Frames received during the last full second.
     */
    fun getFps(): Float = currentFps
    /**
     * Megabits received during the last full second.
     */
    fun getMbps(): Float = currentMbps

    /**
     * Stop the loops, close the socket first (to unblock pending reads) and release the decoder.
     */
    fun stop() {
        isRunning = false
        codecAlive = false
        // Close socket first to unblock any pending reads
        try {
            socket?.close()
        } catch (_: Exception) {}
        socket = null
        inputStream = null

        // Then cancel coroutines. The job is dropped rather than reused: a new
        // one is created by the next start().
        job?.cancel()
        job = null
        scope = null

        releaseCodec("stopped")

        // The surface is deliberately left alone. It belongs to the
        // SurfaceView, which outlives any single streaming session — it stays
        // in the view tree while the tablet is a graphics tablet, so no
        // surfaceCreated callback ever comes to hand it back. Clearing it here
        // left the next start() waiting on a surface that would never arrive,
        // showing the last decoded frame frozen on screen.
    }
}

/**
 * True if the first 256 bytes of this access unit hold a sequence parameter set (H.264 NAL type 7,
 * HEVC VPS/SPS/PPS 32–34), i.e. the setup info a fresh decoder needs. Annex-B start codes only,
 * which is what the host sends.
 */
internal fun hasParameterSets(data: ByteArray, offset: Int, size: Int, hevc: Boolean? = null): Boolean {
    val end = offset + minOf(size, 256)
    var i = offset
    while (i + 3 < end) {
        val three = data[i].toInt() == 0 && data[i + 1].toInt() == 0 && data[i + 2].toInt() == 1
        if (three) {
            val b = data[i + 3].toInt() and 0xFF
            val avc = b and 0x1F
            val hevcType = (b shr 1) and 0x3F
            when (hevc) {
                true -> if (hevcType in 32..34) return true
                false -> if (avc == 7) return true
                null -> if (avc == 7 || (b and 0x81) == 0 && hevcType in 32..34) return true
            }
            i += 3
        } else {
            i++
        }
    }
    return false
}
