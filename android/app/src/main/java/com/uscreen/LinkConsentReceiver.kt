/*
 * Record 111: answers the computer's "may I use you as a screen?" over adb.
 */
package com.uscreen

import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/**
 * `adb shell am broadcast -n com.harshp2008.uscreenpro/com.uscreen.LinkConsentReceiver -a com.uscreen.LINK_QUERY --es host <name>`
 * returns `data="allow"`, `"ask"` or `"stopped"` (see [LinkConsent]).
 *
 * The manifest guards it with the DUMP permission, which only the shell (adb) and the system hold, so
 * other apps on the device can neither ask nor change anything through it.
 */
class LinkConsentReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != ACTION_QUERY) return
        val answer = LinkConsent.answerQuery(context, intent.getStringExtra("host"))
        if (isOrderedBroadcast) {
            resultCode = Activity.RESULT_OK
            resultData = answer
        }
    }

    companion object {
        const val ACTION_QUERY = "com.uscreen.LINK_QUERY"
    }
}
