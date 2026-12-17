/*
 * What the tablet shows when the stream moves between USB and Wi-Fi (record 113).
 */
package com.uscreen.ui

import android.content.Context
import android.content.IntentFilter
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** How long the "Switched to Wi-Fi" notice stays up once the picture is back. */
const val LINK_NOTICE_MS = 1_500L

/**
 * The words of the notice shown when the picture comes back: "Switched to Wi-Fi" when the link
 * changed, "Reconnected over USB" when it came back on the same one.
 */
fun linkNoticeText(beforeUsb: Boolean, nowUsb: Boolean): String {
    val now = if (nowUsb) "USB" else "Wi-Fi"
    return if (beforeUsb != nowUsb) "Switched to $now" else "Reconnected over $now"
}

/**
 * True while a USB data link to a computer is up (the system's sticky USB_STATE broadcast). A
 * charger alone does not count, unlike [checkUsbConnected], which also counts charging.
 */
fun usbDataConnected(context: Context): Boolean = try {
    context.registerReceiver(null, IntentFilter("android.hardware.usb.action.USB_STATE"))
        ?.getBooleanExtra("connected", false) == true
} catch (_: Exception) {
    false
}

/** The short screen shown while the stream moves to the other link ("Switch screen" style). */
@Composable
fun LinkSwitchScreen() {
    Box(
        modifier = Modifier.fillMaxSize().background(Color(0xF0000000)),
        contentAlignment = Alignment.Center
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text("Switching connection…", fontSize = 20.sp, color = Color.White)
            Text(
                "Your screen is still on. It comes back in a moment.",
                fontSize = 13.sp,
                color = Color(0xB3FFFFFF),
                modifier = Modifier.padding(top = 6.dp)
            )
        }
    }
}

/** The small notice at the bottom of the picture once it is back ("Small notice" style). */
@Composable
fun LinkNotice(text: String, modifier: Modifier = Modifier) {
    Surface(
        color = Color(0xCC000000),
        shape = RoundedCornerShape(16.dp),
        modifier = modifier
    ) {
        Text(
            text = text,
            fontSize = 14.sp,
            color = Color.White,
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 7.dp)
        )
    }
}
