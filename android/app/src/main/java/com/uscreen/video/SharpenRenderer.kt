/*
 * Tablet-side upscale and sharpen pass (record 119).
 *
 * When the computer sends a picture smaller than this screen (for example 1472x920 on a
 * 2560x1600 tablet, which avoids GNOME's redraw stutter, record 118), the decoder normally hands
 * its frames straight to the SurfaceView and the display hardware stretches them, which looks soft.
 * This class sits between the two: the decoder draws into a SurfaceTexture, and every new frame is
 * drawn onto the SurfaceView at full screen size by a GLES 3.1 shader.
 *
 * Two passes per frame:
 *  1. copy the decoder's external (OES) texture into an RGBA texture at the stream's size, because
 *     the upscaler reads its neighbours with textureGather, which external textures do not allow;
 *  2. draw that texture at screen size with Snapdragon Game Super Resolution 1 (SGSR 1, BSD-3,
 *     Qualcomm), a single-pass edge-aware Lanczos upscale with built-in sharpening, or plain
 *     bilinear for the "bilinear" test mode (same GL path, no sharpening, to separate the cost of
 *     the path from the cost of the shader).
 *
 * Every 5 s it logs frames, CPU time per frame and, where the driver has GL_EXT_disjoint_timer_query,
 * GPU time per frame (tag UScreenSharpen).
 */
package com.uscreen.video

import android.graphics.SurfaceTexture
import android.opengl.EGL14
import android.opengl.EGLConfig
import android.opengl.EGLContext
import android.opengl.EGLDisplay
import android.opengl.EGLExt
import android.opengl.EGLSurface
import android.opengl.GLES11Ext
import android.opengl.GLES30
import android.os.Handler
import android.os.HandlerThread
import android.os.Process
import android.util.Log
import android.view.Surface
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

