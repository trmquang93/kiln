import Foundation

/// A plugin call, Rust to native. `token` is non-zero when Rust waits for `ctx.reply` / `ctx.fail`.
public struct RustCanvasCall {
    public var ns: String
    public var op: String
    public var token: UInt64
    public var json: String
    public var bytes: Data

    public init(ns: String, op: String, token: UInt64, json: String, bytes: Data) {
        self.ns = ns
        self.op = op
        self.token = token
        self.json = json
        self.bytes = bytes
    }

    /// The arguments (`[:]` if they are not a JSON object).
    public var args: [String: Any] {
        (try? JSONSerialization.jsonObject(with: Data(json.utf8))) as? [String: Any] ?? [:]
    }
}

/// A plugin event, native to Rust.
public struct RustCanvasEvent {
    public var ns: String
    public var name: String
    public var json: String
    public var bytes: Data

    public init(ns: String, name: String, json: String, bytes: Data) {
        self.ns = ns
        self.name = name
        self.json = json
        self.bytes = bytes
    }
}

/// A native half this app links: namespace and wire version (Rust compares them at startup).
public struct RustCanvasNativeDecl {
    public var ns: String
    public var api: UInt32

    public init(ns: String, api: UInt32) {
        self.ns = ns
        self.api = api
    }
}

/// What the generated `RustCanvasPlugins.swift` makes of the app's UniFFI `UiApp`, so this package never needs
/// the app's generated types.
public protocol RustCanvasPluginApp: AnyObject {
    func rustCanvasRegister(_ halves: [RustCanvasNativeDecl]) -> [String]
    func rustCanvasTakeCalls() -> [RustCanvasCall]
    func rustCanvasDeliver(_ events: [RustCanvasEvent])
}

/// How a plugin talks back to Rust. Any thread may use it; events are batched into one `deliver` per burst.
public final class RustCanvasContext {
    public let ns: String
    private let send: (RustCanvasEvent) -> Void

    init(ns: String, send: @escaping (RustCanvasEvent) -> Void) {
        self.ns = ns
        self.send = send
    }

    /// An event the platform reports on its own (battery level changed, app went to background).
    public func emit(_ name: String, _ json: [String: Any] = [:], bytes: Data = Data()) {
        send(RustCanvasEvent(ns: ns, name: name, json: RustCanvasJSON.string(json), bytes: bytes))
    }

    /// Answers a call that had a token. The json fields are sent with the token (`{"token": N, ...}`).
    public func reply(_ token: UInt64, _ json: [String: Any] = [:]) {
        guard token != 0 else { return }
        var o = json
        o["token"] = token
        send(RustCanvasEvent(ns: ns, name: "reply", json: RustCanvasJSON.string(o), bytes: Data()))
    }

    /// Fails a call that had a token.
    public func fail(_ token: UInt64, _ error: String) {
        guard token != 0 else { return }
        send(RustCanvasEvent(ns: ns, name: "fail", json: RustCanvasJSON.string(["token": token, "error": error]), bytes: Data()))
    }
}

/// One plugin's native half. Same `ns` and `api` as its Rust half.
public protocol RustCanvasPlugin: AnyObject {
    var ns: String { get }
    var api: UInt32 { get }
    /// Runs once, on the main thread, before the first call. Keep `ctx` to answer and to emit.
    func start(_ ctx: RustCanvasContext)
    /// Runs on the main thread. Answer with `ctx.reply` / `ctx.fail` when `call.token != 0`.
    func call(_ call: RustCanvasCall)
    func stop()
}

public extension RustCanvasPlugin {
    var api: UInt32 { 1 }
    func start(_ ctx: RustCanvasContext) {}
    func stop() {}
}

enum RustCanvasJSON {
    static func string(_ o: [String: Any]) -> String {
        guard JSONSerialization.isValidJSONObject(o), let d = try? JSONSerialization.data(withJSONObject: o, options: [.sortedKeys]) else { return "{}" }
        return String(decoding: d, as: UTF8.self)
    }
}
