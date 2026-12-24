package com.uscreen

import com.uscreen.ui.linkNoticeText
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Tests of the quick reconnect after a link drops and of the link-change notice (record 113). */
class LinkChangeTest {
    /** The first tries after a drop are quick, then the normal 2 s wait comes back for good. */
    @Test
    fun retriesStartQuickThenSettleOnTheNormalWait() {
        assertEquals(250L, ReconnectPolicy.retryDelayMs(0))
        assertEquals(250L, ReconnectPolicy.retryDelayMs(1))
        assertEquals(500L, ReconnectPolicy.retryDelayMs(2))
        assertEquals(1_000L, ReconnectPolicy.retryDelayMs(4))
        assertEquals(ReconnectPolicy.RETRY_INTERVAL_MS, ReconnectPolicy.retryDelayMs(5))
        assertEquals(ReconnectPolicy.RETRY_INTERVAL_MS, ReconnectPolicy.retryDelayMs(500))
        // The quick tries add up to under 3 s, so a lost link is not hammered for long.
        assertTrue(ReconnectPolicy.QUICK_RETRY_MS.sum() < 3_000L)
    }

    /** The notice names the new link, and says "Reconnected" when the link did not change. */
    @Test
    fun noticeNamesTheNewLink() {
        assertEquals("Switched to Wi-Fi", linkNoticeText(beforeUsb = true, nowUsb = false))
        assertEquals("Switched to USB", linkNoticeText(beforeUsb = false, nowUsb = true))
        assertEquals("Reconnected over USB", linkNoticeText(beforeUsb = true, nowUsb = true))
        assertEquals("Reconnected over Wi-Fi", linkNoticeText(beforeUsb = false, nowUsb = false))
    }
}
