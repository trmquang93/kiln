import SwiftUI

/// The only view in the app. It reports its size, forwards touches and keys to the Rust `UiApp`,
/// and paints the draw commands Rust returns. No layout, rules or state live here.
struct ContentView: View {
    @State private var app: UiApp
    /// Rust's bundled PNG icons, decoded once.
    @State private var images: [String: UIImage]
    /// Bumped when Rust says the scene changed, so the canvas repaints.
    @State private var frame = 0
    @State private var touching = false
    /// True while Rust is animating: drives the per-frame timeline.
    @State private var animating = false
    /// True when Rust picked the dark theme. Kept as state (not read from `frame` in `body`), so a new
    /// frame repaints the canvas without re-evaluating the whole view.
    @State private var dark = false
    /// True while a Rust text field has focus: the keyboard is up.
    @State private var keyboard = false
    /// Height the on-screen keyboard covers (SwiftUI does not count it as a safe-area inset here).
    @State private var keyboardHeight: CGFloat = 0
    /// Rust builds the accessibility tree only while VoiceOver is on.
    @Environment(\.accessibilityVoiceOverEnabled) private var voiceOver

    init() {
        let app = UiApp(dataDir: ContentView.dataDir())
        _app = State(initialValue: app)
        _images = State(initialValue: Dictionary(uniqueKeysWithValues: app.images().compactMap { asset in
            UIImage(data: asset.png).map { (asset.name, $0) }
        }))
    }

