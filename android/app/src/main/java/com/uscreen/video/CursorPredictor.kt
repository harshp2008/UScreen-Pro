/*
 * Pointer prediction for the tablet-drawn cursor (experiment 107, third step).
 */
package com.uscreen.video

import kotlin.math.abs
import kotlin.math.hypot

/**
 * Guesses where the computer's pointer is now, a little ahead of the last position the computer
 * sent, so the tablet cursor does not trail the hand by the time the move took to arrive.
 *
 * How: it keeps a smoothed speed from the last few moves and adds [leadNs] worth of that speed to
 * the newest position. Moves arrive about 60 times a second, so with the default lead it shows
 * about one move ahead.
 *
 * Safety nets, so a wrong guess never sticks:
 * - A gap longer than [resetGapNs] between moves (the pointer had stopped) starts the speed again
 *   from zero, so the first move after a pause is shown where it really is.
 * - A jump longer than [jumpPx] host pixels (a warp, or the pointer coming in from the laptop
 *   screen) does the same.
 * - The guess is never more than [maxLeadPx] host pixels from the real position.
 * - [settle] gives the real position back: the cursor layer calls it when no move came for a
 *   short while, so a stopped pointer always ends exactly where the computer has it.
 *
 * Positions are host pixels; times are System.nanoTime(). Not thread safe: the caller locks.
 */
class CursorPredictor(
    private val leadNs: Long = 16_000_000L,
    private val resetGapNs: Long = 50_000_000L,
    private val jumpPx: Double = 300.0,
    private val maxLeadPx: Double = 48.0,
    /** How much of each new speed reading to take (the rest is the old speed): 0..1. */
    private val smoothing: Double = 0.5,
) {
    private var lastX = 0
    private var lastY = 0
    private var lastT = 0L
    private var have = false
    /** Smoothed speed, host pixels per nanosecond. */
    private var vx = 0.0
    private var vy = 0.0

    /** Where the pointer should be drawn: an x and y in host pixels. */
    data class Point(val x: Int, val y: Int)

    /** A move to ([x], [y]) arrived at [t]: returns where to draw the pointer. */
    fun onMove(x: Int, y: Int, t: Long): Point {
        val dt = t - lastT
        if (!have || dt <= 0 || dt > resetGapNs || hypot((x - lastX).toDouble(), (y - lastY).toDouble()) > jumpPx) {
            vx = 0.0
            vy = 0.0
        } else {
            val nx = (x - lastX).toDouble() / dt
            val ny = (y - lastY).toDouble() / dt
            vx = smoothing * nx + (1 - smoothing) * vx
            vy = smoothing * ny + (1 - smoothing) * vy
        }
        lastX = x
        lastY = y
        lastT = t
        have = true
        var dx = vx * leadNs
        var dy = vy * leadNs
        val len = hypot(dx, dy)
        if (len > maxLeadPx) {
            dx *= maxLeadPx / len
            dy *= maxLeadPx / len
        }
        // Under half a pixel of lead is noise: draw the real position.
        if (abs(dx) < 0.5 && abs(dy) < 0.5) return Point(x, y)
        return Point(Math.round(x + dx).toInt(), Math.round(y + dy).toInt())
    }

    /** No move came for a while: the pointer has stopped where the computer last put it. */
    fun settle(): Point {
        vx = 0.0
        vy = 0.0
        return Point(lastX, lastY)
    }

    /** Forget everything (the socket closed or the pointer left this screen). */
    fun reset() {
        have = false
        vx = 0.0
        vy = 0.0
    }
}
