/*
 * Pixel conversion for the tablet-drawn cursor (experiment 107), kept free of Android classes so
 * it runs in plain JVM unit tests.
 */
package com.uscreen.video

/** Converts the host's cursor pixels into the colour ints a Bitmap is built from. */
object CursorPixels {
    /**
     * DRM ARGB8888 bytes (little-endian words: B, G, R, A per pixel, alpha premultiplied) to
     * straight-alpha ARGB colour ints. Null when [bytes] is not exactly [w] x [h] pixels.
     */
    fun fromLittleEndianPremultiplied(bytes: ByteArray, w: Int, h: Int): IntArray? {
        if (w <= 0 || h <= 0 || bytes.size != w * h * 4) return null
        val px = IntArray(w * h)
        for (i in px.indices) {
            val o = i * 4
            px[i] = unpremultiply(
                bytes[o + 3].toInt() and 0xFF,
                bytes[o + 2].toInt() and 0xFF,
                bytes[o + 1].toInt() and 0xFF,
                bytes[o].toInt() and 0xFF,
            )
        }
        return px
    }

    /** One straight-alpha colour int from premultiplied channels. */
    fun unpremultiply(a: Int, r: Int, g: Int, b: Int): Int {
        if (a == 0) return 0
        if (a == 255) return (0xFF shl 24) or (r shl 16) or (g shl 8) or b
        val rr = minOf(255, (r * 255 + a / 2) / a)
        val gg = minOf(255, (g * 255 + a / 2) / a)
        val bb = minOf(255, (b * 255 + a / 2) / a)
        return (a shl 24) or (rr shl 16) or (gg shl 8) or bb
    }
}
