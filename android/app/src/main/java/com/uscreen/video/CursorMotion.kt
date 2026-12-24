/*
 * Smooth pointer motion for the tablet-drawn cursor (experiment 107, round 3).
 */
package com.uscreen.video

import kotlin.math.hypot

/**
 * Works out where to draw the computer's pointer at each refresh of the tablet's screen.
 *
 * The computer reports the pointer about 60 times a second, evenly. Over the USB link the moves
 * reach the tablet in pairs: two moves together, then nothing for about 33 ms (round 3 of
 * experiment 107 measured arrival gaps p10 0.6 ms, p90 36 ms while the computer's gaps were a
 * steady 16.7 ms). The screen refreshes 90 times a second.
 *
 * Round 2 drew the pointer ahead of the newest move by its speed, but capped how far ahead it
 * would go. Waiting for the next pair took longer than the cap, so on about a third of refreshes
 * the pointer stood still and then jumped: smooth on paper, hoppy to the eye.
 *
 * So now each move carries the time the computer reported it ([add] `hostNs`), mapped onto the
 * tablet's clock by the fastest delay seen lately. At each refresh ([at]) the pointer is drawn
 * where the computer's pointer was at the moment the frame reaches the screen ([leadNs] after the
 * refresh starts), less a small wait ([delayNs]) that is as long as most moves are late. Most of
 * the time both moves around that moment have already arrived, so the pointer is drawn between
 * them: an even line with no stalls and no overshoot. The wait adapts: [DELAY_QUANTILE] of recent
 * moves arrive within it, and it is never longer than [maxDelayNs]. When a move is later than
 * that, the pointer carries on at its speed for at most [maxAheadNs] and [maxLeadPx]; if no move
 * comes for [stopNs] plus the wait, that guess eases back to the newest move over [EASE_NS].
 *
 * Safety nets, so a wrong guess never sticks:
 * - A move further than [jumpPx] from the one before (a warp, or the pointer coming in from the
 *   laptop screen), or after a pause, starts again from that move.
 * - With no move for [stopNs] plus the wait plus [EASE_NS], the pointer has stopped: [at] gives
 *   the newest move exactly and says the pointer is still.
 *
 * Catch-up mode (record 116): when the computer itself reports the pointer unevenly (GNOME under
 * load, for example with Chrome on the tablet screen, sends moves 40 to 160 ms apart), guessing
 * past the newest move overshoots and then eases back, which looks like the pointer wiggling
 * against the mouse. So when [gapQ90Ns], the 90th percentile of recent gaps between moves on the
 * computer's clock, is over [irregularGapNs], the pointer makes no guesses at all: it waits long
 * enough ([leadNs] plus that gap plus the usual lateness, at most [maxCatchUpNs]) that the moves
 * around the drawn moment have both arrived, and a gap no longer than twice that one does not
 * count as the pointer stopping. It costs that wait in delay, which then roughly matches the delay
 * of the picture. When the gaps get even again, the normal mode comes back by itself.
 *
 * Moves without a computer time (an older computer side) use their arrival time and no wait.
 * Positions are host pixels; times are System.nanoTime(). Not thread safe: the caller locks.
 */
