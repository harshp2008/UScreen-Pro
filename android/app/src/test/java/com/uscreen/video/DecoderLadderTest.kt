package com.uscreen.video

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The decoder ladder's rules (records 114 and 135). */
class DecoderLadderTest {
    private var clock = 0L
    private val events = mutableListOf<String>()
    private val notes = mutableListOf<Boolean>()

    private fun ladder() = DecoderLadder({ clock }, log = { e, d -> events += "$e $d" }).also {
        it.onPictureOnSoftware = { on -> notes += on }
    }

    private fun DecoderLadder.show(n: Int, software: Boolean) = repeat(n) { onFrameShown(software) }

    /** Down to software the way 26 Dec went: tier 0 refused, then two stalls at tier 1. */
    private fun DecoderLadder.toSoftware() {
        onRefused(2560L * 1600, "refused")
        onStall("stall one")
        onStall("stall two")
        assertEquals(DecoderLadder.SOFTWARE, tier)
    }

    @Test
    fun `starts on the video chip with the note off`() {
        val l = ladder()
        assertEquals(0, l.tier)
        l.show(100, software = false)
        assertFalse(l.pictureOnSoftware)
        assertTrue(notes.isEmpty())
    }

    @Test
    fun `tier 0 refused at the screen size gets one more try at the smaller stream size`() {
        val l = ladder()
        l.onRefused(2560L * 1600, "refused")
        assertEquals(1, l.tier)
        assertTrue(l.onStreamSize(1472L * 920))
        assertEquals(0, l.tier)
        // Refused again at the stream's own size: tier 1 for good, no loop.
        l.onRefused(1472L * 920, "refused")
        assertEquals(1, l.tier)
        assertFalse(l.onStreamSize(1472L * 920))
        assertEquals(1, l.tier)
    }

    @Test
    fun `no tier 0 retry when tier 1 came from stalls, or the stream is not smaller`() {
        val l = ladder()
        l.onStall("a")
        l.onStall("b")
        assertEquals(1, l.tier)
        assertFalse(l.onStreamSize(1472L * 920))
        val m = ladder()
        m.onRefused(1472L * 920, "refused")
        assertFalse(m.onStreamSize(1472L * 920))
        assertFalse(m.onStreamSize(0))
    }

    @Test
    fun `three stuck resets in 20 s are one stall, and two stalls move down a tier`() {
        val l = ladder()
        assertFalse(l.onStuck()); clock += 1_000
        assertFalse(l.onStuck()); clock += 1_000
        assertTrue(l.onStuck())
        assertEquals(0, l.tier)
        clock += 1_000
        assertFalse(l.onStuck()); clock += 1_000
        assertFalse(l.onStuck()); clock += 1_000
        assertTrue(l.onStuck())
        assertEquals(1, l.tier)
    }

    @Test
    fun `stuck resets more than 20 s apart never add up`() {
        val l = ladder()
        repeat(10) {
            assertFalse(l.onStuck())
            clock += 10_001
        }
        assertEquals(0, l.tier)
    }

    @Test
    fun `thirty frames shown clear a lone stall`() {
        val l = ladder()
        l.onStall("one")
        l.show(30, software = false)
        l.onStall("another, much later")
        assertEquals(0, l.tier)
    }

    @Test
    fun `a fresh decoder may wait 2 s for an input buffer, a running one 1 s`() {
        val l = ladder()
        assertEquals(2_000L, l.stuckLimitMs(0))
        assertEquals(2_000L, l.stuckLimitMs(29))
        assertEquals(1_000L, l.stuckLimitMs(30))
        // The slowest waits of 25 and 26 Dec (200 to 260 ms) are not stuck any more.
        assertTrue(260 < l.stuckLimitMs(1_000_000))
    }

    @Test
    fun `the note shows with the first software frame, not before`() {
        val l = ladder()
        l.toSoftware()
        assertFalse(l.pictureOnSoftware)
        l.onFrameShown(software = true)
        assertTrue(l.pictureOnSoftware)
        assertEquals(listOf(true), notes)
    }

    @Test
    fun `a try after 30 s that shows 30 chip frames clears the note and resets the wait`() {
        val l = ladder()
        l.toSoftware()
        l.show(10, software = true)
        clock += 29_999
        assertFalse(l.retryDue())
        clock += 1
        assertTrue(l.retryDue())
        l.startRetry()
        assertEquals(0, l.tier)
        assertTrue(l.retryInFlight)
        l.show(29, software = false)
        assertTrue("29 chip frames are not enough yet", l.pictureOnSoftware)
        l.onFrameShown(software = false)
        assertFalse(l.pictureOnSoftware)
        assertFalse(l.retryInFlight)
        assertEquals(DecoderLadder.RETRY_FIRST_MS, l.retryDelayMs)
        assertEquals(listOf(true, false), notes)
        assertTrue(events.any { it.startsWith("hw_back") })
    }

