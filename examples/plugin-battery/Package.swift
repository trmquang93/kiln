// swift-tools-version:5.9
import PackageDescription

// Swift half of kiln-plugin-battery. SwiftPM needs this file at the repo root; the sources live in ios/.
// The app overrides the KilnPluginKit dependency with its own copy (`kiln plugin add` wires that up).
let package = Package(
    name: "KilnBattery",
    platforms: [.iOS(.v15), .macOS(.v13)],
    products: [.library(name: "KilnBattery", targets: ["KilnBattery"])],
    dependencies: [.package(url: "https://github.com/kiln-rs/KilnPluginKit.git", from: "0.1.0")],
    targets: [
        .target(
            name: "KilnBattery",
            dependencies: [.product(name: "KilnPluginKit", package: "KilnPluginKit")],
            path: "ios/Sources/KilnBattery"
        )
    ]
)
