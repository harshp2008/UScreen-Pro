/*
 * The rules for which decoder shows the picture, kept apart from MediaCodec so they can be tested
 * (records 114 and 135).
 */
package com.uscreen.video

/**
 * The decoder ladder. Tier 0 is the tablet's video chip with low-latency hints, tier 1 the same
 * chip without them, tier [SOFTWARE] Android's software decoder: the slower picture. [VideoReceiver]
 * reports what its decoders do; this class says which tier to build next, when to try the chip
 * again, and whether the picture on screen is the slower one.
 *
 * Times are milliseconds from [now], one monotonic clock. Every decision is also passed to [log]
 * as (event, detail), which the receiver writes to the decoder log.
 */
internal class DecoderLadder(
    private val now: () -> Long,
    private val retryFirstMs: Long = RETRY_FIRST_MS,
    private val retryMaxMs: Long = RETRY_MAX_MS,
    private val log: (String, String) -> Unit = { _, _ -> },
) {
    companion object {
        const val SOFTWARE = 2
        /** First wait on software before the chip is tried again (record 114). */
        const val RETRY_FIRST_MS = 30_000L
        /**
         * Longest wait between tries; each failed try doubles the wait up to this. Was 10 minutes
         * (record 114), which on 26 Dec kept the picture on software for 7 hours because every try
         * failed in its first 0.3 s (record 135). A failed try costs about a second of picture, so
         * two minutes is cheap.
         */
        const val RETRY_MAX_MS = 120_000L
        /** Stuck resets within [STUCK_WINDOW_MS] that count as one stall. */
        const val STUCKS_PER_STALL = 3
        const val STUCK_WINDOW_MS = 20_000L
        /**
         * How long a decoder that is already showing frames may go without freeing an input buffer
         * before it counts as stuck. Was 200 ms. On 25 and 26 Dec the chip's slowest frames reached
         * 200 to 260 ms late in a long session, so a decoder that was only slow was taken for a
         * broken one, rebuilt, and in the end replaced by the software decoder (record 135).
         */
        const val STUCK_MS = 1_000L
        /**
         * The same for a decoder that has not shown [FRAMES_FOR_SUCCESS] frames yet: it may still be
         * setting up its output after the stream's setup info (26 Dec: a fresh decoder spent 0.3 s
         * there and was judged stuck in that time, record 135).
         */
        const val STUCK_FRESH_MS = 2_000L
        /** Frames in a row from the chip that count as the chip working (a try succeeding). */
        const val FRAMES_FOR_SUCCESS = 30
    }

    /** The tier the next decoder is built at. */
    var tier = 0
        private set

    /** A try of the chip from software is running: one failure ends it. */
    var retryInFlight = false
        private set

    /** Wait before the next try of the chip; doubles after each failed try, up to [retryMaxMs]. */
    var retryDelayMs = retryFirstMs
        private set

    /** When the ladder last reached software; -1 while on the chip or trying it. */
    private var softwareSinceMs = -1L
    private var outputStalls = 0
    private var outputsSinceStall = 0
    private var outputsSinceRetry = 0
    private val stuckTimes = ArrayDeque<Long>()

    /**
     * Pixels tier 0 was configured at when the chip refused it; 0 if it was not refused. The
     * first decoder is built before the stream's size is known, at the screen's size, and at
     * 2560x1600 and 90 fps this chip refuses the realtime setup (error 1100). At the stream's own
     * 1472x920 it accepts it, so a smaller stream earns tier 0 one more try ([onStreamSize]).
     */
    private var tier0RefusedPixels = 0L

    /** True while the picture on screen comes from the software decoder (the note shows then). */
    var pictureOnSoftware = false
        private set

    /** Called with the new value each time [pictureOnSoftware] changes. */
    var onPictureOnSoftware: ((Boolean) -> Unit)? = null

    private var chipFramesInARow = 0

    /** How long a decoder that has shown [framesShown] frames may wait for an input buffer. */
    fun stuckLimitMs(framesShown: Long): Long =
        if (framesShown < FRAMES_FOR_SUCCESS) STUCK_FRESH_MS else STUCK_MS

    /** The decoder at the current tier refused its configuration at [configuredPixels]. */
    fun onRefused(configuredPixels: Long, reason: String) {
        if (tier == 0) tier0RefusedPixels = configuredPixels
        stepDown(reason, refused = true)
    }

    /** The decoder at the current tier failed while running. */
    fun onCodecFailed(reason: String) {
        stepDown(reason)
        outputStalls = 0
        outputsSinceStall = 0
    }

    /**
     * One output stall (or a run of stuck resets) at the current tier. Two at a tier move down
     * the ladder; during a try of the chip, one is enough. Returns true if the tier changed.
     */
    fun onStall(reason: String): Boolean {
        outputStalls++
        outputsSinceStall = 0
        log("stall", "$reason, stall $outputStalls at tier $tier")
        if (retryInFlight || outputStalls >= 2) {
            outputStalls = 0
            return stepDown(reason)
        }
        return false
    }

    /**
     * A decoder gave no input buffer for its [stuckLimitMs] after showing [framesShown] frames.
     * Returns true if this counted as a stall: [STUCKS_PER_STALL] in [STUCK_WINDOW_MS], any during
     * a try of the chip, or a decoder that froze before it showed a single frame. That last one
     * keeps the fallback quick for a chip that has really stopped (about 5 s with the longer limits
     * of record 135; the rebuilt decoders after a stuck reset are new and have shown nothing).
     */
    fun onStuck(framesShown: Long = FRAMES_FOR_SUCCESS.toLong()): Boolean {
        val t = now()
        stuckTimes.addLast(t)
        while (stuckTimes.isNotEmpty() && t - stuckTimes.first() > STUCK_WINDOW_MS) stuckTimes.removeFirst()
        if (stuckTimes.size >= STUCKS_PER_STALL || retryInFlight || framesShown == 0L) {
            val n = stuckTimes.size
            stuckTimes.clear()
            onStall("no input buffer $n times in ${STUCK_WINDOW_MS / 1000} s")
            return true
        }
        return false
    }

    /** How many stuck resets fall in the current window (for the log). */
    val stucksInWindow: Int get() = stuckTimes.size

    /** A decoder put a frame on screen; [software] says which kind of decoder it was. */
    fun onFrameShown(software: Boolean) {
        if (++outputsSinceStall >= FRAMES_FOR_SUCCESS) outputStalls = 0
        if (software) {
            chipFramesInARow = 0
            setPictureOnSoftware(true)
            return
        }
        chipFramesInARow++
        if (retryInFlight && ++outputsSinceRetry >= FRAMES_FOR_SUCCESS) {
            retryInFlight = false
            retryDelayMs = retryFirstMs
            log("hw_back", "the video chip showed $FRAMES_FOR_SUCCESS frames, back on hardware at tier $tier")
        }
        if (chipFramesInARow >= FRAMES_FOR_SUCCESS) setPictureOnSoftware(false)
    }

    /** True when the picture has been on software long enough to try the chip again. */
    fun retryDue(): Boolean =
        tier == SOFTWARE && softwareSinceMs >= 0 && now() - softwareSinceMs >= retryDelayMs

    /** Milliseconds to the next try of the chip, or -1 when none is waiting. */
    fun msToRetry(): Long =
        if (tier == SOFTWARE && softwareSinceMs >= 0) (retryDelayMs - (now() - softwareSinceMs)).coerceAtLeast(0) else -1

    /** Starts a try of the chip: the next decoder is built at tier 0. */
    fun startRetry() {
        log("hw_retry", "trying the video chip after ${(now() - softwareSinceMs) / 1000} s on software")
        tier = 0
        retryInFlight = true
        outputsSinceRetry = 0
        softwareSinceMs = -1L
        outputStalls = 0
        outputsSinceStall = 0
        stuckTimes.clear()
    }

    /**
     * The decoder reported the stream's real size. Returns true if the decoder should be rebuilt
     * at tier 0: the chip refused tier 0 only at a larger size, guessed before the stream's size
     * was known. Only once per refusal, so a chip that refuses the smaller size too is not asked
     * again.
     */
    fun onStreamSize(pixels: Long): Boolean {
        if (tier != 1 || pixels <= 0 || tier0RefusedPixels <= pixels) return false
        log("tier", "1->0 (the stream is ${pixels} px, smaller than the $tier0RefusedPixels px tier 0 was refused at)")
        tier0RefusedPixels = 0L
        tier = 0
        return true
    }

    /**
     * Move down the ladder, or straight back to software when a try of the chip failed. Reaching
     * software starts the clock for the next try. [refused]: the decoder turned down its
     * configuration before showing anything; during a try that only rules out tier 0, so the try
     * goes on at tier 1 (this tablet refused tier 0 at every start before record 135).
     */
    private fun stepDown(reason: String, refused: Boolean = false): Boolean {
        val from = tier
        if (retryInFlight && !(refused && tier == 0)) {
            retryInFlight = false
            tier = SOFTWARE
            retryDelayMs = (retryDelayMs * 2).coerceAtMost(retryMaxMs)
            log("hw_retry_failed", "$reason; next try in ${retryDelayMs / 1000} s")
        } else if (tier < SOFTWARE) {
            tier++
        } else {
            return false
        }
        log("tier", "$from->$tier ($reason)")
        if (tier == SOFTWARE) softwareSinceMs = now()
        return true
    }

    private fun setPictureOnSoftware(on: Boolean) {
        if (pictureOnSoftware == on) return
        pictureOnSoftware = on
        onPictureOnSoftware?.invoke(on)
    }
}
