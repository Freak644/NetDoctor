package org.netdoctor.mobile

import org.junit.Assert.*
import org.junit.Test

class ReadingTest {
    private val local = Reading(
        time = 1234L, transport = "Wi-Fi", validated = false, portal = false,
        vpn = false, metered = false, servers = 2, route = true, privateDns = null
    )
    private val success = local.copy(attempted = true, dnsMs = 2L, tcpMs = 10L, http = 200)

    @Test fun localChecksAvoidFalseSuccess() {
        assertEquals("Unverified", local.title)
        assertEquals("Connected", local.copy(validated = true).title)
        assertEquals("No connection", local.copy(transport = "Disconnected").title)
        assertEquals("Sign-in needed", success.copy(portal = true).title)
    }

    @Test fun distinguishFailures() {
        assertEquals("Lookup failed", local.copy(attempted = true).title)
        assertEquals("TCP failed", success.copy(tcpMs = null).title)
        assertEquals("HTTPS failed", success.copy(http = null).title)
        assertEquals("Site responded", success.copy(http = 503).title)
        assertEquals("Connected", success.title)
    }

    @Test fun shareContainsOnlyDiagnosticFields() {
        val report = success.report()
        assertEquals(setOf("schema", "platform", "transport", "vpn", "validated",
            "metered", "captive_portal_hint", "private_dns", "dns_servers",
            "default_route", "attempted", "dns_ms", "tcp_ms", "https_status"),
            report.keys().asSequence().toSet())
        assertTrue(local.report().isNull("tcp_ms"))
        assertTrue(report.isNull("private_dns"))
        assertEquals(10L, report.getLong("tcp_ms"))
    }

    @Test fun historyIsMinimal() {
        assertEquals(setOf("transport", "title", "time", "tcp"),
            local.history().keys().asSequence().toSet())
        assertEquals(1234L, local.history().getLong("time"))
        assertTrue(local.history().isNull("tcp"))
    }
}
