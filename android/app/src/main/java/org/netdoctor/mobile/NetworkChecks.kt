package org.netdoctor.mobile

import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities as Cap
import android.os.Build
import android.os.SystemClock
import org.json.JSONObject
import java.net.InetSocketAddress
import java.net.URL
import javax.net.ssl.HttpsURLConnection

// We keep identifiers out of the model, so they cannot reach history or the share sheet.
data class Reading(
    val time: Long = System.currentTimeMillis(),
    val transport: String,
    val validated: Boolean,
    val portal: Boolean,
    val vpn: Boolean,
    val metered: Boolean,
    val servers: Int?,
    val route: Boolean?,
    val privateDns: Boolean?,
    val attempted: Boolean = false,
    val dnsMs: Long? = null,
    val tcpMs: Long? = null,
    val http: Int? = null
) {
    val title: String get() = when {
        transport == "Disconnected" -> "No connection"
        portal -> "Sign-in needed"
        attempted && dnsMs == null -> "Lookup failed"
        attempted && http == null -> "HTTPS failed"
        attempted && tcpMs == null -> "TCP failed"
        attempted && http !in 200..399 -> "Site responded"
        validated || http != null -> "Connected"
        else -> "Unverified"
    }
    val advice: String get() = when {
        transport == "Disconnected" -> "Connect to Wi-Fi or turn on mobile data, then check again."
        portal -> "Open network settings and sign in to this network."
        attempted && dnsMs == null -> "Android could not resolve example.com. Check Private DNS and VPN settings."
        attempted && http == null -> "Check the device clock, proxy and sign-in page. The test site may also be unavailable."
        attempted && tcpMs == null -> "HTTPS responded but direct TCP did not. Check proxy and routing policies."
        attempted && http !in 200..399 -> "The HTTPS server returned HTTP $http. Other sites may still work."
        attempted -> "DNS, TCP and HTTPS responded on this network."
        validated -> "Android validated this network. No test traffic was sent by NetDoctor."
        else -> "Android has not confirmed internet access. Run a site test to check this connection."
    }
    fun report() = JSONObject().apply {
        put("schema", 2)
        put("platform", "android")
        put("transport", transport)
        put("vpn", vpn)
        put("validated", validated)
        put("metered", metered)
        put("captive_portal_hint", portal)
        put("private_dns", privateDns ?: JSONObject.NULL)
        put("dns_servers", servers ?: JSONObject.NULL)
        put("default_route", route ?: JSONObject.NULL)
        put("attempted", attempted)
        put("dns_ms", dnsMs ?: JSONObject.NULL)
        put("tcp_ms", tcpMs ?: JSONObject.NULL)
        put("https_status", http ?: JSONObject.NULL)
    }
    fun history() = JSONObject().put("time",time).put("title",title)
        .put("transport",transport).put("tcp",tcpMs ?: JSONObject.NULL)
}

class NetworkChecks(private val manager: ConnectivityManager) {
    fun snapshot(net: Network?): Reading {
        val c = net?.let(manager::getNetworkCapabilities)
        val link = net?.let(manager::getLinkProperties)
        fun has(kind: Int) = c?.hasTransport(kind) == true
        val transport = when {
            net == null -> "Disconnected"
            has(Cap.TRANSPORT_VPN) -> "VPN"
            has(Cap.TRANSPORT_WIFI) -> "Wi-Fi"
            has(Cap.TRANSPORT_CELLULAR) -> "Mobile data"
            has(Cap.TRANSPORT_ETHERNET) -> "Ethernet"
            else -> "Other"
        }
        return Reading(
            transport = transport, validated = c?.hasCapability(Cap.NET_CAPABILITY_VALIDATED) == true,
            portal = c?.hasCapability(Cap.NET_CAPABILITY_CAPTIVE_PORTAL) == true,
            vpn = has(Cap.TRANSPORT_VPN), metered = manager.isActiveNetworkMetered,
            servers = link?.dnsServers?.size, route = link?.routes?.any { it.isDefaultRoute },
            privateDns = if (Build.VERSION.SDK_INT >= 28) link?.isPrivateDnsActive else null
        )
    }

    fun probe(net: Network, start: Reading): Reading {
        val host = "example.com"
        val begin = SystemClock.elapsedRealtime()
        val attempt = start.copy(attempted = true)
        val addresses = runCatching { net.getAllByName(host) }.getOrNull()
        if (addresses.isNullOrEmpty()) return attempt
        val lookup = SystemClock.elapsedRealtime() - begin
        var tcp: Long? = null
        for (ip in addresses.take(2)) {
            if (manager.activeNetwork != net || Thread.currentThread().isInterrupted) break
            try {
                net.socketFactory.createSocket().use {
                    val t = SystemClock.elapsedRealtime()
                    it.connect(InetSocketAddress(ip, 443), 2500)
                    tcp = SystemClock.elapsedRealtime() - t
                }
                break
            } catch (_: java.io.IOException) { /* try the next address */ }
        }
        val code = if (manager.activeNetwork != net || Thread.currentThread().isInterrupted) null else runCatching {
            val request = net.openConnection(URL("https://$host/")) as HttpsURLConnection
            try {
                request.connectTimeout = 3500
                request.readTimeout = 3500
                request.instanceFollowRedirects = false
                request.requestMethod = "HEAD"
                request.useCaches = false
                request.responseCode.takeIf { it in 100..599 }
            } finally { request.disconnect() }
        }.getOrNull()
        return attempt.copy(dnsMs = lookup, tcpMs = tcp, http = code)
    }
}
