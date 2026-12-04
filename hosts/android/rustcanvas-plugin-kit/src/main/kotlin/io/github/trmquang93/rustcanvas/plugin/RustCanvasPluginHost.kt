package io.github.trmquang93.rustcanvas.plugin

import android.app.Activity
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.util.Log

/**
 * Moves the plugin channel between the app's Rust `UiApp` and the linked native halves: registers them at
 * startup, runs the calls Rust queued, hands events back in batches. The host view adds about five lines:
 *
 *     val plugins = remember { RustCanvasPluginHost(activity, rustCanvasApp(app), rustCanvasPlugins, omit) }  // before the first scene()
 *     plugins.onWake = { frame++ }                                                          // events arrived: repaint
 *     plugins.pump(status.calls)                                                            // after app.status()
 */
class RustCanvasPluginHost(
    private val activity: Activity,
    private val app: RustCanvasPluginApp,
    plugins: List<RustCanvasPlugin>,
    /** Namespaces to leave out, to see the error screen (`adb shell am start ... --es rustCanvasOmit clipboard`). */
    omit: String? = null,
) {
    private val main = Handler(Looper.getMainLooper())
    private val lock = Any()
    private var outgoing = ArrayList<RustCanvasEvent>()
    private var flushScheduled = false
    private val linked: Map<String, RustCanvasPlugin>
    internal val contexts = HashMap<String, RustCanvasContext>()
    /** The live widgets by slot id (`Widgets.kt`). */
    private val widgets = HashMap<String, RustCanvasWidget>()

    /** The platform views of the widget plugins, above the canvas: [mountNative] it once, [place] it every frame. */
    val native = RustCanvasNativeLayer(activity).also { layer -> layer.widgetFor = { widgets[it] } }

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
        problems = app.register(list.map { RustCanvasNativeDecl(it.ns, it.api) })
        for (p in problems) Log.e(TAG, "plugin problem: $p")
        for (p in list) {
            val ctx = RustCanvasContext(p.ns, ::enqueue)
            contexts[p.ns] = ctx
            p.start(RustCanvasEnv(activity, ctx))
        }
    }

    /** Adds the widget layer over the activity's content (call after `setContent`). */
    fun mountNative() {
        if (native.parent == null) {
            activity.addContentView(native, android.view.ViewGroup.LayoutParams(android.view.ViewGroup.LayoutParams.MATCH_PARENT, android.view.ViewGroup.LayoutParams.MATCH_PARENT))
        }
    }

    /** Puts the platform views of the widget plugins at this frame's slots (main thread, no call into Rust). */
    fun place(slots: List<RustCanvasSlot>, density: Float) = native.place(slots, density)

    /** Runs the calls Rust queued. Pass `status.calls`: with zero it does nothing, not even a call into Rust. Main thread. */
    fun pump(calls: UInt) {
        if (calls == 0u) return
        val batch = app.takeCalls()
        takes++
        Log.i(TAG, "take_calls n=${batch.size}")
        for (c in batch) {
            Log.i(TAG, "call ${c.ns}.${c.op} token=${c.token}")
            val p = linked[c.ns]
            if (p != null && p is RustCanvasWidgetProvider && c.op.startsWith("native.")) handleNative(c, p)
            else if (p != null) p.call(c)
            // Rust only queues calls for registered plugins, so this is a host bug: fail it rather than leave it pending.
            else if (c.token != 0L) RustCanvasContext(c.ns, ::enqueue).fail(c.token, "no native half for '${c.ns}'")
        }
    }

    /** A deep link the app was opened with (the activity's intent data): the `lifecycle` plugin's `Url` event. */
    fun deepLink(uri: Uri) {
        contexts["lifecycle"]?.emit("Url", mapOf("url" to uri.toString()))
    }

    fun stop() {
        for (w in widgets.values) w.destroy()
        widgets.clear()
        (native.parent as? android.view.ViewGroup)?.removeView(native)
        for (p in linked.values) p.stop()
    }

    /** `native.props` / `native.cmd` / `native.destroy` for a widget plugin (main thread). */
    private fun handleNative(c: RustCanvasCall, provider: RustCanvasWidgetProvider) {
        val args = c.args
        val id = args.optString("id")
        val ctx = contexts[c.ns]
        if (id.isEmpty() || ctx == null) return
        when (c.op) {
            "native.props" -> {
                val props = args.optJSONObject("props") ?: org.json.JSONObject()
                val existing = widgets[id]
                if (existing != null) return existing.update(props)
                val kind = args.optString("kind")
                val emit: RustCanvasWidgetEmit = { event, data ->
                    ctx.emit("native.event", mapOf("id" to id, "event" to event, "data" to (data ?: org.json.JSONObject.NULL)))
                }
                val w = try { provider.makeWidget(activity, kind, id, emit) } catch (e: Exception) { Log.e(TAG, "widget $id: $e"); null }
                if (w == null) {
                    ctx.emit("native.error", mapOf("id" to id, "event" to "error", "error" to "no view kind '$kind' in '${c.ns}'"))
                    return
                }
                widgets[id] = w
                w.update(props)
            }
            "native.cmd" -> widgets[id]?.command(args.optString("name"), args)
            "native.destroy" -> widgets.remove(id)?.let { it.destroy(); native.remove(id) }
            else -> ctx.fail(c.token, "unknown op '${c.op}'")
        }
    }

    private fun enqueue(ev: RustCanvasEvent) {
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
        val batch: List<RustCanvasEvent>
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
        const val TAG = "rustcanvas.plugin"
    }
}
