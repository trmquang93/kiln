import CoreText
import RustCanvasPluginKit
import SwiftUI

/// The only view in the app. It reports its size, forwards touches and keys to the Rust `UiApp`,
/// and paints the draw commands Rust returns. No layout, rules or state live here.
struct ContentView: View {
    @State private var app: UiApp
    /// Rust's bundled PNG icons, decoded once.
    @State private var images: [String: UIImage]
    /// Bumped when Rust says the scene changed, so the canvas repaints.
    @State private var frame = 0
    /// The touch layer, so a system back swipe can cancel the fingers it took over.
    @State private var touchHandle = TouchHandle()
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
    /// Device pixels per point: Rust rounds its touch slop up to whole device pixels with it.
    @Environment(\.displayScale) private var displayScale
    /// The project's font (from the app bundle), shared with Rust so it measures what is drawn here.
    private let fonts: HostFonts
    /// Runs plugin calls (haptics, clipboard, ...) on the native side; see `RustCanvasPlugins.swift` (generated).
    @State private var plugins: RustCanvasPluginHost

    init() {
        let app = UiApp(dataDir: ContentView.dataDir())
        fonts = HostFonts(for: app)
        _app = State(initialValue: app)
        _plugins = State(initialValue: RustCanvasPluginHost(app: app, plugins: rustCanvasPlugins))  // before the first scene()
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
                        let cmds = app.scene()
                        place(natives: cmds)  // the real views of native widgets move with this very frame
                        draw(cmds, in: ctx)
                    }
                    .onChange(of: timeline.date) { sync() }
                }
                // Every finger goes to Rust with a stable id; Rust decides what they mean (tap, scroll, pinch).
                .overlay { TouchSurface(handle: touchHandle) { id, phase, p in send(id, phase, p) } }
                // Native widgets (a web view, a map): their real views sit above the canvas, empty space stays the canvas's.
                .overlay { NativeOverlay(layer: plugins.native) }
                // VoiceOver: Rust's accessibility nodes as invisible native elements over the canvas.
                .overlay(alignment: .topLeading) {
                    if voiceOver || ProcessInfo.processInfo.arguments.contains("-rustCanvasA11y") { accessibilityLayer }  // `-rustCanvasA11y`: debug aid, the simulator has no VoiceOver
                }
                // Edge swipe from the left = Rust's system back (the Android back press does the same);
                // pointer / trackpad scrolling = Rust's wheel.
                .background(WindowGestures(onBack: {
                    touchHandle.view?.cancelAll()  // drop the touches the swipe started
                    if app.back() { frame += 1 }
                    sync()
                }, onWheel: { p, dx, dy in
                    if app.wheel(x: Float(p.x), y: Float(p.y), dx: Float(dx), dy: Float(dy)) { frame += 1 }
                    sync()
                }))
                // Hidden view that owns the keyboard: Rust decides when it is needed.
                .background(KeyCatcher(active: keyboard, onText: { if app.textInput(text: $0) { frame += 1 }; sync() }, onKey: { if app.key(key: $0) { frame += 1 }; sync() })
                    .frame(width: 1, height: 1).opacity(0.01))
                .onAppear {
                    plugins.onWake = { frame += 1; sync() }  // plugin events arrived: repaint
                    app.setDensity(pixelsPerPoint: Float(displayScale))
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
                .onOpenURL { plugins.deepLink($0) }
                .onChange(of: displayScale) { app.setDensity(pixelsPerPoint: Float(displayScale)) }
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

    /// One Rust accessibility node as an invisible element at its rect. A paragraph is one element with
    /// the whole text as its label (Rust already merged its lines). Only nodes with an action get an
    /// action (an action makes VoiceOver call the element a button). Live regions are spoken through the
    /// `a11y` plugin (`announce`), so nothing extra is set here.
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
        plugins.pump(status.calls)  // zero on idle frames: no extra call into Rust
    }

    private func resize(_ size: CGSize, _ safe: EdgeInsets) {
        let i = withKeyboard(safe)
        app.resize(
            width: Float(size.width), height: Float(size.height),
            insets: Insets(top: Float(i.top), left: Float(i.leading), bottom: Float(i.bottom), right: Float(i.trailing))
        )
        frame += 1
    }

    private func send(_ id: UInt32, _ phase: PointerPhase, _ p: CGPoint) {
        if app.touch(id: id, phase: phase, x: Float(p.x), y: Float(p.y)) { frame += 1 }
        sync()
    }

    /// The `Native` entries ride at the end of `scene()`: hand them to the widget layer (no extra call into Rust).
    private func place(natives cmds: [DrawCmd]) {
        var slots: [RustCanvasSlot] = []
        for cmd in cmds.reversed() {
            guard case let .native(id, ns, kind, x, y, w, h, vx, vy, vw, vh, radius, alpha, live, interactive) = cmd else { break }
            slots.append(RustCanvasSlot(id: id, ns: ns, kind: kind, x: Double(x), y: Double(y), w: Double(w), h: Double(h),
                                  vx: Double(vx), vy: Double(vy), vw: Double(vw), vh: Double(vh),
                                  radius: Double(radius), alpha: Double(alpha), live: live, interactive: interactive))
        }
        plugins.place(slots.reversed())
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
                .font(fonts.font(size: CGFloat(size), bold: bold))
                .foregroundColor(Color(argb: color))
            let midY = CGFloat(y + h / 2)
            switch align {
            case .center: ctx.draw(label, at: CGPoint(x: CGFloat(x + w / 2), y: midY), anchor: .center)
            case .left: ctx.draw(label, at: CGPoint(x: CGFloat(x), y: midY), anchor: .leading)
            case .right: ctx.draw(label, at: CGPoint(x: CGFloat(x + w), y: midY), anchor: .trailing)
            }
        case .pushClip, .popClip:
            break  // handled by the caller
        case .native:
            break  // a real view, placed by `place(natives:)`; the placeholder was drawn by the commands before it
        }
    }
}

