import XCTest

/// Real two-finger pinch on the iOS simulator against the `gestures` example (host made by
/// `bench/scripts/make-rustcanvas-host.sh gestures`, bundle id below). The app is launched with
/// `-rustCanvasA11y 1`, so the card's readout ("Zoom 1.50x  Turn 0°  Taps 0") is an accessibility element
/// the test reads and pinches. Screenshots go to the folder in `TEST_RUNNER_PINCH_EVIDENCE` (default /tmp/pinch-evidence).
///   TEST_RUNNER_PINCH_EVIDENCE=/tmp/x xcodebuild test -project bench/ios-gestures/GestureHarness.xcodeproj \
///     -scheme GestureHarness -destination id=<udid>
final class PinchTests: XCTestCase {
    let bundleId = "io.github.trmquang93.rustcanvas.bench.gestures"
    let evidence = ProcessInfo.processInfo.environment["PINCH_EVIDENCE"] ?? "/tmp/pinch-evidence"

    func shot(_ name: String) {
        try? FileManager.default.createDirectory(atPath: evidence, withIntermediateDirectories: true)
        try? XCUIScreen.main.screenshot().pngRepresentation.write(to: URL(fileURLWithPath: "\(evidence)/\(name).png"))
    }

    func launch() -> (XCUIApplication, XCUIElement) {
        let app = XCUIApplication(bundleIdentifier: bundleId)
        app.launchArguments = ["-rustCanvasA11y", "1"]
        app.launch()
        let readout = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Zoom '")).firstMatch
        XCTAssertTrue(readout.waitForExistence(timeout: 15), "the card readout is on screen")
        return (app, readout)
    }

    /// Zoom and turn numbers of the readout label.
    func values(_ readout: XCUIElement) -> (zoom: Double, turn: Double, taps: Int) {
        let l = readout.label
        let nums = l.split(whereSeparator: { !"0123456789.-".contains($0) }).compactMap { Double($0) }
        XCTAssertEqual(nums.count, 3, "readout: \(l)")
        return (nums[0], nums[1], Int(nums[2]))
    }

    func waitForLabelChange(_ readout: XCUIElement, from old: String) {
        let gone = expectation(for: NSPredicate(format: "label != %@", old), evaluatedWith: readout)
        wait(for: [gone], timeout: 5)
    }

    func testPinchOutZoomsTheCardAndPinchInShrinksIt() {
        let (_, readout) = launch()
        XCTAssertEqual(values(readout).zoom, 1.0, accuracy: 0.001)
        shot("1-before")
        let start = readout.label
        readout.pinch(withScale: 2.0, velocity: 1.0)
        waitForLabelChange(readout, from: start)
        let out = values(readout)
        shot("3-after-pinch-out")
        XCTAssertGreaterThan(out.zoom, 1.4, "pinch out zoomed the card: \(readout.label)")
        let mid = readout.label
        readout.pinch(withScale: 0.5, velocity: -1.0)
        waitForLabelChange(readout, from: mid)
        let back = values(readout)
        shot("4-after-pinch-in")
        XCTAssertLessThan(back.zoom, out.zoom * 0.8, "pinch in shrank it: \(readout.label)")
    }

    func testScrollAndTapStillWorkThroughTheRawTouchLayer() {
        let (app, readout) = launch()
        let top = readout.frame.minY
        // One finger drag on the card scrolls the page (a scroll area owns it, no pinch region).
        let from = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.42))
        from.press(forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.34)))
        XCTAssertLessThan(readout.frame.minY, top - 20, "the page scrolled")
        XCTAssertEqual(values(readout).zoom, 1.0, accuracy: 0.001, "a one finger drag did not pinch")
        shot("5-scrolled")
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.34)).press(forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)))
        // A tap on a row still reaches Rust.
        let row = app.buttons["Row 0"]
        if row.waitForExistence(timeout: 3) { row.tap() } else { app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap() }
        let start = readout.label
        if values(readout).taps == 0 { waitForLabelChange(readout, from: start) }
        XCTAssertEqual(values(readout).taps, 1)
    }
}
