package dev.kiln.plugin

import android.app.Activity
import android.app.Application
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.view.HapticFeedbackConstants

/**
 * The native halves of the built-in plugins (`haptics`, `clipboard`, `a11y`, `open_url`, `share`, `lifecycle`).
 * Ops and json are defined by the Rust halves in `kiln/src/plugin.rs`.
 */
fun kilnBuiltins(): List<KilnPlugin> = listOf(HapticsPlugin(), ClipboardPlugin(), A11yPlugin(), OpenUrlPlugin(), SharePlugin(), LifecyclePlugin())

/** `play {kind}`: Selection, Light, Medium, Heavy, Success, Warning, Error. */
class HapticsPlugin : KilnPlugin {
    override val ns = "haptics"
    private lateinit var env: KilnEnv

    override fun start(env: KilnEnv) { this.env = env }

    override fun call(call: KilnCall) {
        val kind = call.args.optString("kind")
        val api30 = Build.VERSION.SDK_INT >= 30
        val constant = when (kind) {
            "Selection" -> if (Build.VERSION.SDK_INT >= 34) HapticFeedbackConstants.SEGMENT_TICK else HapticFeedbackConstants.CLOCK_TICK
            "Light" -> HapticFeedbackConstants.KEYBOARD_TAP
            "Medium" -> HapticFeedbackConstants.CONTEXT_CLICK
            "Heavy" -> HapticFeedbackConstants.LONG_PRESS
            "Success" -> if (api30) HapticFeedbackConstants.CONFIRM else HapticFeedbackConstants.CONTEXT_CLICK
            "Warning" -> if (api30) HapticFeedbackConstants.REJECT else HapticFeedbackConstants.LONG_PRESS
            "Error" -> if (api30) HapticFeedbackConstants.REJECT else HapticFeedbackConstants.LONG_PRESS
            else -> return env.ctx.fail(call.token, "unknown haptic kind")
        }
        env.activity.window.decorView.performHapticFeedback(constant)
    }
}

/** `copy {text}`, `paste` (reply `{text}`, null when empty). */
class ClipboardPlugin : KilnPlugin {
    override val ns = "clipboard"
    private lateinit var env: KilnEnv

    override fun start(env: KilnEnv) { this.env = env }

    override fun call(call: KilnCall) {
        val cm = env.activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        when (call.op) {
            "copy" -> cm.setPrimaryClip(ClipData.newPlainText("kiln", call.args.optString("text")))
            "paste" -> {
                val clip = cm.primaryClip
                val text = if (clip != null && clip.itemCount > 0) clip.getItemAt(0).coerceToText(env.activity)?.toString() else null
                env.ctx.reply(call.token, mapOf("text" to text))
            }
            else -> env.ctx.fail(call.token, "unknown op '${call.op}'")
        }
    }
}

/**
 * `announce {text, priority}`: TalkBack speaks it (`priority` is `polite` or `assertive`). Dropped when no
 * screen reader runs. Debug aid: `--ez kilnA11y true` treats it as on; every call is logged under tag `kiln.a11y`.
 */
class A11yPlugin : KilnPlugin {
    override val ns = "a11y"
    private lateinit var env: KilnEnv

    override fun start(env: KilnEnv) { this.env = env }

    @Suppress("DEPRECATION")
    override fun call(call: KilnCall) {
        if (call.op != "announce") return env.ctx.fail(call.token, "unknown op '${call.op}'")
        val text = call.args.optString("text")
        val priority = call.args.optString("priority", "polite")
        val am = env.activity.getSystemService(Context.ACCESSIBILITY_SERVICE) as android.view.accessibility.AccessibilityManager
        if (!am.isEnabled && !env.activity.intent.getBooleanExtra("kilnA11y", false)) {
            Log.i(TAG, "announce dropped (screen reader off) $priority: $text")
            return
        }
        Log.i(TAG, "announce $priority: $text")
        env.activity.window.decorView.announceForAccessibility(text)
    }

    private companion object { const val TAG = "kiln.a11y" }
}

/** `open {url}`. */
class OpenUrlPlugin : KilnPlugin {
    override val ns = "open_url"
    private lateinit var env: KilnEnv

    override fun start(env: KilnEnv) { this.env = env }

    override fun call(call: KilnCall) {
        val url = call.args.optString("url")
        if (call.op != "open" || url.isEmpty()) return env.ctx.fail(call.token, "bad open_url call")
        try {
            env.activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        } catch (e: Exception) {
            env.ctx.fail(call.token, "no app opens $url")
        }
    }
}

/** `share {text}`: the system share sheet. */
class SharePlugin : KilnPlugin {
    override val ns = "share"
    private lateinit var env: KilnEnv

    override fun start(env: KilnEnv) { this.env = env }

    override fun call(call: KilnCall) {
        if (call.op != "share") return env.ctx.fail(call.token, "unknown op '${call.op}'")
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, call.args.optString("text"))
        env.activity.startActivity(Intent.createChooser(send, null))
    }
}

/** Events `Foreground` and `Background` (and `Url`, sent by [KilnPluginHost.deepLink]). Nothing to call. */
class LifecyclePlugin : KilnPlugin {
    override val ns = "lifecycle"
    private var callbacks: Application.ActivityLifecycleCallbacks? = null
    private lateinit var env: KilnEnv

    override fun start(env: KilnEnv) {
        this.env = env
        val cb = object : Application.ActivityLifecycleCallbacks {
            override fun onActivityResumed(a: Activity) { if (a === env.activity) env.ctx.emit("Foreground") }
            override fun onActivityStopped(a: Activity) { if (a === env.activity) env.ctx.emit("Background") }
            override fun onActivityCreated(a: Activity, b: Bundle?) {}
            override fun onActivityStarted(a: Activity) {}
            override fun onActivityPaused(a: Activity) {}
            override fun onActivitySaveInstanceState(a: Activity, b: Bundle) {}
            override fun onActivityDestroyed(a: Activity) {}
        }
        callbacks = cb
        env.activity.application.registerActivityLifecycleCallbacks(cb)
    }

    override fun call(call: KilnCall) {}

    override fun stop() {
        callbacks?.let { env.activity.application.unregisterActivityLifecycleCallbacks(it) }
    }
}
