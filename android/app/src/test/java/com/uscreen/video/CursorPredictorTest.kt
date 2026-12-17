package com.uscreen.video

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CursorPredictorTest {
    private val ms = 1_000_000L

    @Test
    fun firstMoveIsShownWhereItIs() {
        val p = CursorPredictor()
        assertEquals(CursorPredictor.Point(100, 200), p.onMove(100, 200, 1_000 * ms))
    }

    @Test
    fun steadyMoveIsShownAhead() {
        val p = CursorPredictor(smoothing = 1.0)
        p.onMove(0, 0, 1_000 * ms)
        // 10 px every 16 ms, lead 16 ms: one move ahead.
        val q = p.onMove(10, 0, 1_016 * ms)
        assertEquals(CursorPredictor.Point(20, 0), q)
    }

    @Test
    fun pauseStartsAgainFromZero() {
        val p = CursorPredictor(smoothing = 1.0)
        p.onMove(0, 0, 1_000 * ms)
        p.onMove(10, 0, 1_016 * ms)
        // 200 ms later: the pointer had stopped, so no lead.
        assertEquals(CursorPredictor.Point(12, 0), p.onMove(12, 0, 1_216 * ms))
    }

    @Test
    fun bigJumpIsNotExtrapolated() {
        val p = CursorPredictor(smoothing = 1.0)
        p.onMove(0, 0, 1_000 * ms)
        assertEquals(CursorPredictor.Point(900, 0), p.onMove(900, 0, 1_016 * ms))
    }

    @Test
    fun leadIsCapped() {
        val p = CursorPredictor(smoothing = 1.0, maxLeadPx = 48.0)
        p.onMove(0, 0, 1_000 * ms)
        val q = p.onMove(200, 0, 1_016 * ms)
        assertEquals(CursorPredictor.Point(248, 0), q)
    }

    @Test
    fun settleGivesBackTheRealPosition() {
        val p = CursorPredictor(smoothing = 1.0)
        p.onMove(0, 0, 1_000 * ms)
        assertTrue(p.onMove(10, 10, 1_016 * ms).x > 10)
        assertEquals(CursorPredictor.Point(10, 10), p.settle())
        // After settling, the next move starts from zero speed only if a pause came; a quick move still has none
        // left from before.
        assertEquals(CursorPredictor.Point(10, 10), p.onMove(10, 10, 1_030 * ms))
    }

    @Test
    fun resetForgetsTheLastPosition() {
        val p = CursorPredictor(smoothing = 1.0)
        p.onMove(0, 0, 1_000 * ms)
        p.reset()
        assertEquals(CursorPredictor.Point(10, 0), p.onMove(10, 0, 1_016 * ms))
    }
}
