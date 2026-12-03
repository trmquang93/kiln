package dev.kiln.plugin

import android.app.Activity
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.util.Log

/**
 * Moves the plugin channel between the app's Rust `UiApp` and the linked native halves: registers them at
 * startup, runs the calls Rust queued, hands events back in batches. The host view adds about five lines:
 *
 *     val plugins = remember { KilnPluginHost(activity, kilnApp(app), kilnPlugins, omit) }  // before the first scene()
 *     plugins.onWake = { frame++ }                                                          // events arrived: repaint
 *     plugins.pump(status.calls)                                                            // after app.status()
 */
class KilnPluginHost(
    private val activity: Activity,
    private val app: KilnPluginApp,
    plugins: List<KilnPlugin>,
    /** Namespaces to leave out, to see the error screen (`adb shell am start ... --es kilnOmit clipboard`). */
    omit: String? = null,
) {
    private val main = Handler(Looper.getMainLooper())
    private val lock = Any()
    private var outgoing = ArrayList<KilnEvent>()
    private var flushScheduled = false
    private val linked: Map<String, KilnPlugin>
    private val contexts = HashMap<String, KilnContext>()

    /** Called on the main thread after events were delivered: the host repaints. */
    @Volatile var onWake: () -> Unit = {}

    /** What `register_native` said is wrong (also in the log). The error screen itself is drawn by Rust. */
    val problems: List<String>

    /** How many times `take_calls` was called (a call into Rust). Idle frames must not change it. */
    var takes = 0
        private set

    init {
        val skip = omit?.split(',')?.map { it.trim() }.orEmpty()
        val list = plugins.filter { it.ns !in skip }
        linked = list.associateBy { it.ns }
        problems = app.register(list.map { KilnNativeDecl(it.ns, it.api) })
        for (p in problems) Log.e(TAG, "plugin problem: $p")
        for (p in list) {
            val ctx = KilnContext(p.ns, ::enqueue)
            contexts[p.ns] = ctx
            p.start(KilnEnv(activity, ctx))
        }
    }

    /** Runs the calls Rust queued. Pass `status.calls`: with zero it does nothing, not even a call into Rust. Main thread. */
    fun pump(calls: UInt) {
        if (calls == 0u) return
        val batch = app.takeCalls()
        takes++
        Log.i(TAG, "take_calls n=${batch.size}")
        for (c in batch) {
            Log.i(TAG, "call ${c.ns}.${c.op} token=${c.token}")
            val p = linked[c.ns]
            if (p != null) p.call(c)
            // Rust only queues calls for registered plugins, so this is a host bug: fail it rather than leave it pending.
            else if (c.token != 0L) KilnContext(c.ns, ::enqueue).fail(c.token, "no native half for '${c.ns}'")
        }
    }

    /** A deep link the app was opened with (the activity's intent data): the `lifecycle` plugin's `Url` event. */
    fun deepLink(uri: Uri) {
        contexts["lifecycle"]?.emit("Url", mapOf("url" to uri.toString()))
    }

    fun stop() {
        for (p in linked.values) p.stop()
    }

    private fun enqueue(ev: KilnEvent) {
        val schedule: Boolean
        synchronized(lock) {
            outgoing.add(ev)
            schedule = !flushScheduled
            flushScheduled = true
        }
        if (schedule) main.post(::flush)
    }

    /** One `deliver` for everything that arrived since the last flush. */
    private fun flush() {
        val batch: List<KilnEvent>
        synchronized(lock) {
            batch = outgoing
            outgoing = ArrayList()
            flushScheduled = false
        }
        if (batch.isEmpty()) return
        Log.i(TAG, "deliver n=${batch.size}")
        app.deliver(batch)
        onWake()
    }

    private companion object {
        const val TAG = "kiln.plugin"
    }
}
