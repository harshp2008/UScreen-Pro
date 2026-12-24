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
        val m = CursorMotion(leadNs = 0, maxLeadPx = 1000.0, maxDelayNs = 0)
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
    fun movesArrivingInPairsStillGiveAPointerThatNeverStands() {
        // The USB link delivers two moves together every 32 ms. The computer saw one every 16 ms.
        val m = CursorMotion(leadNs = 0)
        for (k in 0 until 40) {
            val arrival = 16 * ms * (k or 1) + 5 * ms
            m.add(10 * k, 0, 16 * ms * k, arrival)
        }
        // The wait has grown to cover the late half: 16 ms.
        assertEquals(16 * ms, m.delayNs)
        // Refreshes every 11 ms between the last pairs: the pointer moves forward every time.
        val m2 = CursorMotion(leadNs = 0)
        var prev = -1
        var k = 0
        var frame = 0L
        while (k < 40) {
            val arrival = 16 * ms * (k or 1) + 5 * ms
            while (frame < arrival) {
                val f = m2.at(frame)
                if (f != null && k > 20) {
                    assertTrue("pointer stood still or went back at $frame", f.x > prev)
                    assertTrue("pointer jumped at $frame", f.x - prev < 20)
                }
                if (f != null) prev = f.x
                frame += 11 * ms
            }
            m2.add(10 * k, 0, 16 * ms * k, arrival)
            if (k and 1 == 0) {
                k++
                m2.add(10 * k, 0, 16 * ms * k, arrival)
            }
            k++
        }
    }

    @Test
    fun aStopEasesBackWithoutAJump() {
        val m = CursorMotion(leadNs = 0, maxDelayNs = 0)
        for (k in 0 until 10) m.add(20 * k, 0, 16 * ms * k, 16 * ms * k)
        // The pointer stops at 180. Refreshes every 11 ms after the last move.
        var prev = m.at(144 * ms)!!.x
        var frame = 155L * ms
        var last: CursorMotion.Frame? = null
        while (frame < 260 * ms) {
            val f = m.at(frame)!!
            assertTrue("pointer jumped at $frame", kotlin.math.abs(f.x - prev) <= 20)
            prev = f.x
            last = f
            frame += 11 * ms
        }
        assertEquals(180, last!!.x)
        assertFalse(last.moving)
    }

    @Test
    fun theWaitNeverPassesItsCap() {
        val m = CursorMotion(maxDelayNs = 10 * ms)
        for (k in 0 until 20) m.add(k, 0, 16 * ms * k, 16 * ms * k + (if (k % 2 == 0) 50 * ms else 0))
        assertEquals(10 * ms, m.delayNs)
    }

    @Test
    fun resetForgets() {
        val m = CursorMotion()
        m.add(0, 0, 0, 0)
        m.reset()
        assertNull(m.at(1 * ms))
    }

    @Test
    fun unevenComputerReportsNeverOvershoot() {
        // Record 116: GNOME under load reports the pointer 60 ms apart. The drawn pointer must only
        // ever move forward and never pass the newest move that has arrived.
        val m = CursorMotion()
        var lastDrawn = -1
        var frame = 0L
        for (i in 0 until 20) {
            val host = i * 60 * ms
            m.add(i * 30, 0, host, host + 5 * ms)
            val newestX = i * 30
            // Refreshes every 11 ms until the next move arrives.
            while (frame < host + 65 * ms) {
                if (frame >= host + 5 * ms) {
                    val f = m.at(frame)!!
                    if (i >= 3) {
                        assertTrue("drew ${f.x} past the newest move $newestX", f.x <= newestX)
                        assertTrue("went back from $lastDrawn to ${f.x}", f.x >= lastDrawn)
                    }
                    lastDrawn = f.x
                }
                frame += 11 * ms
            }
        }
        assertTrue(m.catchUp)
    }

    @Test
    fun evenComputerReportsStayInNormalMode() {
        val m = CursorMotion()
        for (i in 0 until 20) m.add(i * 10, 0, i * 16 * ms, i * 16 * ms + 5 * ms)
        assertFalse(m.catchUp)
    }
}
