#!/usr/bin/env python3
"""Second sharpen patch: decide from the real stream size (decoder output crop), not the
screen-size hint in formatWidth/formatHeight. Run from the worktree root."""
import pathlib, sys

p = pathlib.Path("android/app/src/main/java/com/uscreen/video/VideoReceiver.kt")
s = p.read_text()

def rep(old, new):
    global s
    n = s.count(old)
    if n != 1:
        sys.exit(f"expected 1 match, got {n}: {old[:60]!r}")
    s = s.replace(old, new)

rep("""    @Volatile var formatHeight = 1080
""", """    @Volatile var formatHeight = 1080

    /** The real picture size, from the decoder's output crop; 0 until the first frame says. */
    @Volatile private var streamW = 0
    @Volatile private var streamH = 0
    /** The input size the sharpen pass was built for at the last setup (0 when it is off). */
    @Volatile private var sharpenInW = 0
    @Volatile private var sharpenInH = 0
    /** Set when the GL pass could not start on this device; stops a rebuild loop. */
    @Volatile private var sharpenBroken = false
""")

rep("""            val sharpenMode = effectiveSharpenMode()
            val target = if (sharpenMode != SharpenRenderer.MODE_OFF &&
                formatWidth.toLong() * formatHeight.toLong() < outputPixels
            ) {
                sharpen = SharpenRenderer.create(surface, formatWidth, formatHeight, sharpenMode)
                sharpen?.inputSurface ?: surface
            } else surface
            DecoderLog.event(
                "sharpen",
                if (sharpen != null) "${SharpenRenderer.modeName(sharpenMode)} ${formatWidth}x$formatHeight to the screen"
                else "off (${SharpenRenderer.modeName(sharpenMode)} asked, stream ${formatWidth}x$formatHeight, screen $outputPixels px)"
            )""", """            // formatWidth/formatHeight is only the screen-size hint; the real stream size is known
            // once the decoder's first output format arrives (see INFO_OUTPUT_FORMAT_CHANGED).
            val sharpenMode = effectiveSharpenMode()
            val inW = streamW
            val inH = streamH
            sharpenInW = 0
            sharpenInH = 0
            val target = if (sharpenMode != SharpenRenderer.MODE_OFF && inW > 0 && inH > 0 &&
                inW.toLong() * inH.toLong() < outputPixels
            ) {
                sharpen = SharpenRenderer.create(surface, inW, inH, sharpenMode)
                if (sharpen != null) { sharpenInW = inW; sharpenInH = inH } else sharpenBroken = true
                sharpen?.inputSurface ?: surface
            } else surface
            DecoderLog.event(
                "sharpen",
                if (sharpen != null) "${SharpenRenderer.modeName(sharpenMode)} ${inW}x$inH to the screen"
                else "off (${SharpenRenderer.modeName(sharpenMode)} asked, stream ${inW}x$inH, screen $outputPixels px)"
            )""")

rep("""                    } else if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                        Log.i(TAG, "Decoder output format: ${codec.outputFormat}")
                    }""", """                    } else if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                        Log.i(TAG, "Decoder output format: ${codec.outputFormat}")
                        noteStreamSize(codec.outputFormat)
                    }""")

rep("""    /**
     * Settings changed the sharpen choice: rebuild the decoder so the new path takes effect.
     */""", """    /**
     * The decoder told us the real picture size. When the sharpen choice for that size differs
     * from what the decoder was built with (on vs off, or a different input size), rebuild once.
     * Runs on the output thread, so the rebuild goes to its own thread.
     */
    private fun noteStreamSize(fmt: MediaFormat) {
        val w = try {
            if (fmt.containsKey("crop-right")) fmt.getInteger("crop-right") - fmt.getInteger("crop-left") + 1
            else fmt.getInteger(MediaFormat.KEY_WIDTH)
        } catch (_: Exception) { return }
        val h = try {
            if (fmt.containsKey("crop-bottom")) fmt.getInteger("crop-bottom") - fmt.getInteger("crop-top") + 1
            else fmt.getInteger(MediaFormat.KEY_HEIGHT)
        } catch (_: Exception) { return }
        if (w <= 0 || h <= 0) return
        streamW = w
        streamH = h
        val mode = effectiveSharpenMode()
        val wanted = !sharpenBroken && mode != SharpenRenderer.MODE_OFF &&
            w.toLong() * h.toLong() < outputPixels
        val active = sharpenInW > 0
        if (wanted != active || (active && (sharpenInW != w || sharpenInH != h))) {
            DecoderLog.event("sharpen", "stream is ${w}x$h, rebuilding for the sharpen choice")
            Thread { resetCodec("stream size ${w}x$h") }.start()
        }
    }

    /**
     * Settings changed the sharpen choice: rebuild the decoder so the new path takes effect.
     */""")

p.write_text(s)
print("patched")
