/*
 * The host-to-app model: `HostConfig` (what the host pushes), `HostNotice` (a state the host announced),
 * the reconnect policy, and the dim/undim fade curves.
 */
package com.uscreen

import com.uscreen.input.Haptics
import com.uscreen.input.TouchpadShape

import android.view.animation.AccelerateDecelerateInterpolator
import android.view.animation.AccelerateInterpolator
import android.view.animation.DecelerateInterpolator
import android.view.animation.Interpolator
import android.view.animation.LinearInterpolator
import android.view.animation.PathInterpolator
import org.json.JSONObject
import kotlin.math.pow

/*
 * Pure pieces of the host link: what the host pushes as settings, how long a lost link is retried
 * before the app calls the host offline, and the fade curves of the idle dimming. None of it needs
 * a device, so all of it is covered by JVM tests.
 */

/**
 * The per-device settings the host pushes as `config_update` (global default merged with this
 * device's override) and that the app mirrors into [Prefs] and its UI. The tablet's own toggles go
 * the other way as `setting` messages, so both sides always show the same values.
 *
 * [inputMode] is exactly one of `display`, `touchpad`, `stylus`. [wifiConfigured] is informational
 * (the host knows a Wi-Fi address for this tablet, so the pairing button is hidden).
 */
data class HostConfig(
    val inputMode: String = MODE_DISPLAY,
    val immersiveMode: Boolean = false,
    val showStats: Boolean = false,
    val touchInput: Boolean = true,
    val touchOnLockScreen: Boolean = false,
    val keepDisplayAliveWhenLocked: Boolean = true,
    val keepConnectedInBackground: Boolean = false,
    /** Host only: keep this tablet's screen on the computer while the app is not on screen (record 134). */
    val keepDisplayInBackground: Boolean = true,
    val blankPenOnly: Boolean = true,
    val orientation: String = "auto",
    val themeMode: String = "system",
    val batterySaverOnDisconnect: Boolean = false,
    val batterySaverLock: Boolean = false,
    val idleDimEnabled: Boolean = false,
    val idleDimTimeoutSecs: Int = 60,
    val dimCurve: String = "ease_out",
    val undimCurve: String = "ease_in",
    val dimDurationMs: Long = 3000,
    val undimDurationMs: Long = 500,
    val wifiConfigured: Boolean = false,
    val touchpadHaptics: Boolean = true,
    /** `light`, `medium` or `strong`. */
    val touchpadHapticStrength: String = Haptics.MEDIUM,
    /** A short click sound on touchpad clicks. */
    val touchpadClickSound: Boolean = false,
    /** `clickpad` (tap anywhere) or `classic` (a pad that moves the pointer, with buttons along the bottom). */
    val touchpadStyle: String = STYLE_CLICKPAD,
    /** Classic style: a middle button between left and right. */
    val touchpadMiddleButton: Boolean = false,
    /** Classic style: a tap on the pad clicks. */
    val touchpadClassicTap: Boolean = false,
    /** Touchpad mode sends raw fingers for the computer's libinput to recognise (the host's effective value). */
    val nativeGestures: Boolean = true,
    /** Touchpad sensitivity in percent (50-200): how far things move per finger travel. */
    val touchpadSensitivity: Int = 100,
    val rightClickMethod: String = RIGHT_CLICK_ZONE,
    val touchpadShape: String = TouchpadShape.FULL,
    val stylusStyle: String = STYLUS_AUTO,
    /** The computer can do the Dynamic pen style (GNOME on Wayland); false hides it. Older hosts never say, so it stays true. */
    val dynamicPenAvailable: Boolean = true,
    val stylusButtonPrimary: String = PEN_BUTTON_RIGHT,
    val stylusButtonSecondary: String = PEN_BUTTON_MIDDLE,
    /** The pen's long-press menu on the computer (cut, copy, paste ...), its look and hold time. */
    val penMenu: Boolean = true,
    val penMenuStyle: String = "text",
    val penMenuHoldMs: Int = 500,
) {
    /** True while the host streams video to this tablet (only Display mode does). */
    val streamsVideo: Boolean get() = inputMode == MODE_DISPLAY

    /** Copy with one setting changed, as the tablet's own toggles do; null for an unknown key or a wrong type. */
    fun withSetting(key: String, value: Any): HostConfig? = when (key) {
        "input_mode" -> (value as? String)?.takeIf { it in MODES }?.let { copy(inputMode = it) }
        "immersive_mode" -> (value as? Boolean)?.let { copy(immersiveMode = it) }
        "show_stats" -> (value as? Boolean)?.let { copy(showStats = it) }
        "touch_input" -> (value as? Boolean)?.let { copy(touchInput = it) }
        "touch_on_lock_screen" -> (value as? Boolean)?.let { copy(touchOnLockScreen = it) }
        "keep_display_alive_when_locked" -> (value as? Boolean)?.let { copy(keepDisplayAliveWhenLocked = it) }
        "keep_connected_in_background" -> (value as? Boolean)?.let { copy(keepConnectedInBackground = it) }
        "keep_display_in_background" -> (value as? Boolean)?.let { copy(keepDisplayInBackground = it) }
        "blank_pen_only" -> (value as? Boolean)?.let { copy(blankPenOnly = it) }
        "orientation" -> (value as? String)?.let { copy(orientation = it) }
        "theme_mode" -> (value as? String)?.let { copy(themeMode = it) }
        "battery_saver_on_disconnect" -> (value as? Boolean)?.let { copy(batterySaverOnDisconnect = it) }
        "battery_saver_lock" -> (value as? Boolean)?.let { copy(batterySaverLock = it) }
        "idle_dim_enabled" -> (value as? Boolean)?.let { copy(idleDimEnabled = it) }
        "idle_dim_timeout_secs" -> (value as? Int)?.let { copy(idleDimTimeoutSecs = it) }
        "touchpad_shape" -> (value as? String)?.takeIf { it in TouchpadShape.SHAPES }?.let { copy(touchpadShape = it) }
        "touchpad_haptics" -> (value as? Boolean)?.let { copy(touchpadHaptics = it) }
        "touchpad_haptic_strength" -> (value as? String)?.takeIf { it in Haptics.STRENGTHS }?.let { copy(touchpadHapticStrength = it) }
        "touchpad_click_sound" -> (value as? Boolean)?.let { copy(touchpadClickSound = it) }
        "touchpad_style" -> (value as? String)?.takeIf { it in TOUCHPAD_STYLES }?.let { copy(touchpadStyle = it) }
        "touchpad_middle_button" -> (value as? Boolean)?.let { copy(touchpadMiddleButton = it) }
        "touchpad_classic_tap" -> (value as? Boolean)?.let { copy(touchpadClassicTap = it) }
        "native_gestures" -> (value as? Boolean)?.let { copy(nativeGestures = it) }
        "touchpad_sensitivity" -> (value as? Int)?.let { copy(touchpadSensitivity = it.coerceIn(50, 200)) }
        "right_click_method" -> (value as? String)?.takeIf { it in RIGHT_CLICK_METHODS }?.let { copy(rightClickMethod = it) }
        "stylus_style" -> (value as? String)?.takeIf { it in STYLUS_STYLES }?.let { copy(stylusStyle = it) }
        "stylus_button_primary" -> (value as? String)?.takeIf { it in PEN_BUTTONS }?.let { copy(stylusButtonPrimary = it) }
        "stylus_button_secondary" -> (value as? String)?.takeIf { it in PEN_BUTTONS }?.let { copy(stylusButtonSecondary = it) }
        "pen_menu" -> (value as? Boolean)?.let { copy(penMenu = it) }
        "pen_menu_style" -> (value as? String)?.takeIf { it == "text" || it == "icons" }?.let { copy(penMenuStyle = it) }
        "pen_menu_hold_ms" -> (value as? Int)?.let { copy(penMenuHoldMs = it.coerceIn(300, 3000)) }
        else -> null
    }

    /**
     * Wire names of the input modes, pen styles and pen buttons exactly as they appear in `config_update` messages and on disk; do not rename them.
     */
    companion object {
        const val MODE_DISPLAY = "display"
        const val MODE_TOUCHPAD = "touchpad"
        const val MODE_STYLUS = "stylus"
        val MODES = listOf(MODE_DISPLAY, MODE_TOUCHPAD, MODE_STYLUS)

        /** A tap in the bottom-right strip right-clicks (default). */
        const val RIGHT_CLICK_ZONE = "bottom_right_zone"

        /** A two-finger tap right-clicks. */
        const val RIGHT_CLICK_TWO_FINGER = "two_finger_tap"
        val RIGHT_CLICK_METHODS = listOf(RIGHT_CLICK_ZONE, RIGHT_CLICK_TWO_FINGER)

        /** A modern pad: tap anywhere to click. */
        const val STYLE_CLICKPAD = "clickpad"

        /** An old pad: it only moves the pointer, and real buttons sit along the bottom. */
        const val STYLE_CLASSIC = "classic"
        val TOUCHPAD_STYLES = listOf(STYLE_CLICKPAD, STYLE_CLASSIC)

        /**
         * What the pen is: `auto` (default; the computer keeps a visible cursor under the pen and gives
         * drawing programs pressure and tilt), a mouse pointer, or a pressure and tilt graphics tablet.
         */
        const val STYLUS_AUTO = "auto"
        const val STYLUS_MOUSE = "mouse"
        const val STYLUS_TABLET = "tablet"
        val STYLUS_STYLES = listOf(STYLUS_AUTO, STYLUS_MOUSE, STYLUS_TABLET)

        /** What a pen side button does in mouse style. */
        const val PEN_BUTTON_RIGHT = "right"
        const val PEN_BUTTON_MIDDLE = "middle"
        const val PEN_BUTTON_NONE = "none"
        /** What a pen side button may do: the mouse buttons, nothing, a key combination, or the pen menu (same names as the computer). */
        val PEN_BUTTONS = listOf(
            PEN_BUTTON_RIGHT, PEN_BUTTON_MIDDLE, PEN_BUTTON_NONE,
            "undo", "redo", "copy", "paste", "cut", "select-all", "menu",
        )

        /** Read a `config_update` message; fields it does not carry keep [base]'s value. */
        fun fromJson(o: JSONObject, base: HostConfig): HostConfig = HostConfig(
            inputMode = o.optString("input_mode", base.inputMode).takeIf { it in MODES } ?: base.inputMode,
            immersiveMode = o.optBoolean("immersive_mode", base.immersiveMode),
            showStats = o.optBoolean("show_stats", base.showStats),
            touchInput = o.optBoolean("touch_input", base.touchInput),
            touchOnLockScreen = o.optBoolean("touch_on_lock_screen", base.touchOnLockScreen),
            keepDisplayAliveWhenLocked = o.optBoolean("keep_display_alive_when_locked", base.keepDisplayAliveWhenLocked),
            keepConnectedInBackground = o.optBoolean("keep_connected_in_background", base.keepConnectedInBackground),
            keepDisplayInBackground = o.optBoolean("keep_display_in_background", base.keepDisplayInBackground),
            blankPenOnly = o.optBoolean("blank_pen_only", base.blankPenOnly),
            orientation = o.optString("orientation", base.orientation),
            themeMode = o.optString("theme_mode", base.themeMode),
            batterySaverOnDisconnect = o.optBoolean("battery_saver_on_disconnect", base.batterySaverOnDisconnect),
            batterySaverLock = o.optBoolean("battery_saver_lock", base.batterySaverLock),
            idleDimEnabled = o.optBoolean("idle_dim_enabled", base.idleDimEnabled),
            idleDimTimeoutSecs = o.optInt("idle_dim_timeout_secs", base.idleDimTimeoutSecs),
            dimCurve = o.optString("dim_curve", base.dimCurve),
            undimCurve = o.optString("undim_curve", base.undimCurve),
            dimDurationMs = o.optLong("dim_duration_ms", base.dimDurationMs),
            undimDurationMs = o.optLong("undim_duration_ms", base.undimDurationMs),
            wifiConfigured = o.optBoolean("wifi_configured", base.wifiConfigured),
            touchpadHaptics = o.optBoolean("touchpad_haptics", base.touchpadHaptics),
            touchpadHapticStrength = o.optString("touchpad_haptic_strength", base.touchpadHapticStrength)
                .takeIf { it in Haptics.STRENGTHS } ?: base.touchpadHapticStrength,
            touchpadClickSound = o.optBoolean("touchpad_click_sound", base.touchpadClickSound),
            touchpadStyle = o.optString("touchpad_style", base.touchpadStyle)
                .takeIf { it in TOUCHPAD_STYLES } ?: base.touchpadStyle,
            touchpadMiddleButton = o.optBoolean("touchpad_middle_button", base.touchpadMiddleButton),
            touchpadClassicTap = o.optBoolean("touchpad_classic_tap", base.touchpadClassicTap),
            nativeGestures = o.optBoolean("native_gestures", base.nativeGestures),
            touchpadSensitivity = o.optInt("touchpad_sensitivity", base.touchpadSensitivity).coerceIn(50, 200),
            rightClickMethod = o.optString("right_click_method", base.rightClickMethod)
                .takeIf { it in RIGHT_CLICK_METHODS } ?: base.rightClickMethod,
            touchpadShape = o.optString("touchpad_shape", base.touchpadShape)
                .takeIf { it in TouchpadShape.SHAPES } ?: base.touchpadShape,
            stylusStyle = o.optString("stylus_style", base.stylusStyle)
                .takeIf { it in STYLUS_STYLES } ?: base.stylusStyle,
            dynamicPenAvailable = o.optBoolean("dynamic_pen_available", base.dynamicPenAvailable),
            stylusButtonPrimary = o.optString("stylus_button_primary", base.stylusButtonPrimary)
                .takeIf { it in PEN_BUTTONS } ?: base.stylusButtonPrimary,
            stylusButtonSecondary = o.optString("stylus_button_secondary", base.stylusButtonSecondary)
                .takeIf { it in PEN_BUTTONS } ?: base.stylusButtonSecondary,
            penMenu = o.optBoolean("pen_menu", base.penMenu),
            penMenuStyle = o.optString("pen_menu_style", base.penMenuStyle)
                .takeIf { it == "text" || it == "icons" } ?: base.penMenuStyle,
            penMenuHoldMs = o.optInt("pen_menu_hold_ms", base.penMenuHoldMs).coerceIn(300, 3000),
        )

        /** The saved copy of the synced settings, so a restart shows the last known values before the host answers. */
        fun fromPrefs(prefs: Prefs): HostConfig = HostConfig(
            inputMode = prefs.inputMode,
            immersiveMode = prefs.immersiveModeEnabled,
            showStats = prefs.showStats,
            touchInput = prefs.touchEnabled,
            touchOnLockScreen = prefs.touchOnLockScreen,
            keepDisplayAliveWhenLocked = prefs.keepDisplayAliveWhenLocked,
            keepConnectedInBackground = prefs.keepConnectedInBackground,
            blankPenOnly = prefs.blankPenOnly,
            orientation = Prefs.orientationName(prefs.orientation),
            themeMode = Prefs.themeName(prefs.themeMode),
            batterySaverOnDisconnect = prefs.batterySaverOnDisconnect,
            batterySaverLock = prefs.batterySaverLock,
            wifiConfigured = prefs.wifiConfigured,
            touchpadHaptics = prefs.touchpadHaptics,
            touchpadHapticStrength = prefs.touchpadHapticStrength,
            touchpadClickSound = prefs.touchpadClickSound,
            touchpadStyle = prefs.touchpadStyle,
            touchpadMiddleButton = prefs.touchpadMiddleButton,
            touchpadClassicTap = prefs.touchpadClassicTap,
            nativeGestures = prefs.nativeGestures,
            touchpadSensitivity = prefs.touchpadSensitivity,
            rightClickMethod = prefs.rightClickMethod,
            touchpadShape = prefs.touchpadShape,
            stylusStyle = prefs.stylusStyle,
            stylusButtonPrimary = prefs.stylusButtonPrimary,
            stylusButtonSecondary = prefs.stylusButtonSecondary,
            penMenu = prefs.penMenu,
            penMenuStyle = prefs.penMenuStyle,
            penMenuHoldMs = prefs.penMenuHoldMs,
        )
    }
}

