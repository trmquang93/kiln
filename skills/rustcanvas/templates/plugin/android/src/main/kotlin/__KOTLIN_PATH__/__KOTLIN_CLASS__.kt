package __KOTLIN_PKG__

import io.github.trmquang93.rustcanvas.plugin.RustCanvasCall
import io.github.trmquang93.rustcanvas.plugin.RustCanvasEnv
import io.github.trmquang93.rustcanvas.plugin.RustCanvasPlugin

/** Kotlin half of the `__NS__` plugin. `ns` and `api` equal the Rust half's (`rustcanvas-plugin.toml`). Ops and json: `src/lib.rs`. */
class __KOTLIN_CLASS__ : RustCanvasPlugin {
    override val ns = "__NS__"
    override val api = 1
    private lateinit var env: RustCanvasEnv

    /** Runs once on the main thread before the first call. Keep `env.ctx` to answer calls and to emit events. */
    override fun start(env: RustCanvasEnv) { this.env = env }

    /** Runs on the main thread. Answer with `ctx.reply` / `ctx.fail` when `call.token != 0L`. */
    override fun call(call: RustCanvasCall) {
        when (call.op) {
            "ping" -> env.ctx.reply(call.token, mapOf("text" to call.args.optString("text"), "platform" to "android"))
            else -> env.ctx.fail(call.token, "unknown op '${call.op}'")
        }
    }
}