/// The project's font, from the app bundle: any `.ttf` / `.otf` the build copied next to the app (a file
/// named `*Bold*` is the bold face, one file serves for both; the same rule as `rustcanvas/src/text.rs`). Rust gets
/// the bytes to measure with (`UiApp.setFonts`) and this view draws with the same faces, so a device matches
/// the headless PNG. No font file, or an unreadable one: the system font and Rust's approximate metrics.
struct HostFonts {
    private var regular: String?
    private var bold: String?

    init(for app: UiApp) {
        let urls = ["otf", "ttf"]
            .flatMap { Bundle.main.urls(forResourcesWithExtension: $0, subdirectory: nil) ?? [] }
            .sorted { $0.lastPathComponent < $1.lastPathComponent }
        let isBold = { (u: URL) in u.lastPathComponent.lowercased().contains("bold") }
        guard let r = urls.first(where: { !isBold($0) }) ?? urls.first, let regularData = try? Data(contentsOf: r) else { return }
        let b = urls.first(where: isBold)
        guard app.setFonts(regular: regularData, bold: b.flatMap { try? Data(contentsOf: $0) }) else { return }
        regular = HostFonts.register(r)
        bold = b.flatMap(HostFonts.register) ?? regular
    }

    /// Makes the file usable by name in this process and returns its PostScript name.
    private static func register(_ url: URL) -> String? {
        CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)  // false if already registered: fine
        let d = (CTFontManagerCreateFontDescriptorsFromURL(url as CFURL) as? [CTFontDescriptor])?.first
        return d.flatMap { CTFontDescriptorCopyAttribute($0, kCTFontNameAttribute) as? String }
    }

    func font(size: CGFloat, bold isBold: Bool) -> Font {
        if let name = isBold ? bold : regular { return .custom(name, fixedSize: size) }
        return .system(size: size, weight: isBold ? .bold : .regular)
    }
}

/// Mounts the widget layer (`RustCanvasPluginHost.native`) above the canvas.
struct NativeOverlay: UIViewRepresentable {
    let layer: RustCanvasNativeLayer
    func makeUIView(context: Context) -> RustCanvasNativeLayer { layer }
    func updateUIView(_ view: RustCanvasNativeLayer, context: Context) {}
}

/// Lets the host reach the touch layer (to cancel its fingers).
final class TouchHandle {
    weak var view: TouchView?
}

/// A transparent view over the canvas that forwards raw touches: one `(id, phase, point)` per finger and
/// event, the id stable from the finger's down to its up. No gesture recognizers: Rust decides what
/// the fingers mean (tap, scroll, drag, long press, pinch).
struct TouchSurface: UIViewRepresentable {
    let handle: TouchHandle
    var onTouch: (UInt32, PointerPhase, CGPoint) -> Void

