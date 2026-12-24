"""Wires SharpenRenderer into the Android app (record 119). Run once from the worktree root."""
import re, sys

root = "android/app/src/main/java/com/uscreen/"

def edit(path, pairs):
    p = root + path
    s = open(p).read()
    for old, new in pairs:
        if s.count(old) != 1:
            sys.exit(f"{path}: expected one match for {old[:60]!r}, found {s.count(old)}")
        s = s.replace(old, new)
    open(p, "w").write(s)
    print("edited", path)

edit("video/VideoReceiver.kt", [
    (
        "    private val surfaceReady = AtomicBoolean(false)\n",
        "    private val surfaceReady = AtomicBoolean(false)\n"
        "    /** Size of the SurfaceView in pixels, to tell whether the stream is smaller than the screen. */\n"
        "    @Volatile private var outputPixels = 0L\n"
        "    /** Upscale and sharpen pass between the decoder and the screen, when one is running (record 119). */\n"
        "    private var sharpen: SharpenRenderer? = null\n"
        "    /** The owner's choice from Settings: true = sharpen a stream smaller than the screen. */\n"
        "    @Volatile var sharpenWanted = true\n",
    ),
    (
        "        pendingSurface.set(surface)\n        surfaceReady.set(true)\n",
        "        pendingSurface.set(surface)\n"
        "        outputPixels = surfaceView.width.toLong() * surfaceView.height.toLong()\n"
        "        surfaceReady.set(true)\n",
    ),
    (
        "            codec.configure(format, surface, null, 0)\n",
        "            // A stream smaller than the screen goes through the sharpen pass, which then draws\n"
        "            // onto the SurfaceView; otherwise the decoder draws onto it directly as before.\n"
        "            val sharpenMode = effectiveSharpenMode()\n"
        "            val target = if (sharpenMode != SharpenRenderer.MODE_OFF &&\n"
        "                formatWidth.toLong() * formatHeight.toLong() < outputPixels\n"
        "            ) {\n"
        "                sharpen = SharpenRenderer.create(surface, formatWidth, formatHeight, sharpenMode)\n"
        "                sharpen?.inputSurface ?: surface\n"
        "            } else surface\n"
        "            DecoderLog.event(\n"
        "                \"sharpen\",\n"
        "                if (sharpen != null) \"${SharpenRenderer.modeName(sharpenMode)} ${formatWidth}x$formatHeight to the screen\"\n"
        "                else \"off (${SharpenRenderer.modeName(sharpenMode)} asked, stream ${formatWidth}x$formatHeight, screen $outputPixels px)\"\n"
        "            )\n"
        "            codec.configure(format, target, null, 0)\n",
    ),
    (
        "            try { created?.release() } catch (_: Exception) {}\n            frameCallbackThread?.quitSafely()\n",
        "            try { created?.release() } catch (_: Exception) {}\n"
        "            sharpen?.release()\n"
        "            sharpen = null\n"
        "            frameCallbackThread?.quitSafely()\n",
    ),
    (
        "            mediaCodec = null\n            frameCallbackThread?.quitSafely()\n            frameCallbackThread = null\n        }\n    }\n",
        "            mediaCodec = null\n"
        "            // After the decoder: it must stop drawing into the pass's surface first.\n"
        "            sharpen?.release()\n"
        "            sharpen = null\n"
        "            frameCallbackThread?.quitSafely()\n"
        "            frameCallbackThread = null\n"
        "        }\n"
        "    }\n"
        "\n"
        "    /**\n"
        "     * Settings changed the sharpen choice: rebuild the decoder so the new path takes effect.\n"
        "     */\n"
        "    fun setSharpen(wanted: Boolean) {\n"
        "        if (sharpenWanted == wanted) return\n"
        "        sharpenWanted = wanted\n"
        "        if (mediaCodec != null) Thread { resetCodec(if (wanted) \"sharpen on\" else \"sharpen off\") }.start()\n"
        "    }\n"
        "\n"
        "    /**\n"
        "     * The owner's setting, unless the test switch `debug.uscreen.sharpen` (off, sgsr or bilinear,\n"
        "     * set with `adb shell setprop`) says otherwise. bilinear runs the same GL path without the\n"
        "     * sharpening, to measure the path's own cost.\n"
        "     */\n"
        "    private fun effectiveSharpenMode(): Int {\n"
        "        val prop = readProp(\"debug.uscreen.sharpen\")\n"
        "        return when (prop) {\n"
        "            \"off\" -> SharpenRenderer.MODE_OFF\n"
        "            \"sgsr\" -> SharpenRenderer.MODE_SGSR\n"
        "            \"bilinear\" -> SharpenRenderer.MODE_BILINEAR\n"
        "            else -> if (sharpenWanted) SharpenRenderer.MODE_SGSR else SharpenRenderer.MODE_OFF\n"
        "        }\n"
        "    }\n"
        "\n"
        "    private fun readProp(name: String): String = try {\n"
        "        val proc = Runtime.getRuntime().exec(arrayOf(\"getprop\", name))\n"
        "        val value = proc.inputStream.bufferedReader().readText().trim()\n"
        "        proc.waitFor()\n"
        "        value\n"
        "    } catch (_: Exception) {\n"
        "        \"\"\n"
        "    }\n",
    ),
])

edit("Prefs.kt", [
    (
        "    var showStats: Boolean\n",
        "    /** Sharpen the picture when the computer sends fewer pixels than this screen has (record 119). */\n"
        "    var sharpenUpscale: Boolean\n"
        "        get() = sp.getBoolean(\"sharpen_upscale\", true)\n"
        "        set(v) = sp.edit().putBoolean(\"sharpen_upscale\", v).apply()\n"
        "\n"
        "    var showStats: Boolean\n",
    ),
])

edit("ui/SettingsSheet.kt", [
    (
        "    onDisconnect: () -> Unit = {},\n    onDismiss: () -> Unit,\n) {\n",
        "    onDisconnect: () -> Unit = {},\n"
        "    onSharpenChange: (Boolean) -> Unit = {},\n"
        "    onDismiss: () -> Unit,\n"
        ") {\n"
        "    var sharpenUpscale by remember { mutableStateOf(prefs?.sharpenUpscale ?: true) }\n",
    ),
    (
        "                                { onSetting(\"show_stats\", it) }\n                            )\n                        }\n",
        "                                { onSetting(\"show_stats\", it) }\n"
        "                            )\n"
        "                            SwitchRow(\n"
        "                                \"Sharpen lower-resolution picture\",\n"
        "                                \"When the computer sends fewer pixels than this screen has, sharpen it on the tablet's GPU instead of a plain stretch.\",\n"
        "                                sharpenUpscale,\n"
        "                                {\n"
        "                                    sharpenUpscale = it\n"
        "                                    prefs?.sharpenUpscale = it\n"
        "                                    onSharpenChange(it)\n"
        "                                }\n"
        "                            )\n"
        "                        }\n",
    ),
])
print("done")
