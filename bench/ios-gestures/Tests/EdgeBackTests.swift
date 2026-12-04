import XCTest

/// Real edge drags on the iOS simulator against the `counter` example (host made by
/// `bench/scripts/make-rustcanvas-host.sh counter`, bundle id below): Settings tab > Details, then a drag that
/// starts at the left screen edge. Launched with `-rustCanvasA11y 1` so the buttons are elements.
/// Screenshots (before / during / after) go to the folder in `TEST_RUNNER_EDGE_EVIDENCE` (default /tmp/edge-evidence).
///   TEST_RUNNER_EDGE_EVIDENCE=/tmp/x xcodebuild test -project bench/ios-gestures/GestureHarness.xcodeproj \
///     -scheme GestureHarness -only-testing:GestureUITests/EdgeBackTests -destination id=<udid>
final class EdgeBackTests: XCTestCase {
    let bundleId = "io.github.trmquang93.rustcanvas.bench.counter"
    let evidence = ProcessInfo.processInfo.environment["EDGE_EVIDENCE"] ?? "/tmp/edge-evidence"

    func shot(_ name: String) {
        try? FileManager.default.createDirectory(atPath: evidence, withIntermediateDirectories: true)
        try? XCUIScreen.main.screenshot().pngRepresentation.write(to: URL(fileURLWithPath: "\(evidence)/\(name).png"))
    }

    /// Counter at the Details screen.
    func atDetails() -> XCUIApplication {
        let app = XCUIApplication(bundleIdentifier: bundleId)
        app.launchArguments = ["-rustCanvasA11y", "1"]
        app.launch()
        let tab = app.buttons["Settings"]
        XCTAssertTrue(tab.waitForExistence(timeout: 15), app.debugDescription)
        tab.tap()
        let details = app.buttons["Details"]
        XCTAssertTrue(details.waitForExistence(timeout: 5))
        details.tap()
        XCTAssertTrue(app.buttons["‹ Back"].waitForExistence(timeout: 5), "on the Details screen")
        return app
    }

    /// Drags from the left edge to `to` (fraction of the width), holds there for `hold` seconds, takes the
    /// "during" picture in the middle of the hold, lets go.
    func edgeDrag(_ app: XCUIApplication, to: CGFloat, hold: TimeInterval, during name: String) {
        let from = app.coordinate(withNormalizedOffset: CGVector(dx: 0.004, dy: 0.5))
        let end = app.coordinate(withNormalizedOffset: CGVector(dx: to, dy: 0.5))
        DispatchQueue.global().asyncAfter(deadline: .now() + 0.6 + hold / 2) { self.shot(name) }
        from.press(forDuration: 0.1, thenDragTo: end, withVelocity: .slow, thenHoldForDuration: hold)
    }

    func testDraggingPastHalfwayGoesBackAndALittleSpringsBack() {
        let app = atDetails()
        shot("1-before")
        // Short: released at 25% of the width, the Details screen springs back.
        edgeDrag(app, to: 0.25, hold: 2.0, during: "2-during-short-drag")
        sleep(1)
        shot("3-after-short-drag")
        XCTAssertTrue(app.buttons["‹ Back"].exists, "still on Details after a short drag")
        // Long: released at 70%, it goes back to Settings.
        edgeDrag(app, to: 0.7, hold: 2.0, during: "4-during-long-drag")
        sleep(1)
        shot("5-after-long-drag")
        XCTAssertFalse(app.buttons["‹ Back"].exists, "back on Settings after a long drag")
        XCTAssertTrue(app.buttons["Details"].exists)
    }

    func testAScrollOrTapAwayFromTheEdgeDoesNotGoBack() {
        let app = atDetails()
        // A rightward drag that starts well inside the screen is not a back drag.
        let from = app.coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0.5))
        from.press(forDuration: 0.1, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.8, dy: 0.5)))
        sleep(1)
        shot("6-inner-drag")
        XCTAssertTrue(app.buttons["‹ Back"].exists)
        // The on-screen Back button still works.
        app.buttons["‹ Back"].tap()
        XCTAssertTrue(app.buttons["Details"].waitForExistence(timeout: 3))
    }
}
