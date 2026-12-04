package __KOTLIN_PKG__

import android.app.Activity
import android.graphics.Color
import android.view.View
import android.widget.Button
import io.github.trmquang93.rustcanvas.plugin.RustCanvasCall
import io.github.trmquang93.rustcanvas.plugin.RustCanvasPlugin
import io.github.trmquang93.rustcanvas.plugin.RustCanvasWidget
import io.github.trmquang93.rustcanvas.plugin.RustCanvasWidgetEmit
import io.github.trmquang93.rustcanvas.plugin.RustCanvasWidgetProvider
import org.json.JSONObject

/**
 * Kotlin half of the `__NS__` widget plugin. `ns` and `api` equal the Rust half's (`rustcanvas-plugin.toml`); the view kind is `__KIND__`.
 *
 * Props (`native.props`): `text`. Events (`native.event`): `tapped {count}`.
 * The host creates the widget on the first `native.props` and positions it at the slot: a widget never sets its own frame.
 */
class __KOTLIN_CLASS__ : RustCanvasPlugin, RustCanvasWidgetProvider {
    override val ns = "__NS__"
    override val api = 1

    /** The widget ops are handled by the host (`makeWidget`); this plugin has no other call. */
    override fun call(call: RustCanvasCall) {}

    /** Main thread. Null = unknown kind: Rust keeps the placeholder and says why in `describe()`. */
    override fun makeWidget(activity: Activity, kind: String, id: String, emit: RustCanvasWidgetEmit): RustCanvasWidget? =
        if (kind == "__KIND__") __WIDGET__Widget(activity, emit) else null
}

/** One `__KIND__` view: a button that shows `text` and reports each tap. */
internal class __WIDGET__Widget(activity: Activity, private val emit: RustCanvasWidgetEmit) : RustCanvasWidget {
    private val button = Button(activity)
    private var count = 0

    override val view: View get() = button

    init {
        button.isAllCaps = false
        button.setBackgroundColor(Color.parseColor("#1A73E8"))
        button.setTextColor(Color.WHITE)
        button.setOnClickListener {
            count += 1
            emit("tapped", JSONObject().put("count", count))
        }
    }

    /** Main thread: the props of the first `native.props` and after every change. */
    override fun update(props: JSONObject) {
        button.text = props.optString("text")
    }

    override fun destroy() {
        button.setOnClickListener(null)
    }
}
