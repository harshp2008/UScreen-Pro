// Record 134: replay an H.264 stream through the tablet's hardware decoder, configured the way the
// UScreen app configures it, and count frames where one x264 slice band comes out flat grey.
//
// Runs headless as an instrumentation of its own package (no activity, nothing on the screen):
//   am instrument -w -e file x264_live.bin -e tier 1 -e path gl com.uscreen.decoderprobe/.Probe
// Arguments: file (in the app's external files dir), tier 0 (low-latency hints, as the app's
// tier 0) or 1 (no hints, the app's tier 1), path gl (SurfaceTexture -> GL, as the app's sharpen
// pass) or reader (ImageReader, CPU), fps (feed rate, default 90), w/h (stream size, default
// 1472x920), hintw/hinth (size given to the decoder, default the stream size), frames (limit).
package com.uscreen.decoderprobe;

import android.app.Activity;
import android.app.Instrumentation;
import android.graphics.ImageFormat;
import android.graphics.SurfaceTexture;
import android.media.Image;
import android.media.ImageReader;
import android.media.MediaCodec;
import android.media.MediaFormat;
import android.opengl.EGL14;
import android.opengl.EGLConfig;
import android.opengl.EGLContext;
import android.opengl.EGLDisplay;
import android.opengl.EGLSurface;
import android.opengl.GLES11Ext;
import android.opengl.GLES20;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.util.Log;
import android.view.Surface;

import java.io.BufferedInputStream;
import java.io.DataInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicInteger;

public class Probe extends Instrumentation {
    static final String TAG = "UScreenProbe";
    /** First macroblock row of each of the 14 slices x264 makes at 1472x920 on the laptop, and the end. */
    static final int[] SLICE_ROWS = {0, 4, 8, 12, 17, 21, 25, 29, 33, 37, 41, 46, 50, 54, 58};

    Bundle args;
    int w = 1472, h = 920;
    final AtomicInteger decoded = new AtomicInteger();
    final AtomicInteger checked = new AtomicInteger();
    final List<String> hits = new ArrayList<>();
    boolean[] prevFlat;
    int lastSeq = -1;

    @Override
    public void onCreate(Bundle arguments) {
        args = arguments;
        start();
    }

    @Override
    public void onStart() {
        Bundle res = new Bundle();
        String out;
        try {
            out = run();
        } catch (Throwable t) {
            out = "ERROR " + Log.getStackTraceString(t);
        }
        Log.i(TAG, out);
        res.putString("result", out);
        finish(Activity.RESULT_OK, res);
    }

    String arg(String k, String d) {
        String v = args.getString(k);
        return v == null ? d : v;
    }

