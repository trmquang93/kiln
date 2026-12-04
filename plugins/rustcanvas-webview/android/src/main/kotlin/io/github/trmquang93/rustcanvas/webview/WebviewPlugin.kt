package io.github.trmquang93.rustcanvas.webview

import android.annotation.SuppressLint
import android.app.Activity
import android.graphics.Bitmap
import android.net.Uri
import android.view.View
import android.view.ViewGroup
import android.webkit.JavascriptInterface
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import io.github.trmquang93.rustcanvas.plugin.RustCanvasCall
import io.github.trmquang93.rustcanvas.plugin.RustCanvasPlugin
import io.github.trmquang93.rustcanvas.plugin.RustCanvasWidget
import io.github.trmquang93.rustcanvas.plugin.RustCanvasWidgetEmit
import io.github.trmquang93.rustcanvas.plugin.RustCanvasWidgetProvider
import org.json.JSONObject
import org.json.JSONTokener

/**
 * Kotlin half of the `webview` plugin. `ns` and `api` equal the Rust half's (`rustcanvas-plugin.toml`); the view kind is `web`.
 *
 * Props (`native.props`): `html` (inline, loaded with no base url), `url` + `allow` (origins like `https://example.com`).
 * Events (`native.event`): `message` (the page called `rustcanvas.postMessage(value)`), `loaded`, `blocked {url}`.
 * Nothing else crosses: no file or content access, no DOM storage, no bridge to the app beyond `postMessage`.
 */
class WebviewPlugin : RustCanvasPlugin, RustCanvasWidgetProvider {
    override val ns = "webview"
    override val api = 1

    /** The widget ops are handled by the host (`makeWidget`); this plugin has no other call. */
    override fun call(call: RustCanvasCall) {}

    override fun makeWidget(activity: Activity, kind: String, id: String, emit: RustCanvasWidgetEmit): RustCanvasWidget? =
        if (kind == "web") WebWidget(activity, emit) else null
}

/** `window.rustcanvas.postMessage(value)` for the page. */
private const val SHIM = "window.rustcanvas = { postMessage: function (v) { rustCanvasNative.postMessage(JSON.stringify(v === undefined ? null : v)); } };"

@SuppressLint("SetJavaScriptEnabled")
internal class WebWidget(activity: Activity, private val emit: RustCanvasWidgetEmit) : RustCanvasWidget {
    private val web = WebView(activity)
    private var html: String? = null
    private var url: String? = null
    private var allow: List<String> = emptyList()

    override val view: View get() = web

    init {
        web.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = false
            allowFileAccess = false
            allowContentAccess = false
            javaScriptCanOpenWindowsAutomatically = false
            setSupportMultipleWindows(false)
        }
        web.addJavascriptInterface(Bridge(), "rustCanvasNative")
        web.webViewClient = object : WebViewClient() {
            override fun onPageStarted(v: WebView, u: String?, favicon: Bitmap?) { v.evaluateJavascript(SHIM, null) }
            override fun onPageFinished(v: WebView, u: String?) {
                v.evaluateJavascript(SHIM, null)
                emit("loaded", null)
            }
            override fun shouldOverrideUrlLoading(v: WebView, request: WebResourceRequest): Boolean {
                val target = request.url
                if (allowed(target)) return false
                emit("blocked", JSONObject().put("url", target.toString()))
                return true
            }
        }
    }

    override fun update(props: JSONObject) {
        allow = props.optJSONArray("allow")?.let { a -> List(a.length()) { a.optString(it) } } ?: emptyList()
        val newHtml = props.optString("html").ifEmpty { null }
        val newUrl = props.optString("url").ifEmpty { null }
        if (newHtml == html && newUrl == url) return  // same page: do not reload it
        html = newHtml
        url = newUrl
        if (newHtml != null) {
            web.loadDataWithBaseURL(null, newHtml, "text/html", "utf-8", null)
        } else if (newUrl != null) {
            if (allowed(Uri.parse(newUrl))) web.loadUrl(newUrl) else emit("blocked", JSONObject().put("url", newUrl))
        }
    }

    override fun destroy() {
        web.stopLoading()
        web.removeJavascriptInterface("rustCanvasNative")
        (web.parent as? ViewGroup)?.removeView(web)
        web.destroy()
    }

    private fun allowed(u: Uri): Boolean {
        val scheme = u.scheme?.lowercase() ?: return false
        val host = u.host ?: return false
        val origin = "$scheme://$host" + (if (u.port != -1) ":${u.port}" else "")
        return allow.any { it.equals(origin, ignoreCase = true) }
    }

    private inner class Bridge {
        /** Runs on a bridge thread; [emit] may be called from any thread. A message that is not JSON is dropped. */
        @JavascriptInterface
        fun postMessage(json: String) {
            val value = try { JSONTokener(json).nextValue() } catch (e: Exception) { return }
            emit("message", value)
        }
    }
}
