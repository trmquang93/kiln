import SwiftUI

/// The native SwiftUI baseline for the rustcanvas benchmark: the same todo and 2048 screens, built the
/// way an iOS developer would (ScrollView + LazyVStack, withAnimation), with the same constants.
/// Launch arguments: `-screen todo|game` (default todo), `-rows N` (todo rows, default 3).
@main
struct NativeBenchApp: App {
    var body: some Scene {
        WindowGroup {
            Root().preferredColorScheme(.light).onAppear { TouchProbe.install() }
        }
    }
}

enum Palette {
    static let bg = Color(hex: 0xFAF8EF)
    static let card = Color(hex: 0xEAE4D6)
    static let text = Color(hex: 0x3C3A32)
    static let muted = Color(hex: 0x8A8478)
    static let accent = Color(hex: 0xE8663A)
}

extension Color {
    init(hex: UInt32) {
        self.init(red: Double((hex >> 16) & 0xFF) / 255, green: Double((hex >> 8) & 0xFF) / 255, blue: Double(hex & 0xFF) / 255)
    }
}

struct Root: View {
    var body: some View {
        ZStack {
            Palette.bg.ignoresSafeArea()
            if UserDefaults.standard.string(forKey: "screen") == "game" {
                GameView()
            } else {
                TodoView(rows: UserDefaults.standard.integer(forKey: "rows"))
            }
        }
    }
}
