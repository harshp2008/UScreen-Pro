/*
 * Smooth pointer motion for the tablet-drawn cursor (experiment 107, third step).
 */
package com.uscreen.video

import kotlin.math.hypot

/**
 * Works out where to draw the computer's pointer at each refresh of the tablet's screen.
 *
 * The computer reports the pointer about 60 times a second, and the moves reach the tablet
 * unevenly (the network adds 5 to 15 ms that differs from move to move). The screen refreshes
 * 90 times a second. Drawing each move as it arrived made the pointer hop: some positions stayed
 * up for two refreshes, some for one, and fast circles looked like dots.
 *
 * So: each move carries the time the computer reported it ([add] `hostNs`). Those times are
 * evenly spaced, so the pointer's speed comes out smooth. At every refresh ([at]) the pointer is
 * drawn where that speed puts it at the moment the frame reaches the screen ([leadNs] after the
 * refresh starts), counted from the newest move. A fast circle becomes a continuous line, and the
 * pointer runs a little ahead of the moves instead of behind them.
 *
 * Computer times are mapped onto the tablet's clock by the smallest gap seen between a move's
 * computer time and its arrival over the last [OFFSET_WINDOW] moves, so the unknown clock
 * difference and the network's fastest delay cancel out.
 *
 * Safety nets, so a wrong guess never sticks:
 * - No guess further than [maxAheadNs] past the newest move, nor more than [maxLeadPx] host
 *   pixels from it.
 * - A move further than [jumpPx] from the one before (a warp, or the pointer coming in from the
 *   laptop screen) or after a pause starts the speed again from zero.
 * - With no move for [stopNs], the pointer has stopped: [at] gives the newest move exactly and
 *   says the pointer is still.
 *
 * Moves without a computer time (an older computer side) use their arrival time.
 * Positions are host pixels; times are System.nanoTime(). Not thread safe: the caller locks.
 */
class CursorMotion(
    private val leadNs: Long = 20_000_000L,
    private val maxAheadNs: Long = 40_000_000L,
    private val stopNs: Long = 45_000_000L,
    private val jumpPx: Double = 300.0,
    private val maxLeadPx: Double = 64.0,
) {
    private class Sample(val t: Long, val x: Int, val y: Int)

    /** The newest moves, oldest first, all from one stroke. */
    private val samples = ArrayDeque<Sample>()
    private var lastArrival = 0L
    private val offsets = LongArray(OFFSET_WINDOW)
    private var offsetCount = 0
    private var offsetNext = 0

    /** Where to draw the pointer, and whether it is still moving (more refreshes needed). */
    data class Frame(val x: Int, val y: Int, val moving: Boolean)

    /** A move to ([x], [y]) arrived at [arrival]; [hostNs] is when the computer saw it, or -1. */
    fun add(x: Int, y: Int, hostNs: Long, arrival: Long) {
        val t = if (hostNs >= 0) {
            offsets[offsetNext] = arrival - hostNs
            offsetNext = (offsetNext + 1) % OFFSET_WINDOW
            if (offsetCount < OFFSET_WINDOW) offsetCount++
            var min = Long.MAX_VALUE
            for (i in 0 until offsetCount) if (offsets[i] < min) min = offsets[i]
            hostNs + min
        } else {
            arrival
        }
        val last = samples.lastOrNull()
        if (last != null && (t <= last.t || t - last.t > stopNs ||
                hypot((x - last.x).toDouble(), (y - last.y).toDouble()) > jumpPx)) {
            samples.clear()
        }
        samples.addLast(Sample(t, x, y))
        while (samples.size > SPEED_SAMPLES) samples.removeFirst()
        lastArrival = arrival
    }

    /** Where to draw the pointer for the refresh that starts at [frameNs]. Null before any move. */
    fun at(frameNs: Long): Frame? {
        val last = samples.lastOrNull() ?: return null
        if (frameNs - lastArrival > stopNs || samples.size < 2) {
            return Frame(last.x, last.y, frameNs - lastArrival <= stopNs)
        }
        val first = samples.first()
        val span = (last.t - first.t).toDouble()
        if (span <= 0) return Frame(last.x, last.y, true)
        val vx = (last.x - first.x) / span
        val vy = (last.y - first.y) / span
        val ahead = (frameNs + leadNs - last.t).coerceIn(0L, maxAheadNs)
        var dx = vx * ahead
        var dy = vy * ahead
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
    }

    companion object {
        /** Moves used for the speed: the newest three, about 33 ms at 60 moves a second. */
        const val SPEED_SAMPLES = 3
        /** Moves the clock mapping looks back over: about two seconds. */
        const val OFFSET_WINDOW = 120
    }
}