    var body: some View {
        // The outer reader keeps the real safe-area insets (the keyboard counts as one, so Rust
        // lays out above it); the inner one (which ignores the safe area) gives the full-screen
        // size Rust lays out in.
        GeometryReader { outer in
            let insets = outer.safeAreaInsets
            GeometryReader { geo in
                // While Rust animates, the timeline repaints every frame; when it is done it pauses.
                TimelineView(.animation(paused: !animating)) { timeline in
                    Canvas { ctx, _ in
                        _ = frame
                        _ = timeline.date
                        draw(app.scene(), in: ctx)
                    }
                    .onChange(of: timeline.date) { sync() }
                }
                .gesture(
                    DragGesture(minimumDistance: 0)
                        .onChanged { v in
                            send(touching ? .move : .down, v.location)
                            touching = true
                        }
                        .onEnded { v in
                            touching = false
                            send(.up, v.location)
                        }
                )
                // VoiceOver: Rust's accessibility nodes as invisible native elements over the canvas.
                .overlay(alignment: .topLeading) {
                    if voiceOver { accessibilityLayer }
                }
                // Edge swipe from the left = Rust's system back (the Android back press does the same).
                .background(EdgeSwipe {
                    touching = false
                    _ = app.pointer(phase: .cancel, x: 0, y: 0)  // drop the touch the swipe started
                    if app.back() { frame += 1 }
                    sync()
                })
                // Hidden view that owns the keyboard: Rust decides when it is needed.
                .background(KeyCatcher(active: keyboard, onText: { if app.textInput(text: $0) { frame += 1 }; sync() }, onKey: { if app.key(key: $0) { frame += 1 }; sync() })
                    .frame(width: 1, height: 1).opacity(0.01))
                .onAppear {
                    resize(geo.size, outer.safeAreaInsets)
                    sync()
                    // Rust only learns how long the first frame animates once it has been painted.
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { sync() }
                    // Debug aid for screenshots: launch with `-autoplay N`.
                    let args = ProcessInfo.processInfo.arguments
                    if let k = args.firstIndex(of: "-autoplay"), k + 1 < args.count, let n = UInt32(args[k + 1]) {
                        app.autoplay(n: n)
                        frame += 1
                    }
                }
                // Agent inbox: Rust runs commands an agent dropped in `agent-in.txt` (see README).
                .onReceive(Timer.publish(every: 0.25, on: .main, in: .common).autoconnect()) { _ in
                    if app.agentPump() {
                        frame += 1
                        sync()
                    }
                }
                .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillChangeFrameNotification)) { note in
                    let end = (note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect) ?? .zero
                    keyboardHeight = max(0, geo.size.height - end.minY)
                }
                .onChange(of: geo.size) { resize(geo.size, outer.safeAreaInsets) }
                .onChange(of: insets) { resize(geo.size, outer.safeAreaInsets) }
                .onChange(of: keyboardHeight) { resize(geo.size, outer.safeAreaInsets) }
            }
            .ignoresSafeArea()
        }
        .preferredColorScheme(dark ? .dark : .light)
    }

    private var accessibilityLayer: some View {
        _ = frame
        return ZStack(alignment: .topLeading) {
            ForEach(Array(app.accessibility().enumerated()), id: \.offset) { _, n in element(n) }
        }
        .allowsHitTesting(false)
    }

    /// One Rust accessibility node as an invisible element at its rect. Only nodes with an action
    /// get one (an action makes VoiceOver call the element a button).
    @ViewBuilder private func element(_ n: A11yNode) -> some View {
        let base = Color.clear
            .frame(width: CGFloat(n.w), height: CGFloat(n.h))
            .offset(x: CGFloat(n.x), y: CGFloat(n.y))
            .accessibilityElement()
            .accessibilityLabel(n.label)
            .accessibilityValue(n.value ?? n.checked.map { $0 ? "on" : "off" } ?? "")
            .accessibilityAddTraits(n.role == .text ? .isStaticText : [])
            .accessibilityAddTraits(n.selected == true ? .isSelected : [])
        if let id = n.action, n.enabled {
            base.accessibilityAction { _ = app.perform(id: id); frame += 1; sync() }
        } else if n.role == .scrollArea, let id = n.id {
            base.accessibilityScrollAction { edge in
                _ = app.runCommand(line: "scroll \(id) by \(edge == .top ? -n.h * 0.8 : n.h * 0.8)")
                frame += 1
            }
        } else if n.role == .button {
            base.accessibilityAddTraits(.isButton).disabled(true)  // dimmed, not tappable
        } else {
            base
        }
    }

    /// Where Rust keeps settings and saves.
    private static func dataDir() -> String {
        let url = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url.path
    }

    /// The keyboard covers the home-indicator area too, so the bottom inset is whichever is larger.
    private func withKeyboard(_ i: EdgeInsets) -> EdgeInsets {
        EdgeInsets(top: i.top, leading: i.leading, bottom: max(i.bottom, keyboardHeight), trailing: i.trailing)
    }

    /// Re-reads what Rust wants from the host: more frames, the keyboard.
    private func sync() {
        let status = app.status()
        animating = status.animating
        if status.keyboard != keyboard { keyboard = status.keyboard }
        if status.dark != dark { dark = status.dark }
    }

    private func resize(_ size: CGSize, _ safe: EdgeInsets) {
        let i = withKeyboard(safe)
        app.resize(
            width: Float(size.width), height: Float(size.height),
            insets: Insets(top: Float(i.top), left: Float(i.leading), bottom: Float(i.bottom), right: Float(i.trailing))
        )
        frame += 1
    }

    private func send(_ phase: PointerPhase, _ p: CGPoint) {
        if app.pointer(phase: phase, x: Float(p.x), y: Float(p.y)) { frame += 1 }
        sync()
    }

    private func draw(_ cmds: [DrawCmd], in root: GraphicsContext) {
        // Clips nest: each PushClip derives a clipped copy of the context, PopClip drops it.
        var stack = [root]
        for cmd in cmds {
            switch cmd {
            case let .pushClip(x, y, w, h):
                var clipped = stack[stack.count - 1]
                clipped.clip(to: Path(CGRect(x: CGFloat(x), y: CGFloat(y), width: CGFloat(w), height: CGFloat(h))))
                stack.append(clipped)
            case .popClip:
                if stack.count > 1 { stack.removeLast() }
            default:
                draw(cmd, in: stack[stack.count - 1])
            }
        }
    }

    private func draw(_ cmd: DrawCmd, in ctx: GraphicsContext) {
        switch cmd {
        case let .roundRect(x, y, w, h, radius, color):
            let rect = CGRect(x: CGFloat(x), y: CGFloat(y), width: CGFloat(w), height: CGFloat(h))
            ctx.fill(Path(roundedRect: rect, cornerRadius: CGFloat(radius)), with: .color(Color(argb: color)))
        case let .image(name, x, y, w, h, tint):
            // Template image: only its alpha is used, painted with the tint.
            guard let image = images[name] else { return }
            var resolved = ctx.resolve(Image(uiImage: image).renderingMode(.template))
            resolved.shading = .color(Color(argb: tint))
            ctx.draw(resolved, in: CGRect(x: CGFloat(x), y: CGFloat(y), width: CGFloat(w), height: CGFloat(h)))
        case let .text(text, x, y, w, h, size, bold, color, align):
            let label = Text(text)
                .font(.system(size: CGFloat(size), weight: bold ? .bold : .regular))
                .foregroundColor(Color(argb: color))
            let midY = CGFloat(y + h / 2)
            switch align {
            case .center: ctx.draw(label, at: CGPoint(x: CGFloat(x + w / 2), y: midY), anchor: .center)
            case .left: ctx.draw(label, at: CGPoint(x: CGFloat(x), y: midY), anchor: .leading)
            case .right: ctx.draw(label, at: CGPoint(x: CGFloat(x + w), y: midY), anchor: .trailing)
            }
        case .pushClip, .popClip:
            break  // handled by the caller
        }
    }
}

