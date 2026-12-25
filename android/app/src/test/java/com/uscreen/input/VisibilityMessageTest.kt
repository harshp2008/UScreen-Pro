package com.uscreen.input

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

/** The app_visibility message matches what the host parses (record 134). */
class VisibilityMessageTest {
    /** Both directions carry the type and the flag, nothing else. */
    @Test
    fun carriesTypeAndFlag() {
        for (v in listOf(true, false)) {
            val o = JSONObject(visibilityMessage(v))
            assertEquals("app_visibility", o.getString("type"))
            assertEquals(v, o.getBoolean("visible"))
            assertEquals(2, o.length())
        }
    }
}