class CursorMotion(
    private val leadNs: Long = 20_000_000L,
    private val maxAheadNs: Long = 30_000_000L,
    private val stopNs: Long = 45_000_000L,
    private val jumpPx: Double = 300.0,
    private val maxLeadPx: Double = 128.0,
    private val maxDelayNs: Long = 40_000_000L,
    private val irregularGapNs: Long = 30_000_000L,
    private val maxCatchUpNs: Long = 120_000_000L,
) {
    private class Sample(val t: Long, val x: Int, val y: Int)

    /** The newest moves, oldest first, all from one stroke. */
    private val samples = ArrayDeque<Sample>()
    private var lastArrival = 0L
    private val offsets = LongArray(OFFSET_WINDOW)
    private val lates = LongArray(OFFSET_WINDOW)
    private val sorted = LongArray(OFFSET_WINDOW)
    private var offsetCount = 0
    private var offsetNext = 0
    private var hostTimes = false
    private val gaps = LongArray(GAP_WINDOW)
    private val gapsSorted = LongArray(GAP_WINDOW)
    private var gapCount = 0
    private var gapNext = 0

    /** 90th percentile of recent gaps between moves on the computer's clock, in ns (pauses left out). */
    var gapQ90Ns = 0L
        private set

    /** True while the computer reports the pointer unevenly: no guessing past the newest move. */
    val catchUp: Boolean
        get() = hostTimes && gapQ90Ns > irregularGapNs

    /** How long a gap between moves may be before the pointer counts as stopped. */
    private val stopAfterNs: Long
        get() = if (catchUp) maxOf(stopNs, minOf(2 * gapQ90Ns, PAUSE_NS)) else stopNs

    /** How long the drawn pointer waits behind the computer's, in ns. */
    private val waitNs: Long
        get() = when {
            !hostTimes -> 0L
            catchUp -> (leadNs + gapQ90Ns + delayNs).coerceAtMost(maxCatchUpNs)
            else -> delayNs
        }

    /** How long the pointer waits for late moves, in ns (0 until moves carry computer times). */
    var delayNs = 0L
        private set

    /** How late the newest move was compared with the fastest recent one, in ns. */
    var lastLateNs = 0L
        private set

    /** Where to draw the pointer, and whether it is still moving (more refreshes needed). */
    data class Frame(val x: Int, val y: Int, val moving: Boolean)

    /** A move to ([x], [y]) arrived at [arrival]; [hostNs] is when the computer saw it, or -1. */
    fun add(x: Int, y: Int, hostNs: Long, arrival: Long) {
        val t = if (hostNs >= 0) {
            hostTimes = true
            val d = arrival - hostNs
            offsets[offsetNext] = d
            if (offsetCount < OFFSET_WINDOW) offsetCount++
            var min = Long.MAX_VALUE
            for (i in 0 until offsetCount) if (offsets[i] < min) min = offsets[i]
            lastLateNs = d - min
            lates[offsetNext] = lastLateNs
            offsetNext = (offsetNext + 1) % OFFSET_WINDOW
            for (i in 0 until offsetCount) sorted[i] = lates[i]
            java.util.Arrays.sort(sorted, 0, offsetCount)
            val q = sorted[((offsetCount - 1) * DELAY_QUANTILE).toInt()]
            delayNs = q.coerceIn(0L, maxDelayNs)
            hostNs + min
        } else {
            delayNs = 0L
            arrival
        }
        val last = samples.lastOrNull()
        if (hostNs >= 0 && last != null && t > last.t && t - last.t < PAUSE_NS) {
            gaps[gapNext] = t - last.t
            if (gapCount < GAP_WINDOW) gapCount++
            gapNext = (gapNext + 1) % GAP_WINDOW
            for (i in 0 until gapCount) gapsSorted[i] = gaps[i]
            java.util.Arrays.sort(gapsSorted, 0, gapCount)
            gapQ90Ns = gapsSorted[((gapCount - 1) * DELAY_QUANTILE).toInt()]
        }
        if (last != null && (t <= last.t || t - last.t > stopAfterNs + waitNs ||
                hypot((x - last.x).toDouble(), (y - last.y).toDouble()) > jumpPx)) {
            samples.clear()
        }
        samples.addLast(Sample(t, x, y))
        while (samples.size > KEEP_SAMPLES) samples.removeFirst()
        lastArrival = arrival
    }

    /** Where to draw the pointer for the refresh that starts at [frameNs]. Null before any move. */
    fun at(frameNs: Long): Frame? {
        val last = samples.lastOrNull() ?: return null
        val wait = waitNs
        val stop = stopAfterNs
        val still = frameNs - lastArrival > stop + wait + EASE_NS
        if (still || samples.size < 2) return Frame(last.x, last.y, !still)
        val target = frameNs + leadNs - wait
        val first = samples.first()
        if (target <= first.t) return Frame(first.x, first.y, true)
        if (target < last.t) {
            // Between two moves that have both arrived: draw the point between them.
            var i = samples.size - 2
            while (i > 0 && samples[i].t > target) i--
            val a = samples[i]
            val b = samples[i + 1]
            val f = (target - a.t).toDouble() / (b.t - a.t).toDouble()
            return Frame(
                Math.round(a.x + (b.x - a.x) * f).toInt(),
                Math.round(a.y + (b.y - a.y) * f).toInt(),
                true,
            )
        }
        // Past the newest move. In catch-up mode, no guess: stay on the newest move.
        if (catchUp) return Frame(last.x, last.y, true)
        // Otherwise carry on at the pointer's speed, a little.
        val from = samples[maxOf(0, samples.size - SPEED_SAMPLES)]
        val span = (last.t - from.t).toDouble()
        if (span <= 0) return Frame(last.x, last.y, true)
        val vx = (last.x - from.x) / span
        val vy = (last.y - from.y) / span
        val ahead = (target - last.t).coerceIn(0L, maxAheadNs)
        // When no move has come for longer than the usual gap the pointer has probably stopped:
        // ease the guess back to the newest move over [EASE_NS], rather than jumping back.
        val since = frameNs - lastArrival
        val ease = if (since <= stop + wait) 1.0
            else ((stop + wait + EASE_NS - since).toDouble() / EASE_NS).coerceIn(0.0, 1.0)
        var dx = vx * ahead * ease
        var dy = vy * ahead * ease
        val len = hypot(dx, dy)
        if (len > maxLeadPx) {
            dx *= maxLeadPx / len
            dy *= maxLeadPx / len
        }
        return Frame(Math.round(last.x + dx).toInt(), Math.round(last.y + dy).toInt(), true)
    }

    /** Forget everything (the socket closed or the pointer left this screen). */
    fun reset() {
        samples.clear()
        offsetCount = 0
        offsetNext = 0
        delayNs = 0L
        hostTimes = false
        gapCount = 0
        gapNext = 0
        gapQ90Ns = 0L
    }

    companion object {
        /** Moves used for the speed past the newest one: the newest three, about 33 ms. */
        const val SPEED_SAMPLES = 3
        /** Moves kept for drawing between them: about 130 ms at 60 moves a second. */
        const val KEEP_SAMPLES = 8
        /** Moves the clock mapping and the wait look back over: about two seconds. */
        const val OFFSET_WINDOW = 120
        /** Share of recent moves that arrive within the wait. */
        const val DELAY_QUANTILE = 0.9
        /** How long a guess past the newest move takes to ease back to it once moves stop. */
        const val EASE_NS = 30_000_000L
        /** Gaps between moves looked back over for catch-up mode: about a second of motion. */
        const val GAP_WINDOW = 60
        /** A gap at least this long is a pause in the hand's motion, not an uneven report. */
        const val PAUSE_NS = 250_000_000L
    }
}
