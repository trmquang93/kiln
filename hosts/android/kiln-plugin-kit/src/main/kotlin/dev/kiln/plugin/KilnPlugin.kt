package dev.kiln.plugin

import org.json.JSONObject

/** A plugin call, Rust to native. [token] is non-zero when Rust waits for [KilnContext.reply] / [KilnContext.fail]. */
class KilnCall(val ns: String, val op: String, val token: Long, val json: String, val bytes: ByteArray) {
    /** The arguments (empty if they are not a JSON object). */
    val args: JSONObject get() = try { JSONObject(json) } catch (e: Exception) { JSONObject() }
}

/** A plugin event, native to Rust. */
class KilnEvent(val ns: String, val name: String, val json: String, val bytes: ByteArray)

/** A native half this app links: namespace and wire version (Rust compares them at startup). */
class KilnNativeDecl(val ns: String, val api: Int)

/** What the generated `KilnPlugins.kt` makes of the app's UniFFI `UiApp`, so this module never needs the app's generated types. */
interface KilnPluginApp {
    fun register(halves: List<KilnNativeDecl>): List<String>
    fun takeCalls(): List<KilnCall>
    fun deliver(events: List<KilnEvent>)
}

/** How a plugin talks back to Rust. Any thread may use it; events are batched into one `deliver` per burst. */
class KilnContext internal constructor(val ns: String, private val send: (KilnEvent) -> Unit) {
    /** An event the platform reports on its own (battery level changed, app went to background). */
    fun emit(name: String, json: Map<String, Any?> = emptyMap(), bytes: ByteArray = ByteArray(0)) {
        send(KilnEvent(ns, name, JSONObject(json).toString(), bytes))
    }

    /** Answers a call that had a token. The fields are sent with the token (`{"token": N, ...}`). */
    fun reply(token: Long, json: Map<String, Any?> = emptyMap()) {
        if (token == 0L) return
        val o = JSONObject()
        for ((k, v) in json) o.put(k, v ?: JSONObject.NULL)
        o.put("token", token)
        send(KilnEvent(ns, "reply", o.toString(), ByteArray(0)))
    }

    /** Fails a call that had a token. */
    fun fail(token: Long, error: String) {
        if (token == 0L) return
        send(KilnEvent(ns, "fail", JSONObject().put("token", token).put("error", error).toString(), ByteArray(0)))
    }
}

/** What a plugin gets at [KilnPlugin.start]: the window it lives in and its channel to Rust. */
class KilnEnv(val activity: android.app.Activity, val ctx: KilnContext)

/** One plugin's native half. Same [ns] and [api] as its Rust half. */
interface KilnPlugin {
    val ns: String
    val api: Int get() = 1

    /** Runs once, on the main thread, before the first call. Keep [KilnEnv.ctx] to answer and to emit. */
    fun start(env: KilnEnv) {}

    /** Runs on the main thread. Answer with `ctx.reply` / `ctx.fail` when `call.token != 0L`. */
    fun call(call: KilnCall)

    fun stop() {}
}
