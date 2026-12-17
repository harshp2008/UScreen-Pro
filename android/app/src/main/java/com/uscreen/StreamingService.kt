/*
 * Foreground service that keeps the app's process (and with it the video and input sockets) alive
 * while the activity is in the background.
 */
package com.uscreen

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.os.Build
import android.os.IBinder
import android.net.wifi.WifiManager
import android.os.PowerManager
import android.util.Log

// PLATFORM(android): foreground service of type connectedDevice (Android 14 and later require the type)
/**
 * Foreground service that keeps the process (and thus the video and input sockets) alive while the
 * activity is in the background, holding a partial wake lock and a Wi-Fi lock for the duration.
 *
 * Streaming itself does not depend on it: if the platform refuses the foreground start the service
 * stops itself instead of crashing the app.
 */
class StreamingService : Service() {
    /** Notification channel and notification ids, and the log tag. */
    companion object {
        const val CHANNEL_ID = "uscreen_streaming"
        const val NOTIFICATION_ID = 1
        private const val TAG = "UScreenService"
    }

    private var wakeLock: PowerManager.WakeLock? = null
    private var wifiLock: WifiManager.WifiLock? = null

    /** Creates the notification channel. */
    override fun onCreate() {
        super.onCreate()
        createNotificationChannel()
    }

    /**
     * Starts as a foreground service with an ongoing notification and takes the wake and Wi-Fi locks; stays sticky so the system restarts it.
     */
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val notificationIntent = Intent(this, MainActivity::class.java)
        val pendingIntent = PendingIntent.getActivity(
            this, 0, notificationIntent,
            PendingIntent.FLAG_IMMUTABLE
        )

        // Record 111: say which computer is using this device, and give a Disconnect button that
        // works from the notification shade or the lock screen.
        val disconnect = PendingIntent.getBroadcast(
            this, 21,
            Intent(this, LinkActionReceiver::class.java).setAction(LinkActionReceiver.ACTION_DISCONNECT),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        val host = LinkConsent.hostName(this)
        val text = "Tap Disconnect to stop. $host won't connect again until you open UScreen here."
        val notification = Notification.Builder(this, CHANNEL_ID)
            .setContentTitle("Second screen for $host")
            .setContentText(text)
            .setStyle(Notification.BigTextStyle().bigText(text))
            .setSmallIcon(android.R.drawable.ic_menu_view)
            .setContentIntent(pendingIntent)
            .addAction(Notification.Action.Builder(null, "Disconnect", disconnect).build())
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setOngoing(true)
            .build()

        // Never let this kill the app. The foreground service only helps the
        // process survive backgrounding — streaming itself does not depend on
        // it, so a platform rejection (the FGS type rules change between
        // Android releases) must degrade, not crash.
        try {
            startForeground(NOTIFICATION_ID, notification)
        } catch (e: Exception) {
            android.util.Log.e(
                "UScreenService",
                "startForeground rejected: ${e.message}. Continuing without it.",
                e
            )
            stopSelf()
            return START_NOT_STICKY
        }

        // Acquire a partial wake lock to prevent CPU sleep.
        //
        // Guarded against re-entry: onStartCommand runs again on every
        // startService call and on every START_STICKY restart, and the previous
        // version replaced the field each time without releasing the old lock,
        // leaking one wake lock per restart.
        if (wakeLock?.isHeld != true) {
            val pm = getSystemService(POWER_SERVICE) as PowerManager
            wakeLock = pm.newWakeLock(
                PowerManager.PARTIAL_WAKE_LOCK,
                "UScreen::StreamingWakeLock"
            ).apply {
                setReferenceCounted(false)
                acquire(4 * 60 * 60 * 1000L) // 4 hours max
            }
        }

        // Keep the Wi-Fi radio out of power save.
        //
        // Over USB this changes nothing, but over Wi-Fi it is the difference
        // between a usable fallback and an unusable one. Left alone, Android
        // dozes the radio between frames and the cost of waking it lands on
        // whatever frame arrives next: measured p50 stayed near 33ms while
        // individual frames reached three quarters of a second. A stream of
        // small packets sixty times a second is exactly the traffic pattern
        // power save handles worst.
        //
        // LOW_LATENCY over HIGH_PERF: it also asks the driver for a
        // low-latency mode, and HIGH_PERF is deprecated from API 29. It only
        // applies while the screen is on and this app is foreground, which is
        // precisely when frames are arriving.
        if (wifiLock?.isHeld != true) {
            try {
                val wm = applicationContext.getSystemService(WIFI_SERVICE) as WifiManager
                val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    WifiManager.WIFI_MODE_FULL_LOW_LATENCY
                } else {
                    @Suppress("DEPRECATION")
                    WifiManager.WIFI_MODE_FULL_HIGH_PERF
                }
                wifiLock = wm.createWifiLock(mode, "UScreen::StreamingWifiLock").apply {
                    setReferenceCounted(false)
                    acquire()
                }
                Log.i(TAG, "Wi-Fi lock held (low latency)")
            } catch (e: Exception) {
                // Not fatal: it only costs latency on a wireless link.
                Log.w(TAG, "Could not take a Wi-Fi lock: ${e.message}")
            }
        }

        return START_STICKY
    }

    /** Releases the wake and Wi-Fi locks if they are held. */
    override fun onDestroy() {
        wakeLock?.let {
            if (it.isHeld) it.release()
        }
        wifiLock?.let {
            if (it.isHeld) it.release()
        }
        super.onDestroy()
    }

    /** Not bindable. */
    override fun onBind(intent: Intent?): IBinder? = null

    /** Creates the low-importance, badge-less channel for the ongoing streaming notification. */
    private fun createNotificationChannel() {
        val channel = NotificationChannel(
            CHANNEL_ID,
            "UScreen Streaming",
            NotificationManager.IMPORTANCE_LOW
        ).apply {
            description = "Keeps UScreen alive while streaming"
            setShowBadge(false)
        }
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(channel)
    }
}
