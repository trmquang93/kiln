#if canImport(UIKit)
import Foundation
import RustCanvasPluginKit
import UIKit

/// Swift half of the `battery` plugin. `ns` and `api` equal the Rust half's (`rustcanvas-plugin.toml`); ops and json are
/// defined by `src/lib.rs`:
///
/// * `level` replies `{percent, charging, source}` (`percent` is null when iOS cannot say: the simulator has no battery).
/// * `changed` (event, no call needed) is sent when the level or the charging state changes.
public final class BatteryPlugin: RustCanvasPlugin {
    public let ns = "battery"
    public let api: UInt32 = 1
    private var ctx: RustCanvasContext?
    private var observers: [NSObjectProtocol] = []

    public init() {}

    public func start(_ ctx: RustCanvasContext) {
        self.ctx = ctx
        UIDevice.current.isBatteryMonitoringEnabled = true
        let center = NotificationCenter.default
        for name in [UIDevice.batteryLevelDidChangeNotification, UIDevice.batteryStateDidChangeNotification] {
            observers.append(center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                guard let self else { return }
                self.ctx?.emit("changed", self.reading())
            })
        }
    }

    public func call(_ call: RustCanvasCall) {
        switch call.op {
        case "level": ctx?.reply(call.token, reading())
        default: ctx?.fail(call.token, "unknown op '\(call.op)'")
        }
    }

    public func stop() {
        observers.forEach(NotificationCenter.default.removeObserver)
        observers = []
        UIDevice.current.isBatteryMonitoringEnabled = false
    }

    private func reading() -> [String: Any] {
        let d = UIDevice.current
        let percent: Any = d.batteryLevel < 0 ? NSNull() : Int((d.batteryLevel * 100).rounded())
        let charging = d.batteryState == .charging || d.batteryState == .full
        return ["percent": percent, "charging": charging, "source": "ios"]
    }
}
#endif
