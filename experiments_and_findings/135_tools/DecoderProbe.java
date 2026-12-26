/*
 * Record 135: a stand-alone decoder probe for the tablet. It runs from the adb shell with
 * app_process, so the UScreen app is neither replaced nor touched, and it shows nothing on screen:
 * frames are decoded into an ImageReader that drops them.
 *
 * It feeds an Annex-B H.264 file (access units split at AUD NAL units) to a MediaCodec decoder at a
 * fixed frame rate, looping the file, and gives each frame the presentation timestamp the UScreen
 * app would: start + n * step. Every 5 s it prints decode time (queued to handed back) average, p95
 * and max, the longest wait for an input buffer, and how many waits passed 200 ms (what the app
 * calls "stuck").
 *
 * Build and run: see 135_tools/README.md.
 *
 * Arguments (key=value): file=<path> codec=<name, default the device's h264 decoder>
 *   w=<configure width> h=<configure height> fps=<feed rate> seconds=<run time>
 *   pts_start_s=<first timestamp in seconds> pts_step_us=<timestamp step> (or pts=clock for real time)
 *   hints=0|1 (the app's tier 0 low-latency hints) priority=-1|0|1 rate=<operating rate, 0 = none>
 *   label=<text put on every line>
 */
import android.graphics.ImageFormat;
import android.media.Image;
import android.media.ImageReader;
import android.media.MediaCodec;
import android.media.MediaFormat;

import java.io.ByteArrayOutputStream;
import java.io.FileInputStream;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

public class DecoderProbe {
    static final Map<Long, Long> queuedAt = new ConcurrentHashMap<>();
    static final Object lock = new Object();
    static long[] window = new long[4096];
    static int windowN = 0;
    static long maxInputWaitNs = 0;
    static int stuck = 0;
    static int outputs = 0;
    static volatile boolean running = true;
    static String label = "";

