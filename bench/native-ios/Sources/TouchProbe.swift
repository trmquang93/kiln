import UIKit

/// Benchmark-only touch-latency probe. Inert unless the app is launched with `-touchprobe 1`.
/// The same file is compiled into the native SwiftUI app and into the rustcanvas host copy that
/// `bench/scripts/make-rustcanvas-host.sh` builds, so both are measured by identical code.
///
/// Latency = (end of the first main-thread Core Animation commit that contains the change) - (timestamp of the
/// touch-up UIEvent). The event timestamp is the hardware/backboardd time of the finger lifting, so the figure
/// covers event delivery, the app's handler (Rust call or SwiftUI state change), view update and the commit. It
/// stops at the commit: render-server work and display scan-out come after and are the same for both apps.
///   - `install()` (at launch): a `UIWindow.sendEvent` hook records `UIEvent.timestamp` of every touch-up, and a run-loop
///     observer ordered after Core Animation's own (`kCFRunLoopBeforeWaiting`, order 2_000_000) ends the measurement.
///   - `changed()`: the app's handler changed its state in response to the touch-up.
///   - `rendered()`: the changed view was re-evaluated / drawn (SwiftUI body, rustcanvas Canvas closure).
///   A sample is closed by the first observer pass after both calls; the result is exposed to XCUITest as the
///   accessibility label of a 1-pt view (`touchprobe`): "ms,ms,ms,...".
enum TouchProbe {
    static let enabled = UserDefaults.standard.bool(forKey: "touchprobe")
    private static var lastUp: TimeInterval = 0
    private static var isChanged = false
    private static var isRendered = false
    private static var samples: [Double] = []
    private static var out: UIView?
    private static var installed = false
    private static var nUp = 0, nChanged = 0, nRendered = 0, nPass = 0

    static func changed() { if enabled { isChanged = true; nChanged += 1 } }
    static func rendered() { if enabled { isRendered = true; nRendered += 1 } }

    static func install() {
        guard enabled, !installed else { return }
        installed = true
        let observer = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, true, 2_000_001) { _, _ in
            nPass += 1
            if samples.isEmpty { out?.accessibilityLabel = "DIAG ups=\(nUp) changed=\(nChanged) rendered=\(nRendered) passes=\(nPass)" }
            guard isChanged, isRendered, lastUp > 0 else { return }
            let ms = (ProcessInfo.processInfo.systemUptime - lastUp) * 1000
            isChanged = false; isRendered = false
            if ms >= 0, ms < 1000 { samples.append(ms); out?.accessibilityLabel = samples.map { String(format: "%.1f", $0) }.joined(separator: ",") }
        }
        CFRunLoopAddObserver(CFRunLoopGetMain(), observer, .commonModes)
        attach()
    }

    private static func attach() {
        // Every touch passes through UIWindow.sendEvent before any gesture recognizer or SwiftUI sees it.
        let original = class_getInstanceMethod(UIWindow.self, #selector(UIWindow.sendEvent(_:)))!
        let probe = class_getInstanceMethod(UIWindow.self, #selector(UIWindow.probe_sendEvent(_:)))!
        method_exchangeImplementations(original, probe)
        let window = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first
        guard let window else { DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { attach() }; return }
        let v = UIView(frame: CGRect(x: 0, y: 0, width: 1, height: 1))
        v.isAccessibilityElement = true
        v.accessibilityIdentifier = "touchprobe"
        v.accessibilityLabel = ""
        v.isUserInteractionEnabled = false
        window.addSubview(v)
        out = v
    }

    static func up(_ t: TimeInterval) { lastUp = t; nUp += 1 }
}

extension UIWindow {
    @objc fileprivate func probe_sendEvent(_ event: UIEvent) {
        if event.type == .touches, let t = event.allTouches, t.contains(where: { $0.phase == .ended }) { TouchProbe.up(event.timestamp) }
        probe_sendEvent(event)  // the exchanged implementation: this calls the original sendEvent
    }
}
