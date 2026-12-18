/*
 * Tablet-drawn cursor (experiment 107): draws the computer's mouse pointer on top of the video.
 */
package com.uscreen.video

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.util.Base64
import android.util.Log
import android.view.View

/**
 * Receives the pointer's picture and position from the host's input socket.
 * Called on the socket's thread; implementations must hand the work to the UI thread.
 */
interface CursorSink {
    /** The pointer looks like [bitmap] now (hot spot in host pixels), or is hidden when [bitmap] is null. */
    fun onCursorShape(bitmap: Bitmap?, hotX: Int, hotY: Int)
    /**
     * The cursor's top-left corner is at ([x], [y]) on a host output of [modeW] x [modeH] pixels.
     * [hostUs] is when the computer saw the move, in microseconds of its own clock, or -1 when the
     * computer side is too old to say.
     */
    fun onCursorMove(x: Int, y: Int, modeW: Int, modeH: Int, hostUs: Long)
    /** Nothing reports the pointer any more (the socket closed): draw nothing. */
    fun onCursorGone()
    /**
     * Hide the pointer while [hidden] is true: a waiting or switch screen covers the picture, so a
     * pointer moving over it looks wrong (record 113). The host's moves are still taken in.
     */
    fun setHidden(hidden: Boolean) {}
}

/**
 * A transparent view stacked over the video SurfaceView that draws the pointer itself.
 *
 * The computer leaves the pointer out of the video and sends where it is instead, 50 to 60 times
 * a second (experiment 107). Drawing it here means the arrow moves as soon as the message lands,
 * instead of waiting for the next encoded frame (about 10 new pictures a second, about 75 ms
 * behind), and nothing on the computer has to paint the arrow into the picture, which is what left
 * trails on the laptop screen.
 *
 * It never takes touches or hover: it is not clickable or focusable, so the parent hands every
 * event on to the SurfaceView below it, where input capture listens.
 */
class CursorOverlayView(context: Context) : View(context), CursorSink {
    @Volatile private var bitmap: Bitmap? = null
    @Volatile private var hotX = 0
    @Volatile private var hotY = 0
    @Volatile private var x = 0
    @Volatile private var y = 0
    @Volatile private var modeW = 0
    @Volatile private var modeH = 0
    @Volatile private var hasPos = false
    @Volatile private var hiddenByApp = false

    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val dst = RectF()

    init {
        isClickable = false
        isFocusable = false
        isLongClickable = false
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        setWillNotDraw(false)
    }

    /** Never handle a touch: the SurfaceView below must get it. */
    override fun onTouchEvent(event: android.view.MotionEvent?): Boolean = false

    /** Never handle hover (pen or mouse): the SurfaceView below must get it. */
    override fun onHoverEvent(event: android.view.MotionEvent?): Boolean = false

    override fun onCursorShape(bitmap: Bitmap?, hotX: Int, hotY: Int) {
        this.hotX = hotX
        this.hotY = hotY
        this.bitmap = bitmap
        postInvalidateOnAnimation()
    }

    override fun onCursorMove(x: Int, y: Int, modeW: Int, modeH: Int, hostUs: Long) {
        this.x = x
        this.y = y
        this.modeW = modeW
        this.modeH = modeH
        hasPos = true
        postInvalidateOnAnimation()
    }

    override fun onCursorGone() {
        bitmap = null
        hasPos = false
        postInvalidateOnAnimation()
    }

    override fun setHidden(hidden: Boolean) {
        hiddenByApp = hidden
        postInvalidateOnAnimation()
    }

    override fun onDraw(canvas: Canvas) {
        if (hiddenByApp) return
        val bmp = bitmap ?: return
        if (!hasPos || modeW <= 0 || modeH <= 0 || width <= 0 || height <= 0) return
        // The video fills this view edge to edge, so host pixels scale by the view's size.
        val sx = width.toFloat() / modeW
        val sy = height.toFloat() / modeH
        // EVDI reports the cursor plane's top-left corner. Mutter's atomic cursor plane reports a
        // hot spot of (0,0) (measured 17 Dec), so this is the plane position; a driver that reports
        // the pointer itself with a real hot spot is handled by the subtraction.
        val left = (x - hotX) * sx
        val top = (y - hotY) * sy
        dst.set(left, top, left + bmp.width * sx, top + bmp.height * sy)
        canvas.drawBitmap(bmp, null, dst, paint)
    }

    companion object {
        private const val TAG = "CursorOverlay"

        /**
         * Turn the host's base64 ARGB8888 pixels (little-endian words, rows packed, alpha
         * premultiplied as DRM keeps them) into a Bitmap. Null if the data does not fit [w] x [h].
         */
        fun decodeArgb(b64: String, w: Int, h: Int): Bitmap? {
            if (w <= 0 || h <= 0 || w > 512 || h > 512) return null
            val bytes = try {
                Base64.decode(b64, Base64.DEFAULT)
            } catch (e: IllegalArgumentException) {
                Log.w(TAG, "Cursor image is not valid base64")
                return null
            }
            val px = CursorPixels.fromLittleEndianPremultiplied(bytes, w, h)
            if (px == null) {
                Log.w(TAG, "Cursor image has ${bytes.size} bytes, expected ${w * h * 4}")
                return null
            }
            return Bitmap.createBitmap(px, w, h, Bitmap.Config.ARGB_8888)
        }

        @Volatile private var arrow: Bitmap? = null

        /**
         * A plain arrow, tip at (2, 2), white with a black edge, for a pointer whose picture never
         * arrived (record 116). Drawing something is better than an invisible pointer.
         */
        fun fallbackArrow(): Bitmap {
            arrow?.let { return it }
            val s = 2f
            val b = Bitmap.createBitmap(32, 48, Bitmap.Config.ARGB_8888)
            val c = android.graphics.Canvas(b)
            val path = android.graphics.Path().apply {
                moveTo(1f * s, 1f * s)
                lineTo(1f * s, 17f * s)
                lineTo(5f * s, 13f * s)
                lineTo(8f * s, 20f * s)
                lineTo(10.5f * s, 19f * s)
                lineTo(7.5f * s, 12f * s)
                lineTo(13f * s, 12f * s)
                close()
            }
            val p = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
            p.style = android.graphics.Paint.Style.FILL
            p.color = android.graphics.Color.WHITE
            c.drawPath(path, p)
            p.style = android.graphics.Paint.Style.STROKE
            p.strokeWidth = 1.5f * s
            p.strokeJoin = android.graphics.Paint.Join.ROUND
            p.color = android.graphics.Color.BLACK
            c.drawPath(path, p)
            arrow = b
            return b
        }
    }
}
