#if canImport(UIKit)
import Foundation
import UIKit
import os

/// The native halves of the built-in plugins (`haptics`, `clipboard`, `a11y`, `open_url`, `share`, `lifecycle`).
/// Ops and json are defined by the Rust halves in `rustcanvas/src/plugin.rs`.
public func rustCanvasBuiltins() -> [RustCanvasPlugin] {
    [HapticsPlugin(), ClipboardPlugin(), A11yPlugin(), OpenUrlPlugin(), SharePlugin(), LifecyclePlugin()]
}

/// `play {kind}`: Selection, Light, Medium, Heavy, Success, Warning, Error.
final class HapticsPlugin: RustCanvasPlugin {
    let ns = "haptics"
    private var ctx: RustCanvasContext?
    private let selection = UISelectionFeedbackGenerator()
    private let notification = UINotificationFeedbackGenerator()

    func start(_ ctx: RustCanvasContext) { self.ctx = ctx }

    func call(_ c: RustCanvasCall) {
        guard c.op == "play", let kind = c.args["kind"] as? String else { return ctx?.fail(c.token, "bad haptics call '\(c.op)'") ?? () }
        switch kind {
        case "Selection": selection.selectionChanged()
        case "Light": UIImpactFeedbackGenerator(style: .light).impactOccurred()
        case "Medium": UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        case "Heavy": UIImpactFeedbackGenerator(style: .heavy).impactOccurred()
        case "Success": notification.notificationOccurred(.success)
        case "Warning": notification.notificationOccurred(.warning)
        case "Error": notification.notificationOccurred(.error)
        default: ctx?.fail(c.token, "unknown haptic kind")
        }
    }
}

/// `copy {text}`, `paste` (reply `{text}`, null when empty).
final class ClipboardPlugin: RustCanvasPlugin {
    let ns = "clipboard"
    private var ctx: RustCanvasContext?

    func start(_ ctx: RustCanvasContext) { self.ctx = ctx }

    func call(_ c: RustCanvasCall) {
        switch c.op {
        case "copy": UIPasteboard.general.string = c.args["text"] as? String
        case "paste": ctx?.reply(c.token, ["text": UIPasteboard.general.string ?? NSNull()])
        default: ctx?.fail(c.token, "unknown op '\(c.op)'")
        }
    }
}

/// `announce {text, priority}`: VoiceOver speaks it (`priority` is `polite` or `assertive`, which interrupts).
/// Dropped when VoiceOver is off. Debug aid: launch with `-rustCanvasA11y` to treat it as on (the simulator has no
/// VoiceOver); every call is logged under subsystem `io.github.trmquang93.rustcanvas`, category `a11y`.
final class A11yPlugin: RustCanvasPlugin {
    let ns = "a11y"
    private var ctx: RustCanvasContext?
    private let log = Logger(subsystem: "io.github.trmquang93.rustcanvas", category: "a11y")

    func start(_ ctx: RustCanvasContext) { self.ctx = ctx }

    func call(_ c: RustCanvasCall) {
        guard c.op == "announce", let text = c.args["text"] as? String else { return ctx?.fail(c.token, "bad a11y call '\(c.op)'") ?? () }
        let assertive = (c.args["priority"] as? String) == "assertive"
        guard UIAccessibility.isVoiceOverRunning || ProcessInfo.processInfo.arguments.contains("-rustCanvasA11y") else {
            return log.info("announce dropped (VoiceOver off) \(assertive ? "assertive" : "polite", privacy: .public): \(text, privacy: .public)")
        }
        log.info("announce \(assertive ? "assertive" : "polite", privacy: .public): \(text, privacy: .public)")
        if assertive, #available(iOS 17.0, *) {
            UIAccessibility.post(notification: .announcement, argument: NSAttributedString(string: text, attributes: [.accessibilitySpeechAnnouncementPriority: UIAccessibilityPriority.high]))
        } else {
            UIAccessibility.post(notification: .announcement, argument: text)
        }
    }
}

/// `open {url}`.
final class OpenUrlPlugin: RustCanvasPlugin {
    let ns = "open_url"
    private var ctx: RustCanvasContext?

    func start(_ ctx: RustCanvasContext) { self.ctx = ctx }

    func call(_ c: RustCanvasCall) {
        guard c.op == "open", let s = c.args["url"] as? String, let url = URL(string: s) else { return ctx?.fail(c.token, "bad open_url call") ?? () }
        UIApplication.shared.open(url)
    }
}

/// `share {text}`: the system share sheet.
final class SharePlugin: RustCanvasPlugin {
    let ns = "share"
    private var ctx: RustCanvasContext?

    func start(_ ctx: RustCanvasContext) { self.ctx = ctx }

    func call(_ c: RustCanvasCall) {
        guard c.op == "share", let text = c.args["text"] as? String else { return ctx?.fail(c.token, "bad share call '\(c.op)'") ?? () }
        let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first { $0.activationState == .foregroundActive }
        var top = scene?.keyWindow?.rootViewController
        while let next = top?.presentedViewController { top = next }
        guard let presenter = top else { return ctx?.fail(c.token, "no window to present from") ?? () }
        let sheet = UIActivityViewController(activityItems: [text], applicationActivities: nil)
        // iPad needs an anchor; the middle of the screen is as good as any.
        sheet.popoverPresentationController?.sourceView = presenter.view
        sheet.popoverPresentationController?.sourceRect = CGRect(x: presenter.view.bounds.midX, y: presenter.view.bounds.midY, width: 1, height: 1)
        presenter.present(sheet, animated: true)
    }
}

/// Events `Foreground` and `Background` (and `Url`, sent by `RustCanvasPluginHost.deepLink`). Nothing to call.
final class LifecyclePlugin: RustCanvasPlugin {
    let ns = "lifecycle"
    private var observers: [NSObjectProtocol] = []

    func start(_ ctx: RustCanvasContext) {
        let nc = NotificationCenter.default
        observers = [
            nc.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { _ in ctx.emit("Foreground") },
            nc.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { _ in ctx.emit("Background") },
        ]
    }

    func call(_ c: RustCanvasCall) {}

    func stop() { observers.forEach(NotificationCenter.default.removeObserver) }
}
#endif
