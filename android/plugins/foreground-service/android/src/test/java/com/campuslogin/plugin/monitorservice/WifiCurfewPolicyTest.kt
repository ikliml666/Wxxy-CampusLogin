package com.campuslogin.plugin.monitorservice

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WifiCurfewPolicyTest {
    @Test
    fun failedTargetIsRetriedOnTheNextMinute() {
        assertFalse(WifiCurfewPolicy.shouldAttempt(nowMs = 90_000, lastAttemptMs = 60_000))
        assertTrue(WifiCurfewPolicy.shouldAttempt(nowMs = 120_000, lastAttemptMs = 60_000))
    }

    @Test
    fun wallClockResetDoesNotSuppressRetries() {
        assertTrue(WifiCurfewPolicy.shouldAttempt(nowMs = 10_000, lastAttemptMs = 90_000))
        assertTrue(WifiCurfewPolicy.shouldAttempt(nowMs = 10_000, lastAttemptMs = 0))
    }

    @Test
    fun allowedTargetsRotateInsteadOfStoppingAtFirstFailure() {
        assertEquals(0, WifiCurfewPolicy.targetIndex(cursor = 0, count = 2))
        assertEquals(1, WifiCurfewPolicy.targetIndex(cursor = 1, count = 2))
        assertEquals(0, WifiCurfewPolicy.targetIndex(cursor = 2, count = 2))
        assertEquals(1, WifiCurfewPolicy.targetIndex(cursor = 4, count = 3))
        assertEquals(1, WifiCurfewPolicy.targetIndex(cursor = -1, count = 2))
    }

    @Test
    fun staleJournalIdsAreForgottenOnlyAfterSuccessfulSystemListing() {
        val recorded = setOf("1", "2", "3", "bad")
        assertEquals(
            setOf("1", "3"),
            WifiCurfewPolicy.staleNetIds(recorded, validNetIds = setOf(2)),
        )
        assertTrue(WifiCurfewPolicy.staleNetIds(recorded, validNetIds = null).isEmpty())
        assertFalse(WifiCurfewPolicy.successfulNetworkListing("exit=1\npermission denied\n"))
        assertTrue(WifiCurfewPolicy.successfulNetworkListing("exit=0\nNetwork Id SSID Security\n"))
        assertEquals(
            setOf("bad", "-2"),
            WifiCurfewPolicy.invalidNetIds(setOf("0", "2", "bad", "-2")),
        )
    }
}
