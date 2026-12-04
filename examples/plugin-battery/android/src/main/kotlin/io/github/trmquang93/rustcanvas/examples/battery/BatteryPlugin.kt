package io.github.trmquang93.rustcanvas.examples.battery

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import io.github.trmquang93.rustcanvas.plugin.RustCanvasCall
import io.github.trmquang93.rustcanvas.plugin.RustCanvasEnv
import io.github.trmquang93.rustcanvas.plugin.RustCanvasPlugin

/**
 * Kotlin half of the `battery` plugin. `ns` and `api` equal the Rust half's (`rustcanvas-plugin.toml`); ops and json are
 * defined by `src/lib.rs`:
 *
 * - `level` replies `{percent, charging, source}`.
 * - `changed` (event, no call needed) is sent when the level or the charging state changes.
 */
class BatteryPlugin : RustCanvasPlugin {
    override val ns = "battery"
    override val api = 1
    private lateinit var env: RustCanvasEnv
    private var last: Map<String, Any?>? = null
    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val now = reading(intent)
            if (now != last) {
                last = now
                env.ctx.emit("changed", now)
            }
        }
    }

    override fun start(env: RustCanvasEnv) {
        this.env = env
        val filter = IntentFilter(Intent.ACTION_BATTERY_CHANGED)
        // A system broadcast: the sticky intent also gives the current value right away.
        val sticky = if (Build.VERSION.SDK_INT >= 33) {
            env.activity.registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            env.activity.registerReceiver(receiver, filter)
        }
        if (sticky != null) last = reading(sticky)
    }

    override fun call(call: RustCanvasCall) {
        when (call.op) {
            "level" -> {
                val intent = env.activity.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
                env.ctx.reply(call.token, if (intent != null) reading(intent) else mapOf("percent" to null, "charging" to false, "source" to "android"))
            }
            else -> env.ctx.fail(call.token, "unknown op '${call.op}'")
        }
    }

    override fun stop() {
        env.activity.unregisterReceiver(receiver)
    }

    private fun reading(i: Intent): Map<String, Any?> {
        val level = i.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val scale = i.getIntExtra(BatteryManager.EXTRA_SCALE, 100)
        val status = i.getIntExtra(BatteryManager.EXTRA_STATUS, -1)
        val percent = if (level < 0 || scale <= 0) null else Math.round(level * 100f / scale)
        val charging = status == BatteryManager.BATTERY_STATUS_CHARGING || status == BatteryManager.BATTERY_STATUS_FULL
        return mapOf("percent" to percent, "charging" to charging, "source" to "android")
    }
}