    String run() throws Exception {
        File f = new File(getTargetContext().getExternalFilesDir(null), arg("file", "x264_live.bin"));
        int tier = Integer.parseInt(arg("tier", "1"));
        String path = arg("path", "gl");
        fps = Integer.parseInt(arg("fps", "90"));
        // dump=FROM-TO writes those frames' Y planes (reader path only).
        String dump = arg("dump", "");
        if (dump.contains("-")) {
            dumpFrom = Long.parseLong(dump.split("-")[0]);
            dumpTo = Long.parseLong(dump.split("-")[1]);
        }
        w = Integer.parseInt(arg("w", "1472"));
        h = Integer.parseInt(arg("h", "920"));
        int limit = Integer.parseInt(arg("frames", "0"));
        int burst = Integer.parseInt(arg("burst", "0"));

        DataInputStream in = new DataInputStream(new BufferedInputStream(new FileInputStream(f), 1 << 20));
        int n = in.readInt();
        if (limit > 0 && limit < n) n = limit;
        byte[][] frames = new byte[n][];
        for (int i = 0; i < n; i++) {
            int len = in.readInt();
            frames[i] = new byte[len];
            in.readFully(frames[i]);
        }
        in.close();

        HandlerThread ht = new HandlerThread("probe-out");
        ht.start();
        Handler hd = new Handler(ht.getLooper());
        Surface surface;
        ImageReader reader = null;
        final GlSink[] gl = new GlSink[1];
        if (path.equals("reader")) {
            reader = ImageReader.newInstance(w, h, ImageFormat.YUV_420_888, 6);
            reader.setOnImageAvailableListener(r -> {
                Image img = r.acquireNextImage();
                if (img == null) return;
                try {
                    checkYuv(img);
                } finally {
                    img.close();
                }
            }, hd);
            surface = reader.getSurface();
        } else {
            CountDownLatch ready = new CountDownLatch(1);
            hd.post(() -> {
                gl[0] = new GlSink();
                ready.countDown();
            });
            ready.await();
            surface = gl[0].surface;
            gl[0].st.setOnFrameAvailableListener(st -> gl[0].draw(), hd);
        }

        // The app configures with the screen-size hint (2560x1600 here), not the stream size.
        int hintW = Integer.parseInt(arg("hintw", String.valueOf(w)));
        int hintH = Integer.parseInt(arg("hinth", String.valueOf(h)));
        MediaFormat fmt = MediaFormat.createVideoFormat("video/avc", hintW, hintH);
        fmt.setInteger(MediaFormat.KEY_FRAME_RATE, fps);
        fmt.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1);
        fmt.setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED);
        fmt.setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709);
        fmt.setInteger(MediaFormat.KEY_COLOR_TRANSFER, MediaFormat.COLOR_TRANSFER_SDR_VIDEO);
        if (tier == 0) {
            fmt.setInteger(MediaFormat.KEY_LOW_LATENCY, 1);
            fmt.setInteger(MediaFormat.KEY_LATENCY, 0);
            fmt.setInteger("low-latency", 1);
            fmt.setInteger("latency", 0);
            fmt.setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0);
            fmt.setInteger(MediaFormat.KEY_PRIORITY, 0);
            fmt.setInteger(MediaFormat.KEY_OPERATING_RATE, fps);
            fmt.setInteger("vendor.sec-ext-dec-low-latency.enable", 1);
            fmt.setInteger("vendor.sec-dec-low-latency.enable", 1);
        }
        MediaCodec codec = MediaCodec.createDecoderByType("video/avc");
        String name = codec.getName();
        codec.configure(fmt, surface, null, 0);
        codec.start();

        final boolean[] running = {true};
        Thread outThread = new Thread(() -> {
            MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
            while (running[0]) {
                int idx;
                try {
                    idx = codec.dequeueOutputBuffer(info, 10_000);
                } catch (Exception e) {
                    break;
                }
                if (idx >= 0) {
                    codec.releaseOutputBuffer(idx, true);
                    decoded.incrementAndGet();
                }
            }
        }, "probe-render");
        outThread.setPriority(Thread.MAX_PRIORITY);
        outThread.start();

        long period = 1_000_000_000L / fps;
        long t0 = System.nanoTime();
        int late = 0;
        for (int i = 0; i < n; i++) {
            long due = t0 + i * period;
            // burst=N: every N frames hold the next frames back 90 ms, then send the backlog at
            // once, as the live host does when an encode takes long (p95 about 90 ms).
            if (burst > 0 && i % burst >= 1 && i % burst <= 8) due = t0 + (i - i % burst + 9) * period;
            long now = System.nanoTime();
            if (due > now) Thread.sleep((due - now) / 1_000_000, (int) ((due - now) % 1_000_000));
            else if (now - due > period) late++;
            int idx = -1;
            for (int tries = 0; tries < 50 && idx < 0; tries++) idx = codec.dequeueInputBuffer(20_000);
            if (idx < 0) return "ERROR no input buffer at frame " + i;
            ByteBuffer b = codec.getInputBuffer(idx);
            b.clear();
            b.put(frames[i]);
            codec.queueInputBuffer(idx, 0, frames[i].length, i * 1_000_000L / fps, 0);
        }
        Thread.sleep(1500);
        running[0] = false;
        outThread.join();
        codec.stop();
        codec.release();
        if (reader != null) {
            // Close on the thread that reads the images, so none is freed while being read.
            final ImageReader r = reader;
            CountDownLatch closed = new CountDownLatch(1);
            hd.post(() -> {
                r.setOnImageAvailableListener(null, null);
                r.close();
                closed.countDown();
            });
            closed.await();
        }
        if (gl[0] != null) {
            CountDownLatch done = new CountDownLatch(1);
            hd.post(() -> {
                gl[0].release();
                done.countDown();
            });
            done.await();
        }
        ht.quitSafely();
        long secs = (System.nanoTime() - t0) / 1_000_000_000L;
        synchronized (hits) {
            return String.format("decoder=%s tier=%d path=%s file=%s frames=%d decoded=%d checked=%d late=%d seconds=%d grey_slices=%d hits=%s",
                    name, tier, path, f.getName(), n, decoded.get(), checked.get(), late, secs, hits.size(), hits);
        }
    }

    /** Record a hit for every slice band that is flat grey now and was not in the frame before. */
    void judge(boolean[] flat, String where) {
        checked.incrementAndGet();
        synchronized (hits) {
            if (prevFlat != null) {
                for (int k = 0; k < flat.length; k++) {
                    if (flat[k] && !prevFlat[k]) hits.add(where + ":s" + k);
                }
            }
        }
        prevFlat = flat;
    }

    /** ImageReader path: band statistics on the Y plane. */
    void checkYuv(Image img) {
        Image.Plane y = img.getPlanes()[0];
        ByteBuffer buf = y.getBuffer();
        int stride = y.getRowStride();
        boolean[] flat = new boolean[SLICE_ROWS.length - 1];
        for (int k = 0; k < flat.length; k++) {
            int r0 = SLICE_ROWS[k] * 16 + 2, r1 = Math.min(SLICE_ROWS[k + 1] * 16, h) - 2;
            double s = 0, s2 = 0;
            int c = 0;
            for (int r = r0; r < r1; r += 6) {
                for (int x = 0; x < w; x += 4) {
                    int v = buf.get(r * stride + x) & 0xFF;
                    s += v;
                    s2 += (double) v * v;
                    c++;
                }
            }
            double mean = s / c, sd = Math.sqrt(Math.max(0, s2 / c - mean * mean));
            flat[k] = sd < 3 && mean > 100 && mean < 160;
        }
        // The presentation time is frame index / fps, so it names the input frame exactly.
        long frame = Math.round(img.getTimestamp() / 1000.0 * fps / 1_000_000.0);
        judge(flat, "f" + frame);
        if (frame >= dumpFrom && frame <= dumpTo) dumpY(buf, stride, frame);
    }

    long dumpFrom = -1, dumpTo = -2;
    int fps = 90;

    /** Writes the Y plane as a PGM picture into the app's files dir, for looking at by eye. */
    void dumpY(ByteBuffer buf, int stride, long frame) {
        try {
            File out = new File(getTargetContext().getExternalFilesDir(null), "dump_" + frame + ".pgm");
            java.io.FileOutputStream fo = new java.io.FileOutputStream(out);
            fo.write(("P5\n" + w + " " + h + "\n255\n").getBytes());
            byte[] row = new byte[w];
            for (int r = 0; r < h; r++) {
                buf.position(r * stride);
                buf.get(row, 0, w);
                fo.write(row);
            }
            fo.close();
        } catch (Exception e) {
            Log.w(TAG, "dump failed", e);
        }
    }

    /** SurfaceTexture -> GL path, like the app's sharpen pass: draws each frame into a small FBO and reads it back. */
    class GlSink {
        final int fw = w / 4, fh = h / 4;
        EGLDisplay dpy;
        EGLContext ctx;
        EGLSurface pb;
        int tex, fbo, rgba, prog, mLoc;
        // heavy=1: like the app's sharpen pass, copy the frame at full size first, then draw a
        // 2560x1600 nine-tap pass from it; the small read-back is a downscale of the full copy.
        final boolean heavy = "1".equals(arg("heavy", "0"));
        int fullFbo, fullTex, bigFbo, bigTex, prog2D, prog2DM;
        SurfaceTexture st;
        Surface surface;
        final float[] m = new float[16];
        final ByteBuffer px = ByteBuffer.allocateDirect(fw * fh * 4).order(ByteOrder.nativeOrder());
        final FloatBuffer quad = ByteBuffer.allocateDirect(32).order(ByteOrder.nativeOrder()).asFloatBuffer();

        GlSink() {
            dpy = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY);
            int[] v = new int[2];
            EGL14.eglInitialize(dpy, v, 0, v, 1);
            int[] attrs = {EGL14.EGL_RENDERABLE_TYPE, 4, EGL14.EGL_SURFACE_TYPE, EGL14.EGL_PBUFFER_BIT,
                    EGL14.EGL_RED_SIZE, 8, EGL14.EGL_GREEN_SIZE, 8, EGL14.EGL_BLUE_SIZE, 8, EGL14.EGL_NONE};
            EGLConfig[] cfg = new EGLConfig[1];
            int[] num = new int[1];
            EGL14.eglChooseConfig(dpy, attrs, 0, cfg, 0, 1, num, 0);
            ctx = EGL14.eglCreateContext(dpy, cfg[0], EGL14.EGL_NO_CONTEXT, new int[]{EGL14.EGL_CONTEXT_CLIENT_VERSION, 2, EGL14.EGL_NONE}, 0);
            pb = EGL14.eglCreatePbufferSurface(dpy, cfg[0], new int[]{EGL14.EGL_WIDTH, 1, EGL14.EGL_HEIGHT, 1, EGL14.EGL_NONE}, 0);
            EGL14.eglMakeCurrent(dpy, pb, pb, ctx);
            int[] t = new int[1];
            GLES20.glGenTextures(1, t, 0);
            tex = t[0];
            GLES20.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, tex);
            GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_MIN_FILTER, GLES20.GL_LINEAR);
            GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_MAG_FILTER, GLES20.GL_LINEAR);
            GLES20.glGenTextures(1, t, 0);
            rgba = t[0];
            GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, rgba);
            GLES20.glTexImage2D(GLES20.GL_TEXTURE_2D, 0, GLES20.GL_RGBA, fw, fh, 0, GLES20.GL_RGBA, GLES20.GL_UNSIGNED_BYTE, null);
            GLES20.glGenFramebuffers(1, t, 0);
            fbo = t[0];
            GLES20.glBindFramebuffer(GLES20.GL_FRAMEBUFFER, fbo);
            GLES20.glFramebufferTexture2D(GLES20.GL_FRAMEBUFFER, GLES20.GL_COLOR_ATTACHMENT0, GLES20.GL_TEXTURE_2D, rgba, 0);
            if (heavy) {
                fullTex = newTex(w, h);
                fullFbo = newFbo(fullTex);
                bigTex = newTex(2560, 1600);
                bigFbo = newFbo(bigTex);
                String vs2 = "attribute vec2 p; varying vec2 uv; void main(){ uv=p*0.5+0.5; gl_Position=vec4(p,0.0,1.0);}";
                String fs2 = "precision mediump float; varying vec2 uv; uniform sampler2D s; uniform vec2 d; void main(){ vec4 c=vec4(0.0);"
                        + " for(int i=-1;i<=1;i++) for(int j=-1;j<=1;j++) c+=texture2D(s,uv+vec2(float(i),float(j))*d); gl_FragColor=c/9.0;}";
                prog2D = GLES20.glCreateProgram();
                GLES20.glAttachShader(prog2D, shader(GLES20.GL_VERTEX_SHADER, vs2));
                GLES20.glAttachShader(prog2D, shader(GLES20.GL_FRAGMENT_SHADER, fs2));
                GLES20.glBindAttribLocation(prog2D, 0, "p");
                GLES20.glLinkProgram(prog2D);
                prog2DM = GLES20.glGetUniformLocation(prog2D, "d");
            }
            String vs = "attribute vec2 p; uniform mat4 m; varying vec2 uv; void main(){ uv=(m*vec4(p*0.5+0.5,0.0,1.0)).xy; gl_Position=vec4(p,0.0,1.0);}";
            String fs = "#extension GL_OES_EGL_image_external : require\nprecision mediump float; varying vec2 uv; uniform samplerExternalOES s; void main(){ gl_FragColor=texture2D(s,uv);}";
            prog = GLES20.glCreateProgram();
            GLES20.glAttachShader(prog, shader(GLES20.GL_VERTEX_SHADER, vs));
            GLES20.glAttachShader(prog, shader(GLES20.GL_FRAGMENT_SHADER, fs));
            GLES20.glBindAttribLocation(prog, 0, "p");
            GLES20.glLinkProgram(prog);
            mLoc = GLES20.glGetUniformLocation(prog, "m");
            quad.put(new float[]{-1, -1, 1, -1, -1, 1, 1, 1}).position(0);
            st = new SurfaceTexture(tex);
            st.setDefaultBufferSize(w, h);
            surface = new Surface(st);
        }

        int newTex(int tw, int th) {
            int[] t = new int[1];
            GLES20.glGenTextures(1, t, 0);
            GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, t[0]);
            GLES20.glTexParameteri(GLES20.GL_TEXTURE_2D, GLES20.GL_TEXTURE_MIN_FILTER, GLES20.GL_LINEAR);
            GLES20.glTexParameteri(GLES20.GL_TEXTURE_2D, GLES20.GL_TEXTURE_MAG_FILTER, GLES20.GL_LINEAR);
            GLES20.glTexImage2D(GLES20.GL_TEXTURE_2D, 0, GLES20.GL_RGBA, tw, th, 0, GLES20.GL_RGBA, GLES20.GL_UNSIGNED_BYTE, null);
            return t[0];
        }

        int newFbo(int t2) {
            int[] f = new int[1];
            GLES20.glGenFramebuffers(1, f, 0);
            GLES20.glBindFramebuffer(GLES20.GL_FRAMEBUFFER, f[0]);
            GLES20.glFramebufferTexture2D(GLES20.GL_FRAMEBUFFER, GLES20.GL_COLOR_ATTACHMENT0, GLES20.GL_TEXTURE_2D, t2, 0);
            return f[0];
        }

        void pass2D(int srcTex, int dstFbo, int dw, int dh, float dx, float dy) {
            GLES20.glBindFramebuffer(GLES20.GL_FRAMEBUFFER, dstFbo);
            GLES20.glViewport(0, 0, dw, dh);
            GLES20.glUseProgram(prog2D);
            GLES20.glUniform2f(prog2DM, dx, dy);
            GLES20.glActiveTexture(GLES20.GL_TEXTURE0);
            GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, srcTex);
            GLES20.glEnableVertexAttribArray(0);
            GLES20.glVertexAttribPointer(0, 2, GLES20.GL_FLOAT, false, 0, quad);
            GLES20.glDrawArrays(GLES20.GL_TRIANGLE_STRIP, 0, 4);
        }

        int shader(int type, String src) {
            int s = GLES20.glCreateShader(type);
            GLES20.glShaderSource(s, src);
            GLES20.glCompileShader(s);
            return s;
        }

        void draw() {
            st.updateTexImage();
            st.getTransformMatrix(m);
            GLES20.glBindFramebuffer(GLES20.GL_FRAMEBUFFER, heavy ? fullFbo : fbo);
            if (heavy) GLES20.glViewport(0, 0, w, h);
            else GLES20.glViewport(0, 0, fw, fh);
            GLES20.glUseProgram(prog);
            GLES20.glUniformMatrix4fv(mLoc, 1, false, m, 0);
            GLES20.glActiveTexture(GLES20.GL_TEXTURE0);
            GLES20.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, tex);
            GLES20.glEnableVertexAttribArray(0);
            GLES20.glVertexAttribPointer(0, 2, GLES20.GL_FLOAT, false, 0, quad);
            GLES20.glDrawArrays(GLES20.GL_TRIANGLE_STRIP, 0, 4);
            if (heavy) {
                pass2D(fullTex, bigFbo, 2560, 1600, 1f / w, 1f / h);
                pass2D(fullTex, fbo, fw, fh, 0f, 0f);
            }
            px.position(0);
            GLES20.glReadPixels(0, 0, fw, fh, GLES20.GL_RGBA, GLES20.GL_UNSIGNED_BYTE, px);
            // glReadPixels rows start at the bottom; the transform matrix already flips the
            // decoder frame, so row 0 of the read is the bottom of the picture.
            boolean[] flat = new boolean[SLICE_ROWS.length - 1];
            for (int k = 0; k < flat.length; k++) {
                int top0 = SLICE_ROWS[k] * 4 + 1, top1 = Math.min(SLICE_ROWS[k + 1] * 4, fh) - 1;
                double s = 0, s2 = 0, sr = 0, sb = 0;
                int c = 0;
                for (int ty = top0; ty < top1; ty++) {
                    int r = fh - 1 - ty;
                    for (int x = 0; x < fw; x += 2) {
                        int o = (r * fw + x) * 4;
                        int R = px.get(o) & 0xFF, G = px.get(o + 1) & 0xFF, B = px.get(o + 2) & 0xFF;
                        s += G;
                        s2 += (double) G * G;
                        sr += R;
                        sb += B;
                        c++;
                    }
                }
                double mean = s / c, sd = Math.sqrt(Math.max(0, s2 / c - mean * mean));
                flat[k] = sd < 3 && mean > 100 && mean < 165 && Math.abs(sr / c - mean) < 8 && Math.abs(sb / c - mean) < 8;
            }
            judge(flat, "t" + st.getTimestamp() / 1000);
        }

        void release() {
            surface.release();
            st.release();
            EGL14.eglMakeCurrent(dpy, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT);
            EGL14.eglDestroySurface(dpy, pb);
            EGL14.eglDestroyContext(dpy, ctx);
        }
    }
}
