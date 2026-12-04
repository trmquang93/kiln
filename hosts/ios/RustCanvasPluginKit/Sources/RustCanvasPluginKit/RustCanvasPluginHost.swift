import Foundation
import os

/// Moves the plugin channel between the app's Rust `UiApp` and the linked native halves: registers them at
/// startup, runs the calls Rust queued, hands events back in batches. The host view adds about five lines:
///
///     plugins = RustCanvasPluginHost(app: app, plugins: rustCanvasPlugins)     // in init, before the first scene()
///     plugins.onWake = { frame += 1; sync() }                      // events arrived: repaint
///     plugins.pump(status.calls)                                   // in sync(), after app.status()
public final class RustCanvasPluginHost {
    private let app: RustCanvasPluginApp
    private let plugins: [String: RustCanvasPlugin]
    private let log = Logger(subsystem: "io.github.trmquang93.rustcanvas", category: "plugin")
    private let lock = NSLock()
    private var outgoing: [RustCanvasEvent] = []
    private var flushScheduled = false
    var contexts: [String: RustCanvasContext] = [:]
    #if canImport(UIKit)
    /// The live widgets by slot id (`Widgets.swift`).
    var widgets: [String: RustCanvasWidget] = [:]
    /// The platform views of the widget plugins, above the canvas: mount it once, `place` it every frame.
    public private(set) lazy var native: RustCanvasNativeLayer = {
        let layer = RustCanvasNativeLayer(frame: .zero)
        layer.widgetFor = { [unowned self] in self.widgets[$0] }
        return layer
    }()
    #endif

    /// Called on the main thread after events were delivered: the host repaints (and syncs).
    public var onWake: () -> Void = {}
    /// What `register_native` said is wrong (also in the log). The error screen itself is drawn by Rust.
    public private(set) var problems: [String] = []
    /// How many times `take_calls` was called (a call into Rust). Idle frames must not change it.
    public private(set) var takes = 0

    /// `omit`: namespaces to leave out, to see the error screen (launch with `-rustCanvasOmit clipboard`).
    public init(app: RustCanvasPluginApp, plugins: [RustCanvasPlugin], omit: [String]? = nil) {
        self.app = app
        let skip = omit ?? RustCanvasPluginHost.launchOmit()
        let linked = plugins.filter { !skip.contains($0.ns) }
        self.plugins = Dictionary(linked.map { ($0.ns, $0) }, uniquingKeysWith: { _, last in last })
        problems = app.rustCanvasRegister(linked.map { RustCanvasNativeDecl(ns: $0.ns, api: $0.api) })
        for p in problems { log.error("plugin problem: \(p, privacy: .public)") }
        for p in linked {
            let ctx = RustCanvasContext(ns: p.ns) { [weak self] ev in self?.enqueue(ev) }
            contexts[p.ns] = ctx
            p.start(ctx)
        }
    }

    deinit {
        #if canImport(UIKit)
        for w in widgets.values { w.destroy() }
        #endif
        for p in plugins.values { p.stop() }
    }

    /// Puts the platform views of the widget plugins at this frame's slots (main thread, no call into Rust).
    /// The host view calls it with the `Native` entries of `scene()`, right where it paints the canvas.
    public func place(_ slots: [RustCanvasSlot]) {
        #if canImport(UIKit)
        native.place(slots)
        #endif
    }

    /// Runs the calls Rust queued. Pass `status.calls`: with zero it does nothing, not even a call into Rust.
    /// Main thread.
    public func pump(_ calls: UInt32) {
        guard calls > 0 else { return }
        let batch = app.rustCanvasTakeCalls()
        takes += 1
        log.notice("take_calls n=\(batch.count, privacy: .public)")
        for c in batch {
            log.notice("call \(c.ns, privacy: .public).\(c.op, privacy: .public) token=\(c.token, privacy: .public)")
            if let p = plugins[c.ns] {
                #if canImport(UIKit)
                if c.op.hasPrefix("native."), let provider = p as? RustCanvasWidgetProvider {
                    handleNative(c, provider: provider)
                    continue
                }
                #endif
                p.call(c)
            } else if c.token != 0 {
                // Rust only queues calls for registered plugins, so this is a host bug: fail it rather than leave it pending.
                RustCanvasContext(ns: c.ns) { [weak self] ev in self?.enqueue(ev) }.fail(c.token, "no native half for '\(c.ns)'")
            }
        }
    }

    /// A deep link the app was opened with (`.onOpenURL`): the `lifecycle` plugin's `Url` event.
    public func deepLink(_ url: URL) {
        contexts["lifecycle"]?.emit("Url", ["url": url.absoluteString])
    }

    private func enqueue(_ ev: RustCanvasEvent) {
        lock.lock()
        outgoing.append(ev)
        let schedule = !flushScheduled
        flushScheduled = true
        lock.unlock()
        if schedule { DispatchQueue.main.async { [weak self] in self?.flush() } }
    }

    /// One `deliver` for everything that arrived since the last flush.
    private func flush() {
        lock.lock()
        let batch = outgoing
        outgoing = []
        flushScheduled = false
        lock.unlock()
        guard !batch.isEmpty else { return }
        log.notice("deliver n=\(batch.count, privacy: .public)")
        app.rustCanvasDeliver(batch)
        onWake()
    }

    private static func launchOmit() -> [String] {
        let a = ProcessInfo.processInfo.arguments
        guard let k = a.firstIndex(of: "-rustCanvasOmit"), k + 1 < a.count else { return [] }
        return a[k + 1].split(separator: ",").map(String.init)
    }
}