/**
 * Decides when a lost link to the host turns into "Host Offline".
 *
 * The app retries every [RETRY_INTERVAL_MS]; only after the link has been down continuously for
 * [offlineAfterMs] does [expired] become true. One successful connection resets the clock, so a
 * flaky cable never adds up to an offline verdict. Time is passed in so tests need no real clock.
 */
class ReconnectPolicy(private val offlineAfterMs: Long = OFFLINE_AFTER_MS) {
    /** Timing constants of the reconnect policy. */
    companion object {
        /** Gap between two connection attempts. */
        const val RETRY_INTERVAL_MS = 2_000L

        /**
         * Waits before the first attempts after a live link drops (record 113). A planned USB <-> Wi-Fi
         * switch has the new link ready within about half a second, so the first tries come quickly;
         * after these the app falls back to [RETRY_INTERVAL_MS]. About 2.5 s of quick tries in all.
         */
        val QUICK_RETRY_MS = longArrayOf(250L, 250L, 500L, 500L, 1_000L)

        /** Wait before attempt [n] (counted from 0) since the link was last live. */
        fun retryDelayMs(n: Int): Long = QUICK_RETRY_MS.getOrElse(n) { RETRY_INTERVAL_MS }

        /** Consecutive failure time after which the host counts as offline. */
        const val OFFLINE_AFTER_MS = 120_000L
    }