    @Test
    fun `failed tries double the wait up to two minutes, and the note stays on`() {
        val l = ladder()
        l.toSoftware()
        l.show(5, software = true)
        val waits = mutableListOf<Long>()
        repeat(4) {
            clock += l.retryDelayMs
            assertTrue(l.retryDue())
            l.startRetry()
            l.onStall("the try stalled")
            assertEquals(DecoderLadder.SOFTWARE, l.tier)
            waits += l.retryDelayMs
            l.show(5, software = true)
        }
        assertEquals(listOf(60_000L, 120_000L, 120_000L, 120_000L), waits)
        assertTrue(l.pictureOnSoftware)
        assertEquals(listOf(true), notes)
    }

    @Test
    fun `one stuck reset ends a try`() {
        val l = ladder()
        l.toSoftware()
        clock += l.retryDelayMs
        l.startRetry()
        assertTrue(l.onStuck())
        assertEquals(DecoderLadder.SOFTWARE, l.tier)
        assertFalse(l.retryInFlight)
    }

    @Test
    fun `a try refused at tier 0 goes on at tier 1`() {
        val l = ladder()
        l.toSoftware()
        clock += l.retryDelayMs
        l.startRetry()
        l.onRefused(2560L * 1600, "refused")
        assertEquals(1, l.tier)
        assertTrue(l.retryInFlight)
        l.show(30, software = false)
        assertFalse(l.retryInFlight)
        assertEquals(1, l.tier)
    }

    @Test
    fun `a codec error on software stays on software`() {
        val l = ladder()
        l.toSoftware()
        l.onCodecFailed("software decoder died")
        assertEquals(DecoderLadder.SOFTWARE, l.tier)
    }

    @Test
    fun `time to the next try counts down only on software`() {
        val l = ladder()
        assertEquals(-1L, l.msToRetry())
        l.toSoftware()
        clock += 10_000
        assertEquals(20_000L, l.msToRetry())
        clock += 25_000
        assertEquals(0L, l.msToRetry())
    }

    /**
     * 26 Dec 13:33:48 on Harsh's tablet, replayed: the try at tier 0 was refused (0x44c) at the
     * screen size, tier 1 started, took the setup info and then gave no input buffer for 0.3 s
     * while it set up its output. The old rule (200 ms, and one stuck ends a try) sent it back to
     * software for 10 minutes, 19 times in a row. Now the wait is inside the fresh decoder's
     * 2 s, the chip shows its frames and the note goes away.
     */
    @Test
    fun `the failed tries of 26 Dec now succeed`() {
        val l = ladder()
        l.toSoftware()
        l.show(100, software = true)
        clock += l.retryDelayMs
        l.startRetry()
        l.onRefused(2560L * 1600, "CodecException code 1100")
        assertEquals(1, l.tier)
        val waitedMs = 300L
        assertTrue(waitedMs < l.stuckLimitMs(0))
        l.show(30, software = false)
        assertFalse(l.pictureOnSoftware)
        assertFalse(l.retryInFlight)
        assertEquals(listOf(true, false), notes)
    }

    @Test
    fun `a chip that has really stopped reaches software in about 5 s`() {
        val l = ladder()
        l.onRefused(2560L * 1600, "refused") // tier 1, as on this tablet before the fix
        l.show(100, software = false)
        // The running decoder waits 1 s for an input buffer: one stuck reset, not yet a stall.
        clock += l.stuckLimitMs(100)
        assertFalse(l.onStuck(100))
        // Each rebuilt decoder freezes before its first frame: a stall each, software after two.
        clock += l.stuckLimitMs(0)
        assertTrue(l.onStuck(0))
        assertEquals(1, l.tier)
        clock += l.stuckLimitMs(0)
        assertTrue(l.onStuck(0))
        assertEquals(DecoderLadder.SOFTWARE, l.tier)
        assertEquals(5_000L, clock)
    }

    @Test
    fun `the aged chip's waits of up to 260 ms are not stuck any more`() {
        val l = ladder()
        // 26 Dec 05:00: worst decode 258 ms, input waits around 200 to 300 ms once a second.
        assertTrue(l.stuckLimitMs(100) > 300)
        assertTrue(l.stuckLimitMs(0) > 300)
    }
}
