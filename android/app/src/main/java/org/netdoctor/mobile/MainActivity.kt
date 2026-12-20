package org.netdoctor.mobile

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.widget.*
import java.util.concurrent.Executors
import java.util.concurrent.Future
import java.text.DateFormat
import java.util.Date
import org.json.JSONArray

class MainActivity : Activity() {
    private val manager by lazy { requireNotNull(getSystemService(ConnectivityManager::class.java)) }
    private val checks by lazy { NetworkChecks(manager) }
    private val prefs by lazy { getSharedPreferences("settings", MODE_PRIVATE) }
    private val ui = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadExecutor()
    private lateinit var body:LinearLayout
    private lateinit var nav:LinearLayout
    private lateinit var scroll:ScrollView
    private var page = 0
    private var external = false
    private var repeat = false
    private var visible = false
    private var registered = false
    private var running = false
    private var generation = 0
    private var task:Future<*>? = null
    private var current:Network? = null
    private lateinit var reading:Reading
    private var note = ""
    private val trend = mutableListOf<Long?>()
    private val scheduled = Runnable { if(visible && repeat && external) test() }
    private val deadline = Runnable {
        invalidateTest()
        note = "Test timed out. Check the connection and try again."
        draw()
    }
    private val observer = object:ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network:Network) = refresh()
        override fun onLost(network:Network) = refresh()
        override fun onCapabilitiesChanged(network:Network, caps:NetworkCapabilities) = refresh()
    }

    override fun onCreate(state:Bundle?) {
        super.onCreate(state)
        val frame = stack().apply { setBackgroundColor(ink) }
        frame.setOnApplyWindowInsetsListener { v,i ->
            @Suppress("DEPRECATION")
            v.setPadding(i.systemWindowInsetLeft,i.systemWindowInsetTop,i.systemWindowInsetRight,i.systemWindowInsetBottom)
            i
        }
        val top = stack(true)
        top.setPadding(dp(20),dp(16),dp(20),dp(6))
        top.insert(label("NetDoctor",23,paper,true),weight=1f)
        top.insert(label("01  /  MOBILE",11,mint,true))
        frame.insert(top)
        body = stack()
        body.setPadding(dp(18),0,dp(18),dp(24))
        scroll = ScrollView(this).apply { addView(body) }
        frame.addView(scroll,LinearLayout.LayoutParams(-1,0,1f))
        nav = stack(true)
        nav.setPadding(dp(10),dp(8),dp(10),dp(10))
        frame.insert(nav)
        setContentView(frame)
    }

    override fun onStart() {
        super.onStart()
        visible = true
        if (current != manager.activeNetwork) trend.clear()
        current = manager.activeNetwork
        reading = checks.snapshot(current)
        registered = runCatching { manager.registerDefaultNetworkCallback(observer,ui) }.isSuccess
        draw()
    }
    override fun onStop() {
        visible = false
        if(registered) runCatching { manager.unregisterNetworkCallback(observer) }
        registered = false
        invalidateTest()
        external = false
        note = ""
        super.onStop()
    }
    override fun onDestroy() {
        worker.shutdownNow()
        super.onDestroy()
    }
    private fun invalidateTest() {
        generation++
        task?.cancel(true)
        task = null
        running = false
        repeat = false
        ui.removeCallbacks(scheduled)
        ui.removeCallbacks(deadline)
    }
    private fun refresh() {
        if(!visible) return
        val next = manager.activeNetwork
        val fresh = checks.snapshot(next)
        if(next != current) {
            current = next
            invalidateTest()
            external = false
            trend.clear()
            reading = fresh
            note = "Network changed. Site tests are paused."
            draw()
        } else if(fresh != reading.copy(time=fresh.time,attempted=false,dnsMs=null,tcpMs=null,http=null)) {
            reading = fresh
            draw()
        }
    }
    private fun test() {
        if(running || !visible) return
        ui.removeCallbacks(scheduled)
        refresh()
        val net = current
        val local = checks.snapshot(net)
        if(!external || net == null) {
            finishTest(local)
            return
        }
        val id = ++generation
        running = true
        note = ""
        reading = local
        draw()
        ui.postDelayed(deadline,16000)
        task = worker.submit {
            val outcome = runCatching { checks.probe(net,local) }
            ui.post {
                if(visible && generation == id) {
                    ui.removeCallbacks(deadline)
                    running = false
                    if(manager.activeNetwork != net) refresh()
                    else outcome.fold(::finishTest) {
                        repeat = false
                        note = "Test interrupted. Check network permissions and retry."
                        draw()
                    }
                }
            }
        }
    }
    private fun history() = runCatching { JSONArray(prefs.getString("rows","[]") ?: "[]") }.getOrDefault(JSONArray())
    private fun finishTest(value:Reading) {
        reading = value
        if(value.attempted) {
            trend.add(value.tcpMs)
            if(trend.size>30) trend.removeAt(0)
        }
        if(prefs.getBoolean("save",false)) {
            val rows = history()
            rows.put(value.history())
            while(rows.length()>50) rows.remove(0)
            prefs.edit().putString("rows",rows.toString()).apply()
        }
        note = "Checked at " + DateFormat.getTimeInstance().format(Date(value.time))
        if(repeat && external) ui.postDelayed(scheduled,15000)
        draw()
    }
    private fun draw() {
        body.removeAllViews()
        nav.removeAllViews()
        listOf("Overview","Tests","History").forEachIndexed { index,title ->
            nav.insert(action(title,page==index) {
                page=index
                scroll.scrollTo(0,0)
                draw()
            },weight=1f,left=4)
        }
        if(note.isNotEmpty()) body.insert(label(note,12,muted),10)
        when(page) {
            0 -> overview()
            1 -> results()
            else -> records()
        }
    }
    private fun toggle(text:String,value:Boolean,change:(Boolean)->Unit) {
        body.insert(Switch(this).apply {
            this.text = text
            isChecked = value
            isEnabled = !running
            minHeight = dp(50)
            setTextColor(paper)
            setOnCheckedChangeListener { _,on -> change(on) }
        },4)
    }
    private fun overview() {
        val r = reading
        val ok = r.title == "Connected"
        body.card {
            insert(label(r.transport.uppercase()+"   /   "+if(external)"SITE TEST" else "LOCAL",12,mint,true))
            insert(label(if(running)"Checking…" else r.title,30,if(ok || running) paper else amber,true),8)
            insert(label(if(running)"Checking example.com on this connection." else r.advice,15,muted),6)
            val strip = stack(true)
            listOf("DNS" to r.dnsMs?.let{"$it ms"},"TCP" to r.tcpMs?.let{"$it ms"},"HTTPS" to r.http?.toString()).forEach { (k,v) ->
                val tile = stack()
                tile.insert(label(k,11,muted,true))
                tile.insert(label(v ?: "—",18,paper,true),3)
                strip.insert(tile,weight=1f)
            }
            insert(strip,19)
        }
        body.insert(action(if(running)"Testing…" else if(external)"Run site test" else "Check this network",true){ test() }.apply { isEnabled = !running },15)
        toggle("Allow tests to example.com",external) {
            external = it
            if(!it) { invalidateTest(); reading=checks.snapshot(current); note="" }
            draw()
        }
        if(external) {
            body.insert(label("Uses DNS, direct TCP and HTTPS. Direct traffic may bypass an app proxy and use mobile data.",13,muted))
            toggle("Repeat every 15 seconds",repeat) {
                repeat = it
                if(it) test() else ui.removeCallbacks(scheduled)
            }
        }
        if(trend.isNotEmpty()) body.card {
            insert(label("TCP connection time",17,paper,true))
            insert(Trend(this@MainActivity,trend.toList()).apply { contentDescription="TCP samples in milliseconds: "+trend.joinToString() },12,height=88)
            insert(label("Latest ${trend.size} tests  ·  Peak ${trend.filterNotNull().maxOrNull() ?: "—"} ms",12,muted),8)
        }
        body.card {
            insert(label("Network details",17,paper,true))
            fact("Android validation",if(r.validated)"Validated" else "Unverified")
            fact("VPN transport",if(r.vpn)"Detected" else "Unconfirmed")
            fact("Metered",if(r.metered)"Yes" else "No")
            fact("DNS servers",r.servers?.toString() ?: "Unknown")
            fact("Private DNS",yesNo(r.privateDns))
            fact("Default route",yesNo(r.route))
        }
        body.insert(action("Open network settings") {
            runCatching { startActivity(Intent(Settings.ACTION_WIRELESS_SETTINGS)) }.onFailure {
                startActivity(Intent(Settings.ACTION_SETTINGS))
            }
        },12)
    }
    private fun yesNo(v:Boolean?) = when(v) { true->"Yes";false->"No";null->"Unknown" }
    private fun results() {
        val r = reading
        body.insert(label("Test results",25,paper,true),14)
        body.insert(label(if(running)"Test in progress" else r.advice,15,muted),8)
        val skip = if(r.attempted)"No result" else "Skipped"
        val tests = listOf(
            Triple("Sign-in page",if(r.portal)"Detected" else "No hint","Android reports whether this network requests a browser sign-in."),
            Triple("Name lookup",r.dnsMs?.let{"$it ms"} ?: skip,"Time for the Android resolver to return an address. A cached answer can be fast."),
            Triple("TCP connection",r.tcpMs?.let{"$it ms"} ?: skip,"Time to connect to port 443. This measures a TCP handshake, not ICMP ping."),
            Triple("HTTPS response",r.http?.let{"HTTP $it"} ?: skip,"A secure request to example.com with redirects disabled.")
        )
        for((name,status,description) in tests) body.card {
            fact(name,status,if(status=="No result") amber else mint)
            insert(label(description,14,muted),8)
        }
        body.insert(action("Share redacted report",true) {
            val intent = Intent(Intent.ACTION_SEND).apply {
                type = "text/plain"
                putExtra(Intent.EXTRA_TEXT,r.report().toString(2))
            }
            startActivity(Intent.createChooser(intent,"Share NetDoctor report"))
        }.apply{isEnabled=!running},16)
        body.insert(label("Includes network flags and timings. Excludes IP addresses, Wi-Fi names and device IDs.",13,muted),9)
    }
    private fun records() {
        body.insert(label("Local history",25,paper,true),16)
        toggle("Save checks on this phone",prefs.getBoolean("save",false)) {
            prefs.edit().putBoolean("save",it).apply()
        }
        body.insert(label("Keeps up to 50 results. Automatic local updates are never recorded.",14,muted))
        val rows=history()
        if(rows.length()==0) body.card { insert(label("No saved checks yet",17,paper,true)) }
        else body.insert(action("Clear saved checks") {
            AlertDialog.Builder(this).setTitle("Delete all saved checks?").setNegativeButton("Cancel",null)
                .setPositiveButton("Delete"){_,_-> prefs.edit().remove("rows").apply();draw() }.show()
        },14)
        for(i in rows.length()-1 downTo 0) {
            val row = rows.optJSONObject(i) ?: continue
            body.card {
                insert(label(DateFormat.getDateTimeInstance().format(Date(row.optLong("time"))),12,muted))
                fact(row.optString("transport"),row.optString("title"))
                if(!row.isNull("tcp")) fact("TCP",row.optString("tcp")+" ms",mint)
            }
        }
    }
}
