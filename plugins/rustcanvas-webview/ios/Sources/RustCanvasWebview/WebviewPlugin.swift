#if canImport(UIKit)
import Foundation
import RustCanvasPluginKit
import UIKit
import WebKit

/// Swift half of the `webview` plugin. `ns` and `api` equal the Rust half's (`rustcanvas-plugin.toml`); the view kind is `web`.
///
/// Props (`native.props`): `html` (inline, loaded with no base url), `url` + `allow` (origins like `https://example.com`).
/// Events (`native.event`): `message` (the page called `rustcanvas.postMessage(value)`), `loaded`, `blocked {url}`.
/// Nothing else crosses: no file access, no cookies or storage kept (a non-persistent data store), no bridge to the app.
public final class WebviewPlugin: RustCanvasWidgetProvider {
    public let ns = "webview"
    public let api: UInt32 = 1

    public init() {}

    public func call(_ call: RustCanvasCall) {}

    public func makeWidget(kind: String, id: String, emit: @escaping RustCanvasWidgetEmit) -> RustCanvasWidget? {
        kind == "web" ? WebWidget(emit: emit) : nil
    }
}

/// `window.rustcanvas.postMessage(value)` for the page; a message that is not valid JSON is dropped.
private let shim = "window.rustcanvas = { postMessage: function (v) { window.webkit.messageHandlers.rustcanvas.postMessage(v === undefined ? null : v); } };"

final class WebWidget: NSObject, RustCanvasWidget, WKScriptMessageHandler, WKNavigationDelegate {
    private let emit: RustCanvasWidgetEmit
    private let web: WKWebView
    private let controller: WKUserContentController
    private var html: String?
    private var url: String?
    private var allow: [String] = []

    var view: UIView { web }

    init(emit: @escaping RustCanvasWidgetEmit) {
        self.emit = emit
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        controller = config.userContentController
        controller.addUserScript(WKUserScript(source: shim, injectionTime: .atDocumentStart, forMainFrameOnly: true))
        web = WKWebView(frame: .zero, configuration: config)
        super.init()
        // The controller retains its handler: a proxy keeps this widget collectable, `destroy` removes it.
        controller.add(Proxy(self), name: "rustcanvas")
        web.navigationDelegate = self
        web.isOpaque = false
        web.scrollView.contentInsetAdjustmentBehavior = .never
    }

    func update(_ props: [String: Any]) {
        allow = props["allow"] as? [String] ?? []
        let newHtml = props["html"] as? String
        let newUrl = props["url"] as? String
        guard newHtml != html || newUrl != url else { return }  // same page: do not reload it
        html = newHtml
        url = newUrl
        if let h = newHtml {
            web.loadHTMLString(h, baseURL: nil)
        } else if let u = newUrl, let target = URL(string: u) {
            if allowed(target) { web.load(URLRequest(url: target)) } else { emit("blocked", ["url": u]) }
        }
    }

    func destroy() {
        web.stopLoading()
        web.navigationDelegate = nil
        controller.removeScriptMessageHandler(forName: "rustcanvas")
        controller.removeAllUserScripts()
    }

    private func allowed(_ u: URL) -> Bool {
        guard let scheme = u.scheme?.lowercased(), let host = u.host else { return false }
        let origin = "\(scheme)://\(host)" + (u.port.map { ":\($0)" } ?? "")
        return allow.contains { $0.lowercased() == origin }
    }

    func userContentController(_ c: WKUserContentController, didReceive message: WKScriptMessage) {
        emit("message", message.body)
    }

    func webView(_ w: WKWebView, decidePolicyFor action: WKNavigationAction, decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        guard let target = action.request.url else { return decisionHandler(.cancel) }
        // The inline page itself (about:blank) and its own reloads are fine; any other navigation needs an allowed origin.
        if target.absoluteString == "about:blank" || allowed(target) { return decisionHandler(.allow) }
        emit("blocked", ["url": target.absoluteString])
        decisionHandler(.cancel)
    }

    func webView(_ w: WKWebView, didFinish navigation: WKNavigation!) {
        emit("loaded", NSNull())
    }

    private final class Proxy: NSObject, WKScriptMessageHandler {
        weak var target: WebWidget?
        init(_ t: WebWidget) { target = t }
        func userContentController(_ c: WKUserContentController, didReceive message: WKScriptMessage) {
            target?.userContentController(c, didReceive: message)
        }
    }
}
#endif
