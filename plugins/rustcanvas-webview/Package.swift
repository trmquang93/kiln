// swift-tools-version:5.9
import PackageDescription

// Swift half of rustcanvas-webview. SwiftPM needs this file at the repo root; the sources live in ios/.
// The app overrides the RustCanvasPluginKit dependency with its own copy (`rustcanvas plugin add` wires that up).
let package = Package(
    name: "RustCanvasWebview",
    platforms: [.iOS(.v15), .macOS(.v13)],
    products: [.library(name: "RustCanvasWebview", targets: ["RustCanvasWebview"])],
    dependencies: [.package(url: "https://github.com/rustcanvas-rs/RustCanvasPluginKit.git", from: "0.1.0")],
    targets: [
        .target(
            name: "RustCanvasWebview",
            dependencies: [.product(name: "RustCanvasPluginKit", package: "RustCanvasPluginKit")],
            path: "ios/Sources/RustCanvasWebview"
        )
    ]
)
