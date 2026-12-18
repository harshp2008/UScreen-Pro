/*
 * Tablet-drawn cursor on its own compositor layer (experiment 107, second and third steps).
 */
package com.uscreen.video

import android.graphics.Bitmap
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.PorterDuff
import android.graphics.RectF
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import android.view.Choreographer
import android.view.Surface
import android.view.SurfaceControl
import android.view.View
import androidx.annotation.RequiresApi

/**
 * Draws the computer's pointer on a small layer of its own, placed straight above the app's window
 * by the system compositor, and moves it by changing the layer's position only.
 *
 * Why a layer: drawn as part of the app's window ([CursorOverlayView]), every move made the app
 * redraw a full-screen window, which took about 33 ms from the start of a frame to the screen on
 * the SM-X616B (experiment 107, 17 Dec), at about 30 redraws a second. Moving a layer skips the
 * app's drawing: the compositor shows it on a hardware overlay plane.
 *
 * Why at every refresh: the computer sends about 60 moves a second, unevenly spaced by the
 * network; the screen refreshes 90 times a second. Placing each move as it came made fast motion
 * hop. Now moves only feed [motion], and a frame callback on the screen's refresh places
 * the layer where [CursorMotion] says the pointer is when that frame shows. With [SMOOTH] off,
 * each move is placed as it arrives, as in the second step.
 *
 * The cursor picture is drawn into the layer once per shape. Calls come from the input socket's
 * thread, frames from the shared cursor-vsync thread; the layer is set up and torn down from the UI thread;
 * [lock] keeps them apart.
 *
 * [view] is the video view; the pointer is placed relative to it, scaled from host pixels to its
 * size, as [CursorOverlayView] did.
 */
@RequiresApi(Build.VERSION_CODES.TIRAMISU)
class CursorLayer(private val view: View) : CursorSink {
    private val lock = Any()
    private var root: android.view.AttachedSurfaceControl? = null
    private var sc: SurfaceControl? = null
    private var surface: Surface? = null
    /** Size of the layer's buffer in screen pixels, and the picture it holds. */
    private var bufW = 0
    private var bufH = 0
    private var drawnFor: Bitmap? = null
    private var drawnScaleX = 0f
    private var drawnScaleY = 0f

    private var bitmap: Bitmap? = null
    private var hotX = 0
    private var hotY = 0
    private var modeW = 0
    private var modeH = 0
    private var hasPos = false
    private var shown = false
    /** The app hides the pointer (a waiting or switch screen is up, record 113). */
    private var hiddenByApp = false
    /** Where the pointer is drawn now, host pixels. */
    private var drawX = 0
    private var drawY = 0

    private val motion = CursorMotion()
    /** A frame callback is posted and will run: no need to post another. */
    private var framePending = false
    private val frameCallback = Choreographer.FrameCallback { onFrame(it) }

    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val dst = RectF()
    private val loc = IntArray(2)
    private val stats = MotionStats()

    /**
     * Use the window that holds [view] from now on. UI thread; safe to call again. The layer itself
     * is made when there is a picture to show, at that picture's size.
     */
    fun attach() {
        synchronized(lock) {
            val r = view.rootSurfaceControl ?: run {
                Log.w(TAG, "No window yet: the cursor layer waits for the next attach")
                return
            }
            if (r !== root) {
                releaseLocked()
                root = r
                Log.i(TAG, "Cursor layer has a window (smooth motion ${if (SMOOTH) "on" else "off"})")
            }
            updateLocked()
        }
    }

    /** Make (or remake at a new size) the layer above the window. Null if there is no window. */
    private fun layerLocked(w: Int, h: Int): SurfaceControl? {
        val existing = sc
        if (existing != null && existing.isValid && w == bufW && h == bufH) return existing
        releaseLocked()
        val r = root ?: return null
        val built = SurfaceControl.Builder()
            .setName("uscreen-cursor")
            .setFormat(PixelFormat.TRANSLUCENT)
            .setBufferSize(w, h)
            .setHidden(true)
            .build()
        val reparent = r.buildReparentTransaction(built)
        if (reparent == null) {
            built.release()
            Log.w(TAG, "Window refused the cursor layer")
            return null
        }
        reparent.setLayer(built, Int.MAX_VALUE).apply()
        sc = built
        surface = Surface(built)
        bufW = w
        bufH = h
        drawnFor = null
        shown = false
        return built
    }

