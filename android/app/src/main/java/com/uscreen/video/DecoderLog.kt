/*
 * Record of what the video decoder did, kept on the tablet and mirrored to the laptop's journal,
 * so the next time the picture falls back to the slow software decoder the cause can be read
 * back afterwards instead of being guessed at (record 114).
 */
package com.uscreen.video

import android.content.Context
import android.os.Build
import android.os.PowerManager
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.Executors

/**
 * One line per decoder event, written to `Android/data/<app>/files/diag/decoder.log` and to logcat
 * under [TAG]. The file rolls over at [MAX_BYTES] and keeps [KEEP] old copies, so the whole record
 * never takes more than about 4 MB.
 *
 * Events also go to [sink] (the laptop, which writes them to its journal); periodic per-5-second
 * statistics stay on the tablet only, so the journal gets one line a minute at most from this.
 *
 * The folder is the app's external files directory, so it can be copied off with a plain
 * `adb pull /sdcard/Android/data/<application id>/files/diag/` on any build, no root needed.
 */
object DecoderLog {
    const val TAG = "UScreenDecoder"
    private const val MAX_BYTES = 1_000_000L
    private const val KEEP = 3

    @Volatile private var dir: File? = null
    @Volatile private var appContext: Context? = null
    /** Receives (event, detail) for every event except per-5-second stats. */
    @Volatile var sink: ((String, String) -> Unit)? = null

    /** File writes happen here, so a decode or render thread never waits on storage. */
    private val writer = Executors.newSingleThreadExecutor { r -> Thread(r, "uscreen-decoder-log").apply { isDaemon = true } }
    private val stamp = SimpleDateFormat("MM-dd HH:mm:ss.SSS", Locale.US)

    /** Decoders this app has built since the tablet last booted, kept across app restarts. */
    @Volatile var createdSinceBoot = 0L; private set

    /** Call once from the activity; before this, events go to logcat only. */
    fun init(context: Context) {
        val ctx = context.applicationContext
        appContext = ctx
        val d = File(ctx.getExternalFilesDir(null) ?: ctx.filesDir, "diag")
        d.mkdirs()
        dir = d
        val prefs = ctx.getSharedPreferences("decoder_log", Context.MODE_PRIVATE)
        val boot = bootCount(ctx)
        if (prefs.getInt("boot", -1) != boot) {
            prefs.edit().putInt("boot", boot).putLong("created", 0L).apply()
        }
        createdSinceBoot = prefs.getLong("created", 0L)
        event("app_start", "boot #$boot, ${createdSinceBoot} decoders built since boot, " +
            "device up ${SystemClock.elapsedRealtime() / 60_000} min, ${memAvailable()}")
    }

    /** Counts one more decoder built and returns the new total since boot. */
    fun countCreated(): Long {
        val n = ++createdSinceBoot
        appContext?.getSharedPreferences("decoder_log", Context.MODE_PRIVATE)?.edit()?.putLong("created", n)?.apply()
        return n
    }

    /** Something happened: logged here, in logcat, and sent to the laptop. */
    fun event(event: String, detail: String) {
        Log.i(TAG, "$event $detail")
        append("$event $detail")
        try { sink?.invoke(event, detail) } catch (_: Exception) {}
    }

    /** Periodic numbers: logged here and in logcat only. */
    fun stats(detail: String) {
        Log.i(TAG, "stats $detail")
        append("stats $detail")
    }

    private fun append(line: String) {
        val d = dir ?: return
        val now = Date()
        writer.execute {
            try {
                val f = File(d, "decoder.log")
                if (f.length() > MAX_BYTES) rotate(d)
                f.appendText("${stamp.format(now)} $line\n")
            } catch (e: Exception) {
                Log.w(TAG, "Could not write the decoder log", e)
            }
        }
    }

    private fun rotate(d: File) {
        File(d, "decoder.log.$KEEP").delete()
        for (i in KEEP - 1 downTo 1) File(d, "decoder.log.$i").renameTo(File(d, "decoder.log.${i + 1}"))
        File(d, "decoder.log").renameTo(File(d, "decoder.log.1"))
    }

    // PLATFORM(android): Settings.Global.BOOT_COUNT is readable by any app from API 24
    private fun bootCount(ctx: Context): Int =
        try { Settings.Global.getInt(ctx.contentResolver, Settings.Global.BOOT_COUNT) } catch (_: Exception) { -1 }

    /** "MemAvailable N MB", from /proc/meminfo, which apps can still read. */
    fun memAvailable(): String = try {
        val line = File("/proc/meminfo").useLines { lines -> lines.firstOrNull { it.startsWith("MemAvailable") } }
        val kb = line?.split(Regex("\\s+"))?.getOrNull(1)?.toLongOrNull()
        if (kb != null) "MemAvailable ${kb / 1024} MB" else "MemAvailable ?"
    } catch (_: Exception) { "MemAvailable ?" }

    // PLATFORM(android): PowerManager.currentThermalStatus needs API 29
    /** The system's thermal status (0 none … 6 shutdown), or "?" before Android 10. */
    fun thermal(): String {
        val ctx = appContext ?: return "?"
        if (Build.VERSION.SDK_INT < 29) return "?"
        return try {
            (ctx.getSystemService(Context.POWER_SERVICE) as PowerManager).currentThermalStatus.toString()
        } catch (_: Exception) { "?" }
    }
}