    private var downSince = -1L

    /** The link is up (or the app is intentionally disconnected): forget earlier failures. */
    fun linkUp() {
        downSince = -1L
    }

    /** The link is down at [nowMs]; the first call of a streak starts the clock. */
    fun linkDown(nowMs: Long) {
        if (downSince < 0) downSince = nowMs
    }

    /** How long the current streak of failures has lasted; 0 when the link is up. */
    fun downForMs(nowMs: Long): Long = if (downSince < 0) 0 else (nowMs - downSince).coerceAtLeast(0)

    /** True once the failures have lasted [offlineAfterMs] without a single success. */
    fun expired(nowMs: Long): Boolean = downSince >= 0 && downForMs(nowMs) >= offlineAfterMs
}

/** Fade curves of the idle dimming, by the names the host sends. */
object FadeCurve {
    /** Brightness the dim fades down to (5%). */
    const val DIM_LEVEL = 0.05f

    /** Brightness the undim fades back up to. */
    const val FULL_LEVEL = 1.0f

    /** Brightness battery saver drops to once the reconnect window has expired (10%). */
    const val BATTERY_SAVER_LEVEL = 0.10f

    /** Slow start, steep finish: `(2^(10t) - 1) / 1023`, so it still starts at 0 and ends at exactly 1. */
    fun exponential(t: Float): Float {
        val x = t.coerceIn(0f, 1f)
        return ((2.0.pow(10.0 * x) - 1.0) / 1023.0).toFloat()
    }