    /** Drop the layer (the window or the video view is going away). UI thread. */
    fun detach() {
        synchronized(lock) {
            releaseLocked()
            root = null
        }
    }

    private fun releaseLocked() {
        surface?.release()
        surface = null
        sc?.let {
            if (it.isValid) SurfaceControl.Transaction().reparent(it, null).apply()
            it.release()
        }
        sc = null
        drawnFor = null
        shown = false
    }

    override fun onCursorShape(bitmap: Bitmap?, hotX: Int, hotY: Int) {
        synchronized(lock) {
            this.bitmap = bitmap
            this.hotX = hotX
            this.hotY = hotY
            updateLocked()
        }
    }

    override fun onCursorMove(x: Int, y: Int, modeW: Int, modeH: Int, hostUs: Long) {
        val arrival = System.nanoTime()
        synchronized(lock) {
            this.modeW = modeW
            this.modeH = modeH
            hasPos = true
            stats.move(arrival, hostUs)
            if (!SMOOTH) {
                drawX = x
                drawY = y
                updateLocked()
                return
            }
            val first = motion.at(arrival) == null
            motion.add(x, y, if (hostUs >= 0) hostUs * 1000 else -1, arrival)
            stats.late(motion.lastLateNs, motion.delayNs, motion.gapQ90Ns, motion.catchUp)
            if (first || !shown) {
                // Nothing on screen yet: show it now rather than at the next refresh.
                drawX = x
                drawY = y
                updateLocked()
            }
            requestFrameLocked()
        }
    }

    override fun setHidden(hidden: Boolean) {
        synchronized(lock) {
            hiddenByApp = hidden
            updateLocked()
        }
    }

    override fun onCursorGone() {
        synchronized(lock) {
            bitmap = null
            hasPos = false
            motion.reset()
            updateLocked()
        }
    }

    private fun requestFrameLocked() {
        if (framePending) return
        framePending = true
        vsyncHandler.post {
            val c = choreographer
            if (c == null) {
                synchronized(lock) { framePending = false }
            } else {
                c.postFrameCallback(frameCallback)
            }
        }
    }

    /** One screen refresh: place the pointer for it, and ask for the next while it moves. */
    private fun onFrame(frameNs: Long) {
        synchronized(lock) {
            framePending = false
            val f = motion.at(frameNs) ?: return
            stats.frame(frameNs, f.x != drawX || f.y != drawY, f.moving)
            if (f.x != drawX || f.y != drawY) {
                drawX = f.x
                drawY = f.y
                updateLocked()
            }
            if (f.moving) {
                framePending = true
                choreographer?.postFrameCallback(frameCallback)
            }
        }
    }

    /** Bring the layer in line with the state: hidden, or showing the right picture at the right spot. */
    private fun updateLocked() {
        val bmp = bitmap
        val vw = view.width
        val vh = view.height
        val t = SurfaceControl.Transaction()
        if (hiddenByApp || bmp == null || !hasPos || modeW <= 0 || modeH <= 0 || vw <= 0 || vh <= 0) {
            val old = sc
            if (shown && old != null && old.isValid) t.setVisibility(old, false).apply()
            shown = false
            return
        }
        val sx = vw.toFloat() / modeW
        val sy = vh.toFloat() / modeH
        val w = maxOf(1, Math.ceil((bmp.width * sx).toDouble()).toInt())
        val h = maxOf(1, Math.ceil((bmp.height * sy).toDouble()).toInt())
        val layer = layerLocked(w, h) ?: return
        if (bmp !== drawnFor || sx != drawnScaleX || sy != drawnScaleY) {
            if (!drawLocked(bmp, sx, sy)) return
        }
        view.getLocationInWindow(loc)
        val left = loc[0] + (drawX - hotX) * sx
        val top = loc[1] + (drawY - hotY) * sy
        t.setPosition(layer, left, top)
        if (!shown) {
            t.setVisibility(layer, true)
            shown = true
        }
        t.apply()
    }

