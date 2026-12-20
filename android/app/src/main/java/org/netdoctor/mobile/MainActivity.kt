package org.netdoctor.mobile

import android.app.Activity
import android.os.Bundle
import android.content.Intent
import android.graphics.Color
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.provider.Settings
import android.widget.*
import android.view.View
import java.net.URL
import java.net.InetSocketAddress
import javax.net.ssl.HttpsURLConnection
import java.util.concurrent.Executors
import org.json.JSONObject

class MainActivity : Activity() {
    private val worker = Executors.newSingleThreadExecutor()
    private lateinit var result: TextView
    private lateinit var scan: Button
    private lateinit var online: Switch
    private var report = JSONObject()
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(24,24,24,24); setBackgroundColor(Color.rgb(11,16,24)) }
        root.setOnApplyWindowInsetsListener { v, i ->
            @Suppress("DEPRECATION")
            v.setPadding(24 + i.systemWindowInsetLeft,24 + i.systemWindowInsetTop,24 + i.systemWindowInsetRight,24 + i.systemWindowInsetBottom)
            i
        }
        fun label(s: String, size: Float) = TextView(this).apply { text=s; textSize=size; setTextColor(Color.WHITE) }
        root.addView(label("NetDoctor  /  Android",26f))
        root.addView(label("Local-first network diagnostics · v0.8.0",14f))
        online = Switch(this).apply { text="Allow external probes (example.com)"; isChecked=false }
        root.addView(online)
        scan = Button(this).apply { text="Run diagnostics"; setOnClickListener { diagnose() } }; root.addView(scan)
        root.addView(Button(this).apply { text="Open network settings"; setOnClickListener { startActivity(Intent(Settings.ACTION_WIRELESS_SETTINGS)) } })
        root.addView(Button(this).apply { text="Share redacted JSON"; setOnClickListener { if(report.length()==0) return@setOnClickListener; startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).apply { type="text/plain"; putExtra(Intent.EXTRA_TEXT,report.toString(2)) },"Share diagnostic report")) } })
        result = label("Ready. External probes are disabled.",16f)
        root.addView(ScrollView(this).apply { addView(result) }, LinearLayout.LayoutParams(-1,0,1f))
        setContentView(root)
        diagnose()
    }
    private fun diagnose() {
        scan.isEnabled=false; online.isEnabled=false
        val active = online.isChecked
        result.text="Checking network…"
        worker.execute {
            val data = try { collect(active) } catch(e: Exception) { JSONObject().put("error",e.javaClass.simpleName) }
            runOnUiThread { if(!isDestroyed) { report=data; result.text=data.toString(2); scan.isEnabled=true; online.isEnabled=true } }
        }
    }
    private fun collect(active: Boolean): JSONObject {
        val cm = getSystemService(ConnectivityManager::class.java)
        val net = cm.activeNetwork
        val cap = net?.let { cm.getNetworkCapabilities(it) }
        val link = net?.let { cm.getLinkProperties(it) }
        val out = JSONObject().put("schema",1).put("platform","android").put("external_probes",active)
            .put("connected",net!=null).put("validated",cap?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)==true)
            .put("captive_portal_hint",cap?.hasCapability(NetworkCapabilities.NET_CAPABILITY_CAPTIVE_PORTAL)==true)
            .put("wifi",cap?.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)==true)
            .put("cellular",cap?.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR)==true)
            .put("vpn",cap?.hasTransport(NetworkCapabilities.TRANSPORT_VPN)==true)
            .put("metered",cm.isActiveNetworkMetered)
            .put("dns_server_count",link?.dnsServers?.size ?: 0)
            .put("default_route",link?.routes?.any { it.isDefaultRoute }==true)
            .put("private_dns",if(android.os.Build.VERSION.SDK_INT>=28) link?.isPrivateDnsActive==true else JSONObject.NULL)
        if(!active || net==null) return out.put("probe_status","skipped")
        // Use the selected Android network, including VPN if it is the active network.
        val addresses = try { net.getAllByName("example.com").also { out.put("dns","ok") } } catch(e: Exception) { out.put("dns",e.javaClass.simpleName); emptyArray<java.net.InetAddress>() }
        if(addresses.isNotEmpty()) {
            try { net.socketFactory.createSocket().use { s -> val start=System.nanoTime(); s.connect(InetSocketAddress(addresses[0],443),4000); out.put("tcp_connect_ms",(System.nanoTime()-start)/1_000_000); out.put("tcp","ok") } } catch(e: Exception) { out.put("tcp",e.javaClass.simpleName) }
        }
        try {
            val c = net.openConnection(URL("https://example.com/")) as HttpsURLConnection
            try { c.connectTimeout=4000; c.readTimeout=4000; c.instanceFollowRedirects=false; c.requestMethod="HEAD"; out.put("https_status",c.responseCode) } finally { c.disconnect() }
        } catch(e: Exception) { out.put("https",e.javaClass.simpleName) }
        return out
    }
    override fun onDestroy() { worker.shutdownNow(); super.onDestroy() }
}
