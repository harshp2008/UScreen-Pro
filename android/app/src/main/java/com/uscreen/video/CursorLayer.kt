/*
 * Tablet-drawn cursor on its own compositor layer (experiment 107, second step).
 */
package com.uscreen.video

import android.graphics.Bitmap
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.PorterDuff
import android.graphics.RectF
import android.os.Build
import android.util.Log
import android.view.Surface
import android.view.SurfaceControl
import android.view.View
import androidx.annotation.RequiresApi
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * Draws the computer's pointer on a small layer of its own, placed straight above the app's window
 * by the system compositor, and moves it by changing the layer's position only.
 *
 * Why: drawn as part of the app's window ([CursorOverlayView]), every move made the app redraw a
 * full-screen window, which took about 33 ms from the start of a frame to the screen on the
 * SM-X616B (experiment 107, 17 Dec), plus the wait for that frame. Moving a layer skips the app's
 * drawing entirely: the position goes to the compositor in a transaction, which it applies at its
 * next refresh (11 ms at 90 Hz).
 *
 * The cursor picture is drawn into the layer once per shape. Calls come from the input socket's
 * thread; the layer is set up and torn down from the UI thread; [lock] keeps the two apart.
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
    private var x = 0
    private var y = 0
    private var modeW = 0
    private var modeH = 0
    private var hasPos = false
    private var shown = false
    /** Where the pointer is drawn: [x], [y] or a little ahead of them ([predictor]). */
    private var drawX = 0
    private var drawY = 0
    private val predictor = CursorPredictor()
    /** Counts moves, so a settle that a newer move overtook does nothing. */
    private var moveSeq = 0L
    private val settler = Executors.newSingleThreadScheduledExecutor { r -> Thread(r, "cursor-settle").apply { isDaemon = true } }

    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val dst = RectF()
    private val loc = IntArray(2)

    private val stats = LatencyStats()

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
                Log.i(TAG, "Cursor layer has a window")
            }
            updateLocked(0L)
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
            updateLocked(0L)
        }
    }

    override fun onCursorMove(x: Int, y: Int, modeW: Int, modeH: Int) {
        val received = System.nanoTime()
        synchronized(lock) {
            this.x = x
            this.y = y
            this.modeW = modeW
            this.modeH = modeH
            hasPos = true
            val at = if (PREDICT) predictor.onMove(x, y, received) else CursorPredictor.Point(x, y)
            drawX = at.x
            drawY = at.y
            val seq = ++moveSeq
            updateLocked(received)
            if (PREDICT && (at.x != x || at.y != y)) {
                settler.schedule({ settle(seq) }, SETTLE_MS, TimeUnit.MILLISECONDS)
            }
        }
    }

    /** No move came for [SETTLE_MS] after move [seq]: put the cursor exactly where the computer has it. */
    private fun settle(seq: Long) {
        synchronized(lock) {
            if (seq != moveSeq) return
            val at = predictor.settle()
            if (at.x == drawX && at.y == drawY) return
            drawX = at.x
            drawY = at.y
            updateLocked(0L)
        }
    }

    override fun onCursorGone() {
        synchronized(lock) {
            bitmap = null
            hasPos = false
            predictor.reset()
            moveSeq++
            updateLocked(0L)
        }
    }

    /**
     * Bring the layer in line with the state: hidden, or showing the right picture at the right
     * spot. [received] is when the move that caused this arrived, for the latency log (0: not a move).
     */
    private fun updateLocked(received: Long) {
        val bmp = bitmap
        val vw = view.width
        val vh = view.height
        val t = SurfaceControl.Transaction()
        if (bmp == null || !hasPos || modeW <= 0 || modeH <= 0 || vw <= 0 || vh <= 0) {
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
        if (received != 0L) stats.track(t, received)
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
     * Measures, on the tablet, how long a cursor move takes from arriving on the socket to the
     * compositor applying it (latch) and, where the system gives one, to the screen (present
     * fence). A transaction that only moves a layer may come back with no present fence; then
     * latch plus one refresh is the time to the screen. Logs every 5 seconds under the tag
     * CursorLayer: `adb logcat -s CursorLayer`. Android 14 and later only.
     */
    private class LatencyStats {
        private val exec = Executors.newSingleThreadExecutor { r -> Thread(r, "cursor-latency").apply { isDaemon = true } }
        private val latch = ArrayList<Long>()
        private val present = ArrayList<Long>()
        /** Move arrival to the compositor's "transaction completed" callback reaching the app. */
        private val done = ArrayList<Long>()
        private var lastRaw = ""
        private var callbacks = 0
        private var noFence = 0
        private var windowStart = 0L

        fun track(t: SurfaceControl.Transaction, received: Long) {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) return
            t.addTransactionCompletedListener(exec) { st ->
                val arrived = System.nanoTime()
                try {
                    callbacks++
                    done.add(arrived - received)
                    val l = st.latchTimeNanos
                    lastRaw = "received=$received latch=$l arrived=$arrived"
                    if (l > received) latch.add(l - received)
                    val fence = st.presentFence
                    try {
                        if (fence.isValid && fence.await(java.time.Duration.ofMillis(200))) {
                            val p = fence.signalTime
                            if (p > received) present.add(p - received) else noFence++
                        } else {
                            noFence++
                        }
                    } finally {
                        fence.close()
                    }
                } catch (e: Throwable) {
                    Log.w(TAG, "Latency sample failed: $e")
                }
                report()
            }
        }

        private fun pct(xs: ArrayList<Long>): String {
            if (xs.isEmpty()) return "none"
            xs.sort()
            return "p50 %.1f ms, p90 %.1f ms, max %.1f ms".format(xs[xs.size / 2] / 1e6, xs[(xs.size * 9) / 10] / 1e6, xs.last() / 1e6)
        }

        /** Runs on [exec] only. */
        private fun report() {
            val now = System.nanoTime()
            if (windowStart == 0L) windowStart = now
            if (now - windowStart < TimeUnit.SECONDS.toNanos(5)) return
            Log.i(TAG, "moves $callbacks: to completed callback ${pct(done)}; to latch ${pct(latch)}; to screen ${pct(present)} (no fence $noFence) [$lastRaw]")
            done.clear()
            latch.clear()
            present.clear()
            callbacks = 0
            noFence = 0
            windowStart = now
        }
    }

    companion object {
        private const val TAG = "CursorLayer"
        /** Draw the pointer a little ahead of the last move ([CursorPredictor]). */
        private const val PREDICT = true
        /** With no move for this long, the pointer has stopped: drop the guess. About two moves. */
        private const val SETTLE_MS = 34L
    }
}