/// Reports a swipe in from the left screen edge. The recognizer lives on the window (a SwiftUI
/// background gets no touches) and does not cancel the canvas's own touches.
struct EdgeSwipe: UIViewRepresentable {
    var onBack: () -> Void

    func makeUIView(context: Context) -> EdgeView { EdgeView() }
    func updateUIView(_ view: EdgeView, context: Context) { view.onBack = onBack }
}

final class EdgeView: UIView {
    var onBack: () -> Void = {}
    private lazy var pan: UIScreenEdgePanGestureRecognizer = {
        let g = UIScreenEdgePanGestureRecognizer(target: self, action: #selector(panned(_:)))
        g.edges = .left
        g.cancelsTouchesInView = false
        return g
    }()

    override func willMove(toWindow window: UIWindow?) {
        pan.view?.removeGestureRecognizer(pan)
        window?.addGestureRecognizer(pan)
    }

    @objc private func panned(_ g: UIScreenEdgePanGestureRecognizer) {
        if g.state == .ended && g.translation(in: nil).x > 60 { onBack() }
    }
}

/// A 1-pt invisible view that is first responder while Rust wants the keyboard. It only forwards:
/// committed text becomes `text_input`, delete and return become keys. Rust owns the text.
struct KeyCatcher: UIViewRepresentable {
    var active: Bool
    var onText: (String) -> Void
    var onKey: (HostKey) -> Void

    func makeUIView(context: Context) -> CatcherView { CatcherView() }

    func updateUIView(_ view: CatcherView, context: Context) {
        view.onText = onText
        view.onKey = onKey
        if active && !view.isFirstResponder {
            DispatchQueue.main.async { _ = view.becomeFirstResponder() }
        } else if !active && view.isFirstResponder {
            DispatchQueue.main.async { _ = view.resignFirstResponder() }
        }
    }
}

final class CatcherView: UIView, UIKeyInput {
    var onText: (String) -> Void = { _ in }
    var onKey: (HostKey) -> Void = { _ in }

    override var canBecomeFirstResponder: Bool { true }

    // UIKeyInput. The keyboard styling is plain: Rust draws the text, so suggestions would be wrong.
    var hasText: Bool { true }
    var autocorrectionType: UITextAutocorrectionType { get { .no } set {} }
    var autocapitalizationType: UITextAutocapitalizationType { get { .sentences } set {} }
    var spellCheckingType: UITextSpellCheckingType { get { .no } set {} }
    var returnKeyType: UIReturnKeyType { get { .done } set {} }
    var keyboardType: UIKeyboardType { get { .default } set {} }

    func insertText(_ text: String) {
        if text == "\n" { onKey(.enter) } else { onText(text) }
    }

    func deleteBackward() { onKey(.backspace) }
}

private extension Color {
    init(argb: UInt32) {
        self.init(
            .sRGB,
            red: Double((argb >> 16) & 0xFF) / 255,
            green: Double((argb >> 8) & 0xFF) / 255,
            blue: Double(argb & 0xFF) / 255,
            opacity: Double((argb >> 24) & 0xFF) / 255
        )
    }
}
