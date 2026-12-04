// swift-tools-version:5.9
import PackageDescription

/// Native side of rustcanvas's plugin channel: the `RustCanvasPlugin` protocol, `RustCanvasPluginHost` (pumps calls and
/// events between Rust and the plugins) and the native halves of the built-in plugins. No app logic.
/// The core files build on macOS too, so `swift test` runs without a simulator.
let package = Package(
    name: "RustCanvasPluginKit",
    platforms: [.iOS(.v15), .macOS(.v13)],
    products: [.library(name: "RustCanvasPluginKit", targets: ["RustCanvasPluginKit"])],
    targets: [
        .target(name: "RustCanvasPluginKit"),
        .testTarget(name: "RustCanvasPluginKitTests", dependencies: ["RustCanvasPluginKit"]),
    ]
)
