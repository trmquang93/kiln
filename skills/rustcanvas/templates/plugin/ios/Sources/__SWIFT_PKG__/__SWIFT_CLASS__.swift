import Foundation
import RustCanvasPluginKit

/// Swift half of the `__NS__` plugin. `ns` and `api` equal the Rust half's (`rustcanvas-plugin.toml`).
/// Ops and json are defined by `src/lib.rs`.
public final class __SWIFT_CLASS__: RustCanvasPlugin {
    public let ns = "__NS__"
    public let api: UInt32 = 1
    private var ctx: RustCanvasContext?

    public init() {}

    /// Runs once on the main thread before the first call. Keep `ctx` to answer calls and to emit events.
    public func start(_ ctx: RustCanvasContext) { self.ctx = ctx }

    /// Runs on the main thread. Answer with `ctx.reply` / `ctx.fail` when `call.token != 0`.
    public func call(_ call: RustCanvasCall) {
        switch call.op {
        case "ping":
            ctx?.reply(call.token, ["text": call.args["text"] as? String ?? "", "platform": "ios"])
        default:
            ctx?.fail(call.token, "unknown op '\(call.op)'")
        }
    }
}
