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
        if (last != null && (t <= last.t || t - last.t > stopNs + delayNs ||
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
        val wait = if (hostTimes) delayNs else 0L
        val still = frameNs - lastArrival > stopNs + wait + EASE_NS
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
        // Past the newest move: carry on at the pointer's speed, a little.
        val from = samples[maxOf(0, samples.size - SPEED_SAMPLES)]
        val span = (last.t - from.t).toDouble()
        if (span <= 0) return Frame(last.x, last.y, true)
        val vx = (last.x - from.x) / span
        val vy = (last.y - from.y) / span
        val ahead = (target - last.t).coerceIn(0L, maxAheadNs)
        // When no move has come for longer than the usual gap the pointer has probably stopped:
        // ease the guess back to the newest move over [EASE_NS], rather than jumping back.
        val since = frameNs - lastArrival
        val ease = if (since <= stopNs + wait) 1.0
            else ((stopNs + wait + EASE_NS - since).toDouble() / EASE_NS).coerceIn(0.0, 1.0)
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
    }
}
