// swift-tools-version:5.9
import PackageDescription

/// Native side of kiln's plugin channel: the `KilnPlugin` protocol, `KilnPluginHost` (pumps calls and
/// events between Rust and the plugins) and the native halves of the built-in plugins. No app logic.
/// The core files build on macOS too, so `swift test` runs without a simulator.
let package = Package(
    name: "KilnPluginKit",
    platforms: [.iOS(.v15), .macOS(.v13)],
    products: [.library(name: "KilnPluginKit", targets: ["KilnPluginKit"])],
    targets: [
        .target(name: "KilnPluginKit"),
        .testTarget(name: "KilnPluginKitTests", dependencies: ["KilnPluginKit"]),
    ]
)
