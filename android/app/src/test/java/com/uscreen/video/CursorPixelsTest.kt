package com.uscreen.video

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The tablet-drawn cursor's pixel conversion (experiment 107). */
class CursorPixelsTest {
    @Test
    fun `an opaque pixel keeps its colour and the little-endian byte order is read right`() {
        // Opaque red as DRM stores it: B=00 G=00 R=FF A=FF.
        val px = CursorPixels.fromLittleEndianPremultiplied(byteArrayOf(0, 0, -1, -1), 1, 1)
        assertArrayEquals(intArrayOf(0xFFFF0000.toInt()), px)
    }

    @Test
    fun `a transparent pixel is fully transparent`() {
        assertEquals(0, CursorPixels.unpremultiply(0, 10, 20, 30))
    }

    @Test
    fun `a half-transparent edge pixel is brought back to its full colour`() {
        // White at alpha 128 is stored premultiplied as 128,128,128.
        assertEquals((128 shl 24) or 0xFFFFFF, CursorPixels.unpremultiply(128, 128, 128, 128))
    }

    @Test
    fun `data of the wrong size is refused`() {
        assertNull(CursorPixels.fromLittleEndianPremultiplied(ByteArray(12), 2, 2))
    }
}