    /** Same curve as an [Interpolator]. */
    object Exponential : Interpolator {
        /** Maps linear time to the `exponential` curve. */
        override fun getInterpolation(input: Float): Float = exponential(input)
    }

    /**
     * Control points of a `bezier:x1,y1,x2,y2` curve (a CSS-style cubic Bezier through (0,0) and (1,1)), or
     * null when the text is not one. x is clamped to 0..1 as [PathInterpolator] requires.
     */
    fun parseBezier(name: String): FloatArray? {
        val body = name.trim().removePrefix("bezier:").takeIf { it.length != name.trim().length } ?: return null
        val n = body.split(",").map { it.trim().toFloatOrNull() ?: return null }
        if (n.size != 4 || n.any { !it.isFinite() }) return null
        return floatArrayOf(n[0].coerceIn(0f, 1f), n[1], n[2].coerceIn(0f, 1f), n[3])
    }

    /** Map a curve name (a preset, or `bezier:x1,y1,x2,y2`) to its [Interpolator]. */
    fun interpolator(name: String): Interpolator {
        parseBezier(name)?.let { return PathInterpolator(it[0], it[1], it[2], it[3]) }
        return when (name.trim().lowercase()) {
            "ease_in" -> AccelerateInterpolator()
            "ease_out" -> DecelerateInterpolator()
            "ease_in_out" -> AccelerateDecelerateInterpolator()
            "exponential" -> Exponential
            else -> LinearInterpolator()
        }
    }
}

/** A state the host announced over the input socket; the UI covers the screen with an overlay while it holds. */
data class HostNotice(val kind: Kind, val host: String = "", val device: String = "") {
    /**
     * What the host announced: its operation is paused, its settings are being changed, or the app is being updated.
     */
    enum class Kind { PAUSED, SETTINGS, UPDATING }
}
