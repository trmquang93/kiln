#if canImport(UIKit)
import Foundation
import RustCanvasPluginKit
import UIKit

/// Swift half of the `__NS__` widget plugin. `ns` and `api` equal the Rust half's (`rustcanvas-plugin.toml`); the view kind is `__KIND__`.
///
/// Props (`native.props`): `text`. Events (`native.event`): `tapped {count}`.
/// The host creates the widget on the first `native.props` and positions it at the slot: a widget never sets its own frame.
public final class __SWIFT_CLASS__: RustCanvasWidgetProvider {
    public let ns = "__NS__"
    public let api: UInt32 = 1

    public init() {}

    /// The widget ops are handled by the host (`makeWidget`); this plugin has no other call.
    public func call(_ call: RustCanvasCall) {}

    /// Main thread. `nil` = unknown kind: Rust keeps the placeholder and says why in `describe()`.
    public func makeWidget(kind: String, id: String, emit: @escaping RustCanvasWidgetEmit) -> RustCanvasWidget? {
        kind == "__KIND__" ? __WIDGET__Widget(emit: emit) : nil
    }
}

/// One `__KIND__` view: a button that shows `text` and reports each tap.
final class __WIDGET__Widget: NSObject, RustCanvasWidget {
    private let emit: RustCanvasWidgetEmit
    private let button = UIButton(type: .system)
    private var count = 0

    var view: UIView { button }

    init(emit: @escaping RustCanvasWidgetEmit) {
        self.emit = emit
        super.init()
        button.backgroundColor = .systemBlue
        button.setTitleColor(.white, for: .normal)
        button.titleLabel?.font = .systemFont(ofSize: 17, weight: .semibold)
        button.addTarget(self, action: #selector(tapped), for: .touchUpInside)
    }

    /// Runs on the main thread with the props of the first `native.props` and after every change.
    func update(_ props: [String: Any]) {
        button.setTitle(props["text"] as? String ?? "", for: .normal)
    }

    /// The slot is gone for good: stop work, drop observers.
    func destroy() {
        button.removeTarget(self, action: nil, for: .allEvents)
    }

    @objc private func tapped() {
        count += 1
        emit("tapped", ["count": count])
    }
}
#endif
