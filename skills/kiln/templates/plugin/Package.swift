// swift-tools-version:5.9
import PackageDescription

// Swift half of __NAME__. SwiftPM needs this file at the repo root; the sources live in ios/.
// The app overrides the KilnPluginKit dependency with its own copy (`kiln plugin add` wires that up).
let package = Package(
    name: "__SWIFT_PKG__",
    platforms: [.iOS(.v15), .macOS(.v13)],
    products: [.library(name: "__SWIFT_PKG__", targets: ["__SWIFT_PKG__"])],
    dependencies: [.package(url: "__KIT_URL__", from: "__KIT_VERSION__")],
    targets: [
        .target(
            name: "__SWIFT_PKG__",
            dependencies: [.product(name: "KilnPluginKit", package: "KilnPluginKit")],
            path: "ios/Sources/__SWIFT_PKG__"
        )
    ]
)
