// swift-tools-version:5.9
import PackageDescription

// Swift half of kiln-webview. SwiftPM needs this file at the repo root; the sources live in ios/.
// The app overrides the KilnPluginKit dependency with its own copy (`kiln plugin add` wires that up).
let package = Package(
    name: "KilnWebview",
    platforms: [.iOS(.v15), .macOS(.v13)],
    products: [.library(name: "KilnWebview", targets: ["KilnWebview"])],
    dependencies: [.package(url: "https://github.com/kiln-rs/KilnPluginKit.git", from: "0.1.0")],
    targets: [
        .target(
            name: "KilnWebview",
            dependencies: [.product(name: "KilnPluginKit", package: "KilnPluginKit")],
            path: "ios/Sources/KilnWebview"
        )
    ]
)
