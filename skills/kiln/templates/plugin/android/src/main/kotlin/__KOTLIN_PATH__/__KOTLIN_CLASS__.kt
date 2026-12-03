package __KOTLIN_PKG__

import dev.kiln.plugin.KilnCall
import dev.kiln.plugin.KilnEnv
import dev.kiln.plugin.KilnPlugin

/** Kotlin half of the `__NS__` plugin. `ns` and `api` equal the Rust half's (`kiln-plugin.toml`). Ops and json: `src/lib.rs`. */
class __KOTLIN_CLASS__ : KilnPlugin {
    override val ns = "__NS__"
    override val api = 1
    private lateinit var env: KilnEnv

    /** Runs once on the main thread before the first call. Keep `env.ctx` to answer calls and to emit events. */
    override fun start(env: KilnEnv) { this.env = env }

    /** Runs on the main thread. Answer with `ctx.reply` / `ctx.fail` when `call.token != 0L`. */
    override fun call(call: KilnCall) {
        when (call.op) {
            "ping" -> env.ctx.reply(call.token, mapOf("text" to call.args.optString("text"), "platform" to "android"))
            else -> env.ctx.fail(call.token, "unknown op '${call.op}'")
        }
    }
}