class SharpenRenderer private constructor(
    private val output: Surface,
    private val inW: Int,
    private val inH: Int,
    private val mode: Int,
) : SurfaceTexture.OnFrameAvailableListener {

    companion object {
        const val TAG = "UScreenSharpen"
        const val MODE_OFF = 0
        const val MODE_SGSR = 1
        const val MODE_BILINEAR = 2

        private const val GL_TIME_ELAPSED_EXT = 0x88BF
        private const val GL_GPU_DISJOINT_EXT = 0x8FBB
        private const val EGL_OPENGL_ES3_BIT = 0x40

        fun modeName(m: Int) = when (m) { MODE_SGSR -> "sgsr"; MODE_BILINEAR -> "bilinear"; else -> "off" }

        /**
         * Starts a renderer drawing onto [output], or returns null if GLES 3.1 or the shaders are
         * not available, in which case the caller decodes straight onto [output] as before.
         */
        fun create(output: Surface, inW: Int, inH: Int, mode: Int): SharpenRenderer? {
            if (mode == MODE_OFF) return null
            val r = SharpenRenderer(output, inW, inH, mode)
            return if (r.startOk) r else { r.release(); null }
        }

        private const val VERTEX = """#version 310 es
layout(location = 0) in vec2 aPos;
uniform mat4 uTexMatrix;
out highp vec4 in_TEXCOORD0;
void main() {
    vec2 uv = aPos * 0.5 + 0.5;
    in_TEXCOORD0 = uTexMatrix * vec4(uv, 0.0, 1.0);
    gl_Position = vec4(aPos, 0.0, 1.0);
}
"""

        private const val COPY_OES = """#version 310 es
#extension GL_OES_EGL_image_external_essl3 : require
precision mediump float;
uniform samplerExternalOES uTex;
in highp vec4 in_TEXCOORD0;
layout(location = 0) out vec4 outColor;
void main() { outColor = vec4(texture(uTex, in_TEXCOORD0.xy).rgb, 1.0); }
"""

        private const val BILINEAR = """#version 310 es
precision mediump float;
uniform mediump sampler2D ps0;
in highp vec4 in_TEXCOORD0;
layout(location = 0) out vec4 outColor;
void main() { outColor = vec4(textureLod(ps0, in_TEXCOORD0.xy, 0.0).rgb, 1.0); }
"""

        /*
         * Snapdragon Game Super Resolution 1, mobile GLSL version, from
         * https://github.com/SnapdragonStudios/snapdragon-gsr (sgsr/v1/include/glsl/sgsr1_shader_mobile.frag).
         * Copyright (c) 2025, Qualcomm Innovation Center, Inc. All rights reserved.
         * SPDX-License-Identifier: BSD-3-Clause (full text in android/third_party/snapdragon-gsr/LICENSE).
         * Changes for this app: #version 310 es (textureGather needs ES 3.1), OperationMode fixed at
         * 1 (RGBA, edges from green), and a plain `in` for the texture coordinate. The filter itself
         * is unchanged.
         */
        private const val SGSR1 = """#version 310 es
precision mediump float;
precision highp int;
#define OperationMode 1
#define EdgeThreshold 8.0/255.0
#define EdgeSharpness 2.0
uniform highp vec4 ViewportInfo[1];
uniform mediump sampler2D ps0;
in highp vec4 in_TEXCOORD0;
layout(location = 0) out vec4 out_Target0;

float fastLanczos2(float x)
{
    float wA = x-4.0;
    float wB = x*wA-wA;
    wA *= wA;
    return wB*wA;
}
vec2 weightY(float dx, float dy, float c, float std)
{
    float x = ((dx*dx)+(dy*dy))* 0.55 + clamp(abs(c)*std, 0.0, 1.0);
    float w = fastLanczos2(x);
    return vec2(w, w * c);
}

void main()
{
    int mode = OperationMode;
    float edgeThreshold = EdgeThreshold;
    float edgeSharpness = EdgeSharpness;

    vec4 color;
    color.xyz = textureLod(ps0, in_TEXCOORD0.xy, 0.0).xyz;

    highp vec2 imgCoord = ((in_TEXCOORD0.xy*ViewportInfo[0].zw)+vec2(-0.5,0.5));
    highp vec2 imgCoordPixel = floor(imgCoord);
    highp vec2 coord = (imgCoordPixel*ViewportInfo[0].xy);
    vec2 pl = (imgCoord+(-imgCoordPixel));
    vec4 left = textureGather(ps0, coord, 1);

    float edgeVote = abs(left.z - left.y) + abs(color[mode] - left.y) + abs(color[mode] - left.z);
    if (edgeVote > edgeThreshold)
    {
        coord.x += ViewportInfo[0].x;

        vec4 right = textureGather(ps0, coord + vec2(ViewportInfo[0].x, 0.0), 1);
        vec4 upDown;
        upDown.xy = textureGather(ps0, coord + vec2(0.0, -ViewportInfo[0].y), 1).wz;
        upDown.zw = textureGather(ps0, coord + vec2(0.0, ViewportInfo[0].y), 1).yx;

        float mean = (left.y+left.z+right.x+right.w)*0.25;
        left = left - vec4(mean);
        right = right - vec4(mean);
        upDown = upDown - vec4(mean);
        color.w = color[mode] - mean;

        float sum = (((((abs(left.x)+abs(left.y))+abs(left.z))+abs(left.w))+(((abs(right.x)+abs(right.y))+abs(right.z))+abs(right.w)))+(((abs(upDown.x)+abs(upDown.y))+abs(upDown.z))+abs(upDown.w)));
        float std = 2.181818/sum;

        vec2 aWY = weightY(pl.x, pl.y+1.0, upDown.x, std);
        aWY += weightY(pl.x-1.0, pl.y+1.0, upDown.y, std);
        aWY += weightY(pl.x-1.0, pl.y-2.0, upDown.z, std);
        aWY += weightY(pl.x, pl.y-2.0, upDown.w, std);
        aWY += weightY(pl.x+1.0, pl.y-1.0, left.x, std);
        aWY += weightY(pl.x, pl.y-1.0, left.y, std);
        aWY += weightY(pl.x, pl.y, left.z, std);
        aWY += weightY(pl.x+1.0, pl.y, left.w, std);
        aWY += weightY(pl.x-1.0, pl.y-1.0, right.x, std);
        aWY += weightY(pl.x-2.0, pl.y-1.0, right.y, std);
        aWY += weightY(pl.x-2.0, pl.y, right.z, std);
        aWY += weightY(pl.x-1.0, pl.y, right.w, std);

        float finalY = aWY.y/aWY.x;

        float maxY = max(max(left.y,left.z),max(right.x,right.w));
        float minY = min(min(left.y,left.z),min(right.x,right.w));
        finalY = clamp(edgeSharpness*finalY, minY, maxY);

        float deltaY = finalY - color.w;

        //smooth high contrast input
        deltaY = clamp(deltaY, -23.0 / 255.0, 23.0 / 255.0);

        color.x = clamp((color.x+deltaY),0.0,1.0);
        color.y = clamp((color.y+deltaY),0.0,1.0);
        color.z = clamp((color.z+deltaY),0.0,1.0);
    }

    color.w = 1.0;
    out_Target0.xyzw = color;
}
"""
    }

    private val thread = HandlerThread("uscreen-sharpen", Process.THREAD_PRIORITY_URGENT_DISPLAY).apply { start() }
    private val handler = Handler(thread.looper)

    private var eglDisplay: EGLDisplay = EGL14.EGL_NO_DISPLAY
    private var eglContext: EGLContext = EGL14.EGL_NO_CONTEXT
    private var eglSurface: EGLSurface = EGL14.EGL_NO_SURFACE

    private var oesTex = 0
    private var rgbaTex = 0
    private var fbo = 0
    private var copyProg = 0
    private var upProg = 0
    private var copyMatrixLoc = 0
    private var upMatrixLoc = 0
    private var viewportLoc = -1
    private var quad: FloatBuffer? = null
    private val texMatrix = FloatArray(16)
    private val identity = floatArrayOf(1f, 0f, 0f, 0f, 0f, 1f, 0f, 0f, 0f, 0f, 1f, 0f, 0f, 0f, 0f, 1f)

    private var surfaceTexture: SurfaceTexture? = null
    /** The surface the decoder renders into instead of the SurfaceView. */
    var inputSurface: Surface? = null; private set

    @Volatile private var released = false
    private var startOk = false

    // Timing (render thread only).
    private var hasTimer = false
    private val queries = IntArray(4)
    private var queryHead = 0
    private val queryPending = BooleanArray(4)
    private var frames = 0
    private var cpuNanos = 0L
    private var gpuNanos = 0L
    private var gpuSamples = 0
    private var maxCpuNanos = 0L
    private var windowStart = System.nanoTime()

    init {
        val done = CountDownLatch(1)
        handler.post {
            try {
                setUpGl()
                startOk = true
                Log.i(TAG, "Started ${modeName(mode)} ${inW}x$inH, GPU timer ${if (hasTimer) "yes" else "no"}")
            } catch (e: Exception) {
                Log.e(TAG, "Could not start the ${modeName(mode)} pass, decoding straight to the screen", e)
            }
            done.countDown()
        }
        done.await(2, TimeUnit.SECONDS)
    }

    private fun setUpGl() {
        eglDisplay = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY)
        val ver = IntArray(2)
        check(EGL14.eglInitialize(eglDisplay, ver, 0, ver, 1)) { "eglInitialize" }
        val attribs = intArrayOf(
            EGL14.EGL_RED_SIZE, 8, EGL14.EGL_GREEN_SIZE, 8, EGL14.EGL_BLUE_SIZE, 8, EGL14.EGL_ALPHA_SIZE, 8,
            EGL14.EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT, EGL14.EGL_SURFACE_TYPE, EGL14.EGL_WINDOW_BIT,
            EGL14.EGL_NONE
        )
        val configs = arrayOfNulls<EGLConfig>(1)
        val n = IntArray(1)
        check(EGL14.eglChooseConfig(eglDisplay, attribs, 0, configs, 0, 1, n, 0) && n[0] > 0) { "eglChooseConfig" }
        eglContext = EGL14.eglCreateContext(
            eglDisplay, configs[0], EGL14.EGL_NO_CONTEXT,
            intArrayOf(EGL14.EGL_CONTEXT_CLIENT_VERSION, 3, EGL14.EGL_NONE), 0
        )
        check(eglContext != EGL14.EGL_NO_CONTEXT) { "eglCreateContext" }
        eglSurface = EGL14.eglCreateWindowSurface(eglDisplay, configs[0], output, intArrayOf(EGL14.EGL_NONE), 0)
        check(eglSurface != EGL14.EGL_NO_SURFACE) { "eglCreateWindowSurface" }
        check(EGL14.eglMakeCurrent(eglDisplay, eglSurface, eglSurface, eglContext)) { "eglMakeCurrent" }
        // Show each frame as soon as it is drawn rather than waiting a refresh: latency first.
        EGL14.eglSwapInterval(eglDisplay, 0)

        val glVer = GLES30.glGetString(GLES30.GL_VERSION) ?: ""
        val exts = GLES30.glGetString(GLES30.GL_EXTENSIONS) ?: ""
        Log.i(TAG, "GL: $glVer, ${GLES30.glGetString(GLES30.GL_RENDERER)}")
        hasTimer = exts.contains("GL_EXT_disjoint_timer_query")

        copyProg = program(VERTEX, COPY_OES)
        upProg = program(VERTEX, if (mode == MODE_SGSR) SGSR1 else BILINEAR)
        copyMatrixLoc = GLES30.glGetUniformLocation(copyProg, "uTexMatrix")
        upMatrixLoc = GLES30.glGetUniformLocation(upProg, "uTexMatrix")
        viewportLoc = GLES30.glGetUniformLocation(upProg, "ViewportInfo")

        val ids = IntArray(1)
        GLES30.glGenTextures(1, ids, 0); oesTex = ids[0]
        GLES30.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, oesTex)
        GLES30.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_NEAREST)
        GLES30.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_NEAREST)
        GLES30.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)

        GLES30.glGenTextures(1, ids, 0); rgbaTex = ids[0]
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, rgbaTex)
        GLES30.glTexStorage2D(GLES30.GL_TEXTURE_2D, 1, GLES30.GL_RGBA8, inW, inH)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)

        GLES30.glGenFramebuffers(1, ids, 0); fbo = ids[0]
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, fbo)
        GLES30.glFramebufferTexture2D(GLES30.GL_FRAMEBUFFER, GLES30.GL_COLOR_ATTACHMENT0, GLES30.GL_TEXTURE_2D, rgbaTex, 0)
        check(GLES30.glCheckFramebufferStatus(GLES30.GL_FRAMEBUFFER) == GLES30.GL_FRAMEBUFFER_COMPLETE) { "framebuffer" }
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, 0)

        // One triangle strip covering the screen.
        quad = ByteBuffer.allocateDirect(8 * 4).order(ByteOrder.nativeOrder()).asFloatBuffer().apply {
            put(floatArrayOf(-1f, -1f, 1f, -1f, -1f, 1f, 1f, 1f)); position(0)
        }
        if (hasTimer) GLES30.glGenQueries(queries.size, queries, 0)

        val st = SurfaceTexture(oesTex)
        st.setDefaultBufferSize(inW, inH)
        st.setOnFrameAvailableListener(this, handler)
        surfaceTexture = st
        inputSurface = Surface(st)
        GLES30.glDisable(GLES30.GL_DEPTH_TEST)
        GLES30.glDisable(GLES30.GL_BLEND)
    }

    private fun shader(type: Int, src: String): Int {
        val s = GLES30.glCreateShader(type)
        GLES30.glShaderSource(s, src)
        GLES30.glCompileShader(s)
        val ok = IntArray(1)
        GLES30.glGetShaderiv(s, GLES30.GL_COMPILE_STATUS, ok, 0)
        if (ok[0] == 0) {
            val log = GLES30.glGetShaderInfoLog(s)
            GLES30.glDeleteShader(s)
            throw IllegalStateException("shader compile: $log")
        }
        return s
    }

    private fun program(vs: String, fs: String): Int {
        val p = GLES30.glCreateProgram()
        GLES30.glAttachShader(p, shader(GLES30.GL_VERTEX_SHADER, vs))
        GLES30.glAttachShader(p, shader(GLES30.GL_FRAGMENT_SHADER, fs))
        GLES30.glLinkProgram(p)
        val ok = IntArray(1)
        GLES30.glGetProgramiv(p, GLES30.GL_LINK_STATUS, ok, 0)
        if (ok[0] == 0) throw IllegalStateException("program link: ${GLES30.glGetProgramInfoLog(p)}")
        return p
    }

    override fun onFrameAvailable(st: SurfaceTexture) {
        if (released) return
        val t0 = System.nanoTime()
        try {
            st.updateTexImage()
            st.getTransformMatrix(texMatrix)
            readTimers()
            val q = if (hasTimer && !queryPending[queryHead]) queries[queryHead] else 0
            if (q != 0) GLES30.glBeginQuery(GL_TIME_ELAPSED_EXT, q)

            val buf = quad!!
            GLES30.glEnableVertexAttribArray(0)
            GLES30.glVertexAttribPointer(0, 2, GLES30.GL_FLOAT, false, 0, buf)

            // Pass 1: decoder frame -> RGBA texture at stream size.
            GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, fbo)
            GLES30.glViewport(0, 0, inW, inH)
            GLES30.glUseProgram(copyProg)
            GLES30.glUniformMatrix4fv(copyMatrixLoc, 1, false, texMatrix, 0)
            GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
            GLES30.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, oesTex)
            GLES30.glDrawArrays(GLES30.GL_TRIANGLE_STRIP, 0, 4)

            // Pass 2: RGBA texture -> screen at full size.
            GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, 0)
            val w = IntArray(1); val h = IntArray(1)
            EGL14.eglQuerySurface(eglDisplay, eglSurface, EGL14.EGL_WIDTH, w, 0)
            EGL14.eglQuerySurface(eglDisplay, eglSurface, EGL14.EGL_HEIGHT, h, 0)
            GLES30.glViewport(0, 0, w[0], h[0])
            GLES30.glUseProgram(upProg)
            GLES30.glUniformMatrix4fv(upMatrixLoc, 1, false, identity, 0)
            if (viewportLoc >= 0) {
                GLES30.glUniform4f(viewportLoc, 1f / inW, 1f / inH, inW.toFloat(), inH.toFloat())
            }
            GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, rgbaTex)
            GLES30.glDrawArrays(GLES30.GL_TRIANGLE_STRIP, 0, 4)

            if (q != 0) {
                GLES30.glEndQuery(GL_TIME_ELAPSED_EXT)
                queryPending[queryHead] = true
                queryHead = (queryHead + 1) % queries.size
            }
            EGLExt.eglPresentationTimeANDROID(eglDisplay, eglSurface, st.timestamp)
            EGL14.eglSwapBuffers(eglDisplay, eglSurface)
        } catch (e: Exception) {
            Log.w(TAG, "Frame failed", e)
        }
        val dt = System.nanoTime() - t0
        frames++; cpuNanos += dt; if (dt > maxCpuNanos) maxCpuNanos = dt
        val now = System.nanoTime()
        if (now - windowStart >= 5_000_000_000L) {
            val secs = (now - windowStart) / 1e9
            Log.i(
                TAG,
                String.format(
                    "%s %dx%d: %.1f fps, CPU %.2f ms avg %.2f max, GPU %s",
                    modeName(mode), inW, inH, frames / secs, cpuNanos / 1e6 / frames.coerceAtLeast(1),
                    maxCpuNanos / 1e6,
                    if (gpuSamples > 0) String.format("%.2f ms avg (%d samples)", gpuNanos / 1e6 / gpuSamples, gpuSamples) else "n/a"
                )
            )
            frames = 0; cpuNanos = 0; maxCpuNanos = 0; gpuNanos = 0; gpuSamples = 0; windowStart = now
        }
    }

    /** Collects finished GPU timer results without waiting for them. */
    private fun readTimers() {
        if (!hasTimer) return
        val disjoint = IntArray(1)
        GLES30.glGetIntegerv(GL_GPU_DISJOINT_EXT, disjoint, 0)
        val avail = IntArray(1)
        val result = IntArray(1)
        for (i in queries.indices) {
            if (!queryPending[i]) continue
            GLES30.glGetQueryObjectuiv(queries[i], GLES30.GL_QUERY_RESULT_AVAILABLE, avail, 0)
            if (avail[0] != 0) {
                GLES30.glGetQueryObjectuiv(queries[i], GLES30.GL_QUERY_RESULT, result, 0)
                queryPending[i] = false
                if (disjoint[0] == 0) {
                    gpuNanos += result[0].toLong() and 0xFFFFFFFFL
                    gpuSamples++
                }
            }
        }
    }

    /** Stops drawing and frees the GL objects; call after the decoder has been released. */
    fun release() {
        if (released) return
        released = true
        val done = CountDownLatch(1)
        handler.post {
            try {
                surfaceTexture?.setOnFrameAvailableListener(null)
                inputSurface?.release()
                surfaceTexture?.release()
                if (eglDisplay != EGL14.EGL_NO_DISPLAY) {
                    EGL14.eglMakeCurrent(eglDisplay, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT)
                    if (eglSurface != EGL14.EGL_NO_SURFACE) EGL14.eglDestroySurface(eglDisplay, eglSurface)
                    if (eglContext != EGL14.EGL_NO_CONTEXT) EGL14.eglDestroyContext(eglDisplay, eglContext)
                    EGL14.eglReleaseThread()
                    EGL14.eglTerminate(eglDisplay)
                }
            } catch (e: Exception) {
                Log.w(TAG, "Release failed", e)
            }
            done.countDown()
        }
        done.await(1, TimeUnit.SECONDS)
        thread.quitSafely()
        Log.i(TAG, "Released ${modeName(mode)}")
    }
}
