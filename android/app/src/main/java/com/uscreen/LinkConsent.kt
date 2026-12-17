/*
 * Record 111: this device decides whether a computer may use it as a screen.
 */
package com.uscreen

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.SystemClock
import android.util.Log

/**
 * The device's answer to "may this computer use you as a screen right now?".
 *
 * - `stopped`: the user tapped Disconnect here. The computer leaves the device alone (no new display,
 *   no `am start`) until the user opens UScreen on this device themselves.
 * - `allow`: auto-connect is on, or the user tapped Connect (or opened the app) since the device last
 *   started up.
 * - `ask`: auto-connect is off and nothing was allowed yet. A "Use as a second screen?" notification is
 *   posted (at most once every [ASK_EVERY_MS], and not again for [NOT_NOW_MS] after Not now).
 *
 * The computer asks with `am broadcast -n com.harshp2008.uscreenpro/com.uscreen.LinkConsentReceiver -a com.uscreen.LINK_QUERY`
 * (see `host/src/net/consent.rs`). An app without this receiver answers nothing, and the computer then
 * behaves as before record 111.
 */
object LinkConsent {
    const val STOPPED = "stopped"
    const val ALLOW = "allow"
    const val ASK = "ask"

    /** Sent inside the app (package-scoped) to close a running session at once. */
    const val ACTION_STOP_LOCAL = "com.uscreen.LINK_STOP"

    private const val TAG = "UScreenConsent"
    private const val ASK_CHANNEL = "uscreen_connect_request"
    const val ASK_NOTIFICATION_ID = 3
    private const val ASK_EVERY_MS = 10 * 60 * 1000L
    private const val NOT_NOW_MS = 60 * 60 * 1000L

    /** Wall-clock time of the current boot, to the second; changes when the device restarts. */
    private fun bootEpochSecs(): Long =
        (System.currentTimeMillis() - SystemClock.elapsedRealtime()) / 1000L

    /** Whether a Connect tap (or a manual open) was made since this boot. */
    private fun allowedThisBoot(prefs: Prefs): Boolean {
        val at = prefs.linkAllowedBootSecs
        // The boot time read twice can differ by a second or two (clock adjustments); a new boot moves it by far more.
        return at > 0 && kotlin.math.abs(at - bootEpochSecs()) <= 60
    }

    /** The current answer, without side effects. */
    fun answer(context: Context): String {
        val prefs = Prefs(context)
        return when {
            prefs.linkStopped -> STOPPED
            prefs.autoConnect -> ALLOW
            allowedThisBoot(prefs) -> ALLOW
            else -> ASK
        }
    }

    /** The answer for the computer's query; posts the Connect notification when it is `ask`. */
    fun answerQuery(context: Context, host: String?): String {
        val prefs = Prefs(context)
        cleanName(host)?.let { prefs.lastHostName = it }
        val a = answer(context)
        if (a == ASK) postAsk(context, prefs)
        return a
    }

    /** The user tapped Connect: allow until Disconnect or the next restart of this device. */
    fun allowNow(context: Context) {
        val prefs = Prefs(context)
        prefs.linkStopped = false
        prefs.linkAllowedBootSecs = bootEpochSecs()
        prefs.linkNotNowUntil = 0L
        cancelAsk(context)
        Log.i(TAG, "Connect tapped: computer may use this device until Disconnect or restart")
    }

    /** The user opened UScreen here themselves: that is a yes, and it ends an earlier Disconnect. */
    fun openedByUser(context: Context) {
        val prefs = Prefs(context)
        if (prefs.linkStopped) Log.i(TAG, "App opened by the user: Disconnect lifted")
        prefs.linkStopped = false
        prefs.linkAllowedBootSecs = bootEpochSecs()
        cancelAsk(context)
    }

    /** Not now: say nothing more for an hour; the computer keeps waiting. */
    fun notNow(context: Context) {
        Prefs(context).linkNotNowUntil = System.currentTimeMillis() + NOT_NOW_MS
        cancelAsk(context)
    }

    /**
     * Disconnect: remember it, close the running session in the app, stop the foreground service. The
     * computer sees `stopped` on its next query (every few seconds) and removes the display.
     */
    fun stop(context: Context) {
        val prefs = Prefs(context)
        prefs.linkStopped = true
        prefs.linkAllowedBootSecs = 0L
        cancelAsk(context)
        context.sendBroadcast(Intent(ACTION_STOP_LOCAL).setPackage(context.packageName))
        context.stopService(Intent(context, StreamingService::class.java))
        Log.i(TAG, "Disconnect tapped: the computer will leave this device alone until UScreen is opened here")
    }

    /** Whether a launch from the computer (an intent with its ports or token) may go ahead. */
    fun admitsHostLaunch(context: Context): Boolean = answer(context) == ALLOW

    /** Name of the computer as last reported, for notifications. */
    fun hostName(context: Context): String = Prefs(context).lastHostName ?: "your computer"

    /** Keeps letters, digits, space and `._-`, at most 40 characters, like the computer does. */
    private fun cleanName(raw: String?): String? {
        val s = raw?.filter { it.isLetterOrDigit() || it in " ._-" }?.trim()?.take(40)
        return s?.takeIf { it.isNotEmpty() }
    }

    private fun postAsk(context: Context, prefs: Prefs) {
        val now = System.currentTimeMillis()
        if (now < prefs.linkNotNowUntil) return
        if (now - prefs.linkLastAskAt < ASK_EVERY_MS) return
        prefs.linkLastAskAt = now
        val nm = context.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(
            NotificationChannel(ASK_CHANNEL, "Connection requests", NotificationManager.IMPORTANCE_HIGH).apply {
                description = "A computer asks to use this device as a screen (auto-connect off)"
            }
        )
        fun action(a: String, req: Int) = PendingIntent.getBroadcast(
            context, req,
            Intent(context, LinkActionReceiver::class.java).setAction(a),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        val host = hostName(context)
        val text = "$host wants to use this device as a second screen. Nothing happens until you tap Connect."
        val note = Notification.Builder(context, ASK_CHANNEL)
            .setSmallIcon(android.R.drawable.ic_menu_view)
            .setContentTitle("Use as a second screen for $host?")
            .setContentText(text)
            .setStyle(Notification.BigTextStyle().bigText(text))
            .addAction(Notification.Action.Builder(null, "Connect", action(LinkActionReceiver.ACTION_CONNECT, 11)).build())
            .addAction(Notification.Action.Builder(null, "Not now", action(LinkActionReceiver.ACTION_NOT_NOW, 12)).build())
            .setAutoCancel(true)
            .setTimeoutAfter(ASK_EVERY_MS)
            .build()
        if (nm.areNotificationsEnabled()) nm.notify(ASK_NOTIFICATION_ID, note)
    }

    private fun cancelAsk(context: Context) {
        context.getSystemService(NotificationManager::class.java).cancel(ASK_NOTIFICATION_ID)
    }
}
