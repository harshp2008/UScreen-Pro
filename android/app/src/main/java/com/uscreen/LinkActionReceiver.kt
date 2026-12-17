/*
 * Record 111: the Connect, Not now and Disconnect buttons in UScreen's notifications.
 */
package com.uscreen

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/**
 * Not exported: only this app's own notification buttons reach it (they are PendingIntents owned by
 * the app), so no other app and no adb command can press them.
 */
class LinkActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            ACTION_CONNECT -> LinkConsent.allowNow(context)
            ACTION_NOT_NOW -> LinkConsent.notNow(context)
            ACTION_DISCONNECT -> LinkConsent.stop(context)
        }
    }

    companion object {
        const val ACTION_CONNECT = "com.uscreen.action.LINK_CONNECT"
        const val ACTION_NOT_NOW = "com.uscreen.action.LINK_NOT_NOW"
        const val ACTION_DISCONNECT = "com.uscreen.action.LINK_DISCONNECT"
    }
}