    func makeUIView(context: Context) -> TouchView {
        let v = TouchView()
        handle.view = v
        return v
    }
    func updateUIView(_ view: TouchView, context: Context) { view.onTouch = onTouch }
}

final class TouchView: UIView {
    var onTouch: (UInt32, PointerPhase, CGPoint) -> Void = { _, _, _ in }
    private var ids: [ObjectIdentifier: UInt32] = [:]
    private var nextId: UInt32 = 0

    init() {
        super.init(frame: .zero)
        isMultipleTouchEnabled = true
        backgroundColor = .clear
    }
    required init?(coder: NSCoder) { fatalError() }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        for t in touches {
            ids[ObjectIdentifier(t)] = nextId
            onTouch(nextId, .down, t.location(in: self))
            nextId &+= 1
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        for t in touches {
            if let id = ids[ObjectIdentifier(t)] { onTouch(id, .move, t.location(in: self)) }
        }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        for t in touches {
            if let id = ids.removeValue(forKey: ObjectIdentifier(t)) { onTouch(id, .up, t.location(in: self)) }
        }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        for t in touches {
            if let id = ids.removeValue(forKey: ObjectIdentifier(t)) { onTouch(id, .cancel, .zero) }
        }
    }

    /// Ends every finger that is down (the system took the touches over).
    func cancelAll() {
        for id in ids.values { onTouch(id, .cancel, .zero) }
        ids.removeAll()
    }
}

/// Window-level gestures the canvas cannot see: a swipe in from the left screen edge (system back) and
/// pointer / trackpad scrolling (wheel). The recognizers live on the window (a SwiftUI background gets no
/// touches) and do not cancel the canvas's own touches.
struct WindowGestures: UIViewRepresentable {
    var onBack: () -> Void
    var onWheel: (CGPoint, CGFloat, CGFloat) -> Void

    func makeUIView(context: Context) -> GestureView { GestureView() }
    func updateUIView(_ view: GestureView, context: Context) {
        view.onBack = onBack
        view.onWheel = onWheel
    }
}

final class GestureView: UIView, UIGestureRecognizerDelegate {
    var onBack: () -> Void = {}
    var onWheel: (CGPoint, CGFloat, CGFloat) -> Void = { _, _, _ in }
    /// A plain pan that only receives touches landing within `edgeWidth` of the left edge:
    /// `UIScreenEdgePanGestureRecognizer` never begins for touches the simulator or UI tests synthesize.
    private static let edgeWidth: CGFloat = 24
    private lazy var edge: UIPanGestureRecognizer = {
        let g = UIPanGestureRecognizer(target: self, action: #selector(edged(_:)))
        g.maximumNumberOfTouches = 1
        g.cancelsTouchesInView = false
        g.delegate = self
        return g
    }()
    /// Only scroll events (mouse wheel, trackpad), never touches.
    private lazy var wheel: UIPanGestureRecognizer = {
        let g = UIPanGestureRecognizer(target: self, action: #selector(scrolled(_:)))
        g.allowedScrollTypesMask = .all
        g.allowedTouchTypes = []
        g.cancelsTouchesInView = false
        return g
    }()

    override func willMove(toWindow window: UIWindow?) {
        for g in [edge, wheel] { g.view?.removeGestureRecognizer(g) }
        window?.addGestureRecognizer(edge)
        window?.addGestureRecognizer(wheel)
    }

    func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        touch.location(in: nil).x < GestureView.edgeWidth
    }

    func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool { true }

    /// Released after moving right, mostly horizontally: back.
    @objc private func edged(_ g: UIPanGestureRecognizer) {
        let t = g.translation(in: nil)
        if g.state == .ended && t.x > 60 && t.x > abs(t.y) { onBack() }
    }

    /// The pan's translation is where the content went; Rust wants where to scroll to, so it is negated.
    @objc private func scrolled(_ g: UIPanGestureRecognizer) {
        guard g.state == .began || g.state == .changed else { return }
        let t = g.translation(in: nil)
        g.setTranslation(.zero, in: nil)
        onWheel(g.location(in: nil), -t.x, -t.y)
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
