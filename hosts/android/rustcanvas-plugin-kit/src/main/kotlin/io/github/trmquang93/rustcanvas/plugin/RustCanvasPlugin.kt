package io.github.trmquang93.rustcanvas.plugin

import org.json.JSONObject

/** A plugin call, Rust to native. [token] is non-zero when Rust waits for [RustCanvasContext.reply] / [RustCanvasContext.fail]. */
class RustCanvasCall(val ns: String, val op: String, val token: Long, val json: String, val bytes: ByteArray) {
    /** The arguments (empty if they are not a JSON object). */
    val args: JSONObject get() = try { JSONObject(json) } catch (e: Exception) { JSONObject() }
}

/** A plugin event, native to Rust. */
class RustCanvasEvent(val ns: String, val name: String, val json: String, val bytes: ByteArray)

/** A native half this app links: namespace and wire version (Rust compares them at startup). */
class RustCanvasNativeDecl(val ns: String, val api: Int)

/** What the generated `RustCanvasPlugins.kt` makes of the app's UniFFI `UiApp`, so this module never needs the app's generated types. */
interface RustCanvasPluginApp {
    fun register(halves: List<RustCanvasNativeDecl>): List<String>
    fun takeCalls(): List<RustCanvasCall>
    fun deliver(events: List<RustCanvasEvent>)
}

/** How a plugin talks back to Rust. Any thread may use it; events are batched into one `deliver` per burst. */
class RustCanvasContext internal constructor(val ns: String, private val send: (RustCanvasEvent) -> Unit) {
    /** An event the platform reports on its own (battery level changed, app went to background). */
    fun emit(name: String, json: Map<String, Any?> = emptyMap(), bytes: ByteArray = ByteArray(0)) {
        send(RustCanvasEvent(ns, name, JSONObject(json).toString(), bytes))
    }

    /** Answers a call that had a token. The fields are sent with the token (`{"token": N, ...}`). */
    fun reply(token: Long, json: Map<String, Any?> = emptyMap()) {
        if (token == 0L) return
        val o = JSONObject()
        for ((k, v) in json) o.put(k, v ?: JSONObject.NULL)
        o.put("token", token)
        send(RustCanvasEvent(ns, "reply", o.toString(), ByteArray(0)))
    }

    /** Fails a call that had a token. */
    fun fail(token: Long, error: String) {
        if (token == 0L) return
        send(RustCanvasEvent(ns, "fail", JSONObject().put("token", token).put("error", error).toString(), ByteArray(0)))
    }
}

/** What a plugin gets at [RustCanvasPlugin.start]: the window it lives in and its channel to Rust. */
class RustCanvasEnv(val activity: android.app.Activity, val ctx: RustCanvasContext)

/** One plugin's native half. Same [ns] and [api] as its Rust half. */
interface RustCanvasPlugin {
    val ns: String
    val api: Int get() = 1

    /** Runs once, on the main thread, before the first call. Keep [RustCanvasEnv.ctx] to answer and to emit. */
    fun start(env: RustCanvasEnv) {}

    /** Runs on the main thread. Answer with `ctx.reply` / `ctx.fail` when `call.token != 0L`. */
    fun call(call: RustCanvasCall)

    fun stop() {}
}