    public static void main(String[] argv) throws Exception {
        Map<String, String> a = new HashMap<>();
        for (String s : argv) {
            int i = s.indexOf('=');
            if (i > 0) a.put(s.substring(0, i), s.substring(i + 1));
        }
        String file = a.getOrDefault("file", "/data/local/tmp/r135/busy_vaapi.h264");
        int w = Integer.parseInt(a.getOrDefault("w", "1472"));
        int h = Integer.parseInt(a.getOrDefault("h", "920"));
        int fps = Integer.parseInt(a.getOrDefault("fps", "90"));
        int seconds = Integer.parseInt(a.getOrDefault("seconds", "60"));
        boolean clockPts = "clock".equals(a.get("pts"));
        long ptsStartUs = (long) (Double.parseDouble(a.getOrDefault("pts_start_s", "0")) * 1_000_000L);
        long ptsStepUs = Long.parseLong(a.getOrDefault("pts_step_us", "10000"));
        boolean hints = "1".equals(a.get("hints"));
        int priority = Integer.parseInt(a.getOrDefault("priority", "-1"));
        int rate = Integer.parseInt(a.getOrDefault("rate", "0"));
        label = a.getOrDefault("label", "");
        String codecName = a.get("codec");

        List<byte[]> aus = split(readAll(file));
        byte[] csd = parameterSets(aus.get(0));
        log("file " + file + ": " + aus.size() + " access units, csd " + csd.length + " B");

        MediaFormat f = MediaFormat.createVideoFormat("video/avc", w, h);
        f.setInteger(MediaFormat.KEY_FRAME_RATE, fps);
        f.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1);
        if (hints) {
            f.setInteger(MediaFormat.KEY_LOW_LATENCY, 1);
            f.setInteger(MediaFormat.KEY_LATENCY, 0);
            f.setInteger("low-latency", 1);
            f.setInteger("latency", 0);
            f.setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0);
            f.setInteger("vendor.sec-ext-dec-low-latency.enable", 1);
            f.setInteger("vendor.sec-dec-low-latency.enable", 1);
            f.setInteger("vendor.qti-ext-dec-low-latency.enable", 1);
            f.setInteger("vendor.rtc-ext-dec-low-latency.enable", 1);
        }
        if (priority >= 0) f.setInteger(MediaFormat.KEY_PRIORITY, priority);
        if (rate > 0) f.setInteger(MediaFormat.KEY_OPERATING_RATE, rate);

        ImageReader reader = ImageReader.newInstance(1472, 928, ImageFormat.PRIVATE, 6);
        Thread drain = new Thread(() -> {
            while (running) {
                Image img = null;
                try { img = reader.acquireNextImage(); } catch (Exception e) { /* max images */ }
                if (img != null) img.close();
                else try { Thread.sleep(1); } catch (InterruptedException e) { return; }
            }
        });
        drain.start();

        MediaCodec codec = codecName != null ? MediaCodec.createByCodecName(codecName)
                : MediaCodec.createDecoderByType("video/avc");
        log("codec " + codec.getName() + " configure " + w + "x" + h + "@" + fps + " hints " + hints
                + " priority " + priority + " rate " + rate
                + " pts " + (clockPts ? "clock" : (ptsStartUs / 1_000_000L) + " s + n*" + ptsStepUs + " us"));
        try {
            codec.configure(f, reader.getSurface(), null, 0);
            codec.start();
        } catch (Exception e) {
            String extra = e instanceof MediaCodec.CodecException
                    ? " code " + ((MediaCodec.CodecException) e).getErrorCode() : "";
            log("RESULT refused: " + e + extra);
            running = false;
            codec.release();
            // The drain thread must be gone before the reader closes, or it touches a closed
            // reader (FORTIFY: "pthread_mutex_lock called on a destroyed mutex").
            drain.join();
            reader.close();
            return;
        }
        log("started");

        Thread out = new Thread(() -> {
            MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
            while (running) {
                int idx;
                try { idx = codec.dequeueOutputBuffer(info, 10_000); } catch (Exception e) { log("output error " + e); return; }
                if (idx >= 0) {
                    Long q = queuedAt.remove(info.presentationTimeUs);
                    long now = System.nanoTime();
                    codec.releaseOutputBuffer(idx, true);
                    if (q != null) synchronized (lock) {
                        if (windowN < window.length) window[windowN++] = now - q;
                        outputs++;
                    }
                }
            }
        });
        out.start();

        // Codec config first, as the laptop sends it on every connect.
        feed(codec, csd, 0, MediaCodec.BUFFER_FLAG_CODEC_CONFIG);

        long frameNs = 1_000_000_000L / fps;
        long start = System.nanoTime();
        long nextReport = start + 5_000_000_000L;
        long end = start + seconds * 1_000_000_000L;
        long n = 0;
        long totalStuck = 0, totalOut = 0;
        long worst = 0;
        while (System.nanoTime() < end) {
            long due = start + n * frameNs;
            long sleep = due - System.nanoTime();
            if (sleep > 0) Thread.sleep(sleep / 1_000_000L, (int) (sleep % 1_000_000L));
            byte[] au = aus.get((int) (n % aus.size()));
            long pts = clockPts ? System.nanoTime() / 1000L : ptsStartUs + n * ptsStepUs;
            queuedAt.put(pts, System.nanoTime());
            feed(codec, au, pts, 0);
            n++;
            if (System.nanoTime() >= nextReport) {
                synchronized (lock) {
                    long[] s = Arrays.copyOf(window, windowN);
                    Arrays.sort(s);
                    long sum = 0;
                    for (long v : s) sum += v;
                    if (s.length > 0) {
                        long mx = s[s.length - 1];
                        if (mx > worst) worst = mx;
                        log(String.format("t %3d s decode avg %.1f p95 %.1f max %.1f ms, %d frames out, input wait max %.1f ms, waits over 200 ms %d",
                                (System.nanoTime() - start) / 1_000_000_000L, sum / 1e6 / s.length,
                                s[Math.min(s.length - 1, s.length * 95 / 100)] / 1e6, mx / 1e6, outputs,
                                maxInputWaitNs / 1e6, stuck));
                    } else {
                        log("t " + (System.nanoTime() - start) / 1_000_000_000L + " s: no frames out");
                    }
                    totalStuck += stuck; totalOut += outputs;
                    windowN = 0; outputs = 0; stuck = 0; maxInputWaitNs = 0;
                }
                nextReport += 5_000_000_000L;
            }
        }
        running = false;
        out.join(500);
        log(String.format("RESULT frames in %d out %d, worst decode %.1f ms, waits over 200 ms %d",
                n, totalOut, worst / 1e6, totalStuck));
        codec.stop();
        codec.release();
        drain.join();
        reader.close();
    }

    /** Queue one buffer, timing the wait for a free input buffer the way the app's 20 ms tries do. */
    static void feed(MediaCodec codec, byte[] data, long pts, int flags) {
        long t0 = System.nanoTime();
        while (true) {
            int idx = codec.dequeueInputBuffer(20_000);
            if (idx >= 0) {
                ByteBuffer b = codec.getInputBuffer(idx);
                b.clear();
                b.put(data);
                codec.queueInputBuffer(idx, 0, data.length, pts, flags);
                long waited = System.nanoTime() - t0;
                synchronized (lock) {
                    if (waited > maxInputWaitNs) maxInputWaitNs = waited;
                    if (waited >= 200_000_000L) stuck++;
                }
                return;
            }
            if (!running) return;
        }
    }

    static byte[] readAll(String path) throws Exception {
        try (FileInputStream in = new FileInputStream(path)) {
            ByteArrayOutputStream o = new ByteArrayOutputStream();
            byte[] buf = new byte[1 << 16];
            int r;
            while ((r = in.read(buf)) > 0) o.write(buf, 0, r);
            return o.toByteArray();
        }
    }

    /** Access units, each starting at an AUD (NAL type 9) start code. */
    static List<byte[]> split(byte[] d) {
        List<Integer> starts = new ArrayList<>();
        for (int i = 0; i + 4 < d.length; i++) {
            if (d[i] == 0 && d[i + 1] == 0 && d[i + 2] == 0 && d[i + 3] == 1 && (d[i + 4] & 0x1f) == 9) starts.add(i);
        }
        List<byte[]> aus = new ArrayList<>();
        for (int k = 0; k < starts.size(); k++) {
            int s = starts.get(k), e = k + 1 < starts.size() ? starts.get(k + 1) : d.length;
            aus.add(Arrays.copyOfRange(d, s, e));
        }
        return aus;
    }

    /** The SPS and PPS NAL units of an access unit, with their start codes. */
    static byte[] parameterSets(byte[] au) {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        List<Integer> starts = new ArrayList<>();
        for (int i = 0; i + 3 < au.length; i++) {
            if (au[i] == 0 && au[i + 1] == 0 && au[i + 2] == 1) { starts.add(i + 3); i += 2; }
        }
        for (int k = 0; k < starts.size(); k++) {
            int s = starts.get(k);
            int t = au[s] & 0x1f;
            int e = k + 1 < starts.size() ? starts.get(k + 1) - 3 : au.length;
            while (e > s && au[e - 1] == 0) e--;
            if (t == 7 || t == 8) { o.write(0); o.write(0); o.write(0); o.write(1); o.write(au, s, e - s); }
        }
        return o.toByteArray();
    }

    static void log(String s) {
        System.out.println("[probe" + (label.isEmpty() ? "" : " " + label) + "] " + s);
        System.out.flush();
    }
}