    /** Draw [bmp] scaled by ([sx], [sy]) into the layer's buffer (made at that size). */
    private fun drawLocked(bmp: Bitmap, sx: Float, sy: Float): Boolean {
        val s = surface ?: return false
        val canvas = try {
            s.lockHardwareCanvas()
        } catch (e: Exception) {
            Log.w(TAG, "Could not draw the cursor picture: ${e.message}")
            return false
        }
        try {
            canvas.drawColor(0, PorterDuff.Mode.CLEAR)
            dst.set(0f, 0f, bmp.width * sx, bmp.height * sy)
            canvas.drawBitmap(bmp, null, dst, paint)
        } finally {
            s.unlockCanvasAndPost(canvas)
        }
        drawnFor = bmp
        drawnScaleX = sx
        drawnScaleY = sy
        return true
    }

    /**
     * Logs every 5 seconds, under the tag CursorLayer (`adb logcat -s CursorLayer`), how often moves
     * came and how evenly, by the tablet's clock and by the computer's, how late they were compared
     * with the fastest recent move, how long the pointer waits for late moves, and how many refreshes
     * moved the pointer or left it standing while it was moving. Called under [lock].
     */
    private class MotionStats {
        private val arrivalGaps = ArrayList<Long>()
        private val hostGaps = ArrayList<Long>()
        private val lates = ArrayList<Long>()
        private var delayNs = 0L
        private var framesStill = 0
        private var lastArrival = 0L
        private var lastHostUs = -1L
        private var frames = 0
        private var framesMoved = 0
        private var windowStart = 0L

        fun move(arrival: Long, hostUs: Long) {
            if (lastArrival != 0L) arrivalGaps.add(arrival - lastArrival)
            if (hostUs >= 0 && lastHostUs >= 0) hostGaps.add((hostUs - lastHostUs) * 1000)
            lastArrival = arrival
            lastHostUs = hostUs
            report(arrival)
        }

        private var gapQ90Ns = 0L
        private var catchUpMoves = 0

        fun late(lateNs: Long, waitNs: Long, gapQ90: Long, catchUp: Boolean) {
            lates.add(lateNs)
            delayNs = waitNs
            gapQ90Ns = gapQ90
            if (catchUp) catchUpMoves++
        }

        fun frame(frameNs: Long, moved: Boolean, moving: Boolean) {
            frames++
            if (moved) framesMoved++ else if (moving) framesStill++
            report(frameNs)
        }

        private fun pct(xs: ArrayList<Long>): String {
            if (xs.isEmpty()) return "none"
            xs.sort()
            return "p10 %.1f, p50 %.1f, p90 %.1f, max %.1f ms".format(
                xs[xs.size / 10] / 1e6, xs[xs.size / 2] / 1e6, xs[(xs.size * 9) / 10] / 1e6, xs.last() / 1e6,
            )
        }

        private fun report(now: Long) {
            if (windowStart == 0L) windowStart = now
            if (now - windowStart < 5_000_000_000L) return
            if (arrivalGaps.size > 10) {
                Log.i(TAG, "moves ${arrivalGaps.size + 1}: gap on arrival ${pct(arrivalGaps)}; " +
                    "gap on the computer ${pct(hostGaps)}; late ${pct(lates)}; wait %.1f ms; ".format(delayNs / 1e6) +
                    "refreshes $frames, moved the pointer $framesMoved, stood still while moving $framesStill; " +
                    "computer gap p90 %.1f ms, catch-up on for $catchUpMoves moves (record 116)".format(gapQ90Ns / 1e6))
            }
            arrivalGaps.clear()
            hostGaps.clear()
            lates.clear()
            catchUpMoves = 0
            frames = 0
            framesMoved = 0
            framesStill = 0
            windowStart = now
        }
    }

    companion object {
        private const val TAG = "CursorLayer"
        /** Place the pointer at every screen refresh from [CursorMotion]; off: at each move. */
        private const val SMOOTH = true

        /** One thread for screen-refresh callbacks, shared by every cursor layer the app makes. */
        private val vsyncHandler: Handler by lazy {
            val thread = HandlerThread("cursor-vsync").apply { start() }
            Handler(thread.looper).also { h -> h.post { choreographer = Choreographer.getInstance() } }
        }
        @Volatile private var choreographer: Choreographer? = null
    }
}
