package com.uscreen.video

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Tests of the setup-info check that decides whether a fresh decoder's silence can count as a
 * stall (record 114, fix 1).
 */
class ParameterSetScanTest {
    private fun bytes(vararg b: Int) = ByteArray(b.size) { b[it].toByte() }

    /** An H.264 keyframe that starts with SPS and PPS carries the setup info. */
    @Test
    fun an_h264_keyframe_with_sps_carries_setup_info() {
        val idr = bytes(0, 0, 0, 1, 0x67, 0x42, 0x00, 0x1f, 0, 0, 0, 1, 0x68, 0xce, 0, 0, 1, 0x65, 0x88)
        assertTrue(hasParameterSets(idr, 0, idr.size, hevc = false))
    }

    /** A follow-on H.264 frame (slice NAL type 1) does not, which is what a rebuilt decoder got on 18 Dec. */
    @Test
    fun an_h264_follow_on_frame_does_not() {
        val p = bytes(0, 0, 0, 1, 0x41, 0x9a, 0x02, 0x03, 0, 0, 1, 0x41, 0x9b)
        assertFalse(hasParameterSets(p, 0, p.size, hevc = false))
    }

    /** An HEVC keyframe with a VPS/SPS in front carries it; a trailing frame doesn't. */
    @Test
    fun hevc_parameter_sets_are_found_and_trailing_frames_are_not() {
        val irap = bytes(0, 0, 0, 1, 0x40, 0x01, 0x0c, 0, 0, 1, 0x42, 0x01, 0x01, 0, 0, 1, 0x26, 0x01)
        val trail = bytes(0, 0, 0, 1, 0x02, 0x01, 0xd0, 0x04)
        assertTrue(hasParameterSets(irap, 0, irap.size, hevc = true))
        assertFalse(hasParameterSets(trail, 0, trail.size, hevc = true))
    }

    /** The scan starts at the offset it's given, so the packet header is never read as video. */
    @Test
    fun the_scan_starts_at_the_offset() {
        // A 5-byte frame header (type 1 + sequence) whose bytes happen to look like a start code and SPS.
        val packet = bytes(1, 0, 0, 1, 0x67, 0, 0, 0, 1, 0x41, 0x9a)
        assertFalse(hasParameterSets(packet, 5, packet.size - 5, hevc = false))
        assertTrue(hasParameterSets(packet, 0, packet.size, hevc = false))
    }

    /** A truncated or empty buffer is just "no setup info", never an exception. */
    @Test
    fun short_buffers_are_safe() {
        assertFalse(hasParameterSets(ByteArray(0), 0, 0, hevc = false))
        assertFalse(hasParameterSets(bytes(0, 0, 1), 0, 3, hevc = false))
    }
}
