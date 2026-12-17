package com.uscreen.video

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CursorMotionTest {
    private val ms = 1_000_000L

    @Test
    fun nothingBeforeTheFirstMove() {
        assertNull(CursorMotion().at(0))
    }

    @Test
    fun oneMoveIsDrawnWhereItIs() {
        val m = CursorMotion()
        m.add(100, 200, 0, 1_000 * ms)
        assertEquals(CursorMotion.Frame(100, 200, true), m.at(1_005 * ms))
    }

    @Test
    fun steadyMoveIsDrawnWhereItWillBeOnScreen() {
        val m = CursorMotion(leadNs = 0, maxLeadPx = 1000.0)
        // 10 px every 16 ms on the computer's clock, arriving 5 ms later.
        m.add(0, 0, 0, 5 * ms)
        m.add(10, 0, 16 * ms, 21 * ms)
        // Refresh at 29 ms: 8 ms after the newest move (16 + 5 = 21), so 5 px further.
        assertEquals(CursorMotion.Frame(15, 0, true), m.at(29 * ms))
    }

    @Test
    fun unevenArrivalStillGivesEvenMotion() {
        val m = CursorMotion(leadNs = 0, maxLeadPx = 1000.0)
        // Even on the computer (every 16 ms, 10 px), uneven on the network (5, 15, 6 ms late).
        m.add(0, 0, 0, 5 * ms)
        m.add(10, 0, 16 * ms, 31 * ms)
        m.add(20, 0, 32 * ms, 38 * ms)
        // The clock mapping uses the fastest delay (5 ms): the newest move counts as at 37 ms.
        // At 45 ms the pointer is 8 ms of speed (10 px / 16 ms) past it: 25 px.
        assertEquals(CursorMotion.Frame(25, 0, true), m.at(45 * ms))
    }

    @Test
    fun guessIsCappedInTimeAndDistance() {
        val m = CursorMotion(leadNs = 0, maxAheadNs = 40 * ms, maxLeadPx = 1000.0)
        m.add(0, 0, 0, 0)
        m.add(10, 0, 10 * ms, 10 * ms)
        // 30 ms after the newest move: still within the 45 ms stop, but at most 40 ms ahead... here 30.
        assertEquals(CursorMotion.Frame(40, 0, true), m.at(40 * ms))
        val c = CursorMotion(leadNs = 0, maxLeadPx = 20.0)
        c.add(0, 0, 0, 0)
        c.add(100, 0, 10 * ms, 10 * ms)
        assertEquals(CursorMotion.Frame(120, 0, true), c.at(30 * ms))
    }

    @Test
    fun stoppedPointerIsDrawnExactly() {
        val m = CursorMotion(leadNs = 0, maxLeadPx = 1000.0)
        m.add(0, 0, 0, 0)
        m.add(10, 0, 16 * ms, 16 * ms)
        val f = m.at(100 * ms)!!
        assertEquals(10, f.x)
        assertFalse(f.moving)
    }

    @Test
    fun aJumpIsNotExtrapolated() {
        val m = CursorMotion(leadNs = 0, maxLeadPx = 1000.0)
        m.add(0, 0, 0, 0)
        m.add(900, 0, 16 * ms, 16 * ms)
        assertEquals(CursorMotion.Frame(900, 0, true), m.at(24 * ms))
    }

    @Test
    fun movesWithoutComputerTimeUseArrival() {
        val m = CursorMotion(leadNs = 0, maxLeadPx = 1000.0)
        m.add(0, 0, -1, 0)
        m.add(10, 0, -1, 10 * ms)
        val f = m.at(15 * ms)!!
        assertEquals(15, f.x)
        assertTrue(f.moving)
    }

    @Test
    fun resetForgets() {
        val m = CursorMotion()
        m.add(0, 0, 0, 0)
        m.reset()
        assertNull(m.at(1 * ms))
    }
}
