import XCTest

/// Drives either implementation (rustcanvas host or native SwiftUI) of the todo or 2048 app with the same
/// gestures and measures it. Pick the cell with environment variables passed through xcodebuild as
/// `TEST_RUNNER_RUSTCANVAS_APP=todo|game2048` and `TEST_RUNNER_RUSTCANVAS_IMPL=rustcanvas|native`.
/// Coordinates are points in the window, derived from the layout both apps share (16 pt padding,
/// 40/22 pt header, 48 pt field, 40 pt chips, 64 pt rows); `TOP` is the top safe-area inset.
final class PerfTests: XCTestCase {
    let appKind = ProcessInfo.processInfo.environment["RUSTCANVAS_APP"] ?? "todo"
    let impl = ProcessInfo.processInfo.environment["RUSTCANVAS_IMPL"] ?? "rustcanvas"
    let top: CGFloat = 59

    var bundleId: String { impl == "native" ? "io.github.trmquang93.rustcanvas.bench.native" : "io.github.trmquang93.rustcanvas.bench.\(appKind)" }

    func launchArgs(rows: Int) -> [String] {
        var a: [String] = []
        if appKind == "game2048" && impl == "native" { a += ["-screen", "game"] }
        if appKind == "todo" && rows > 0 { a += ["-rows", "\(rows)"] }
        return a
    }

    func makeApp(rows: Int) -> XCUIApplication {
        let app = XCUIApplication(bundleIdentifier: bundleId)
        app.launchArguments = launchArgs(rows: rows)
        return app
    }

    func at(_ app: XCUIApplication, _ x: CGFloat, _ y: CGFloat) -> XCUICoordinate {
        app.windows.firstMatch.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: x, dy: y))
    }

    func options(_ n: Int) -> XCTMeasureOptions {
        let o = XCTMeasureOptions()
        o.iterationCount = n
        o.invocationOptions = [.manuallyStart, .manuallyStop]
        return o
    }

    func metrics(_ app: XCUIApplication) -> [XCTMetric] {
        var m: [XCTMetric] = [XCTClockMetric(), XCTCPUMetric(application: app), XCTMemoryMetric(application: app)]
        if #available(iOS 26.0, *) { m.append(XCTHitchMetric(application: app)) }
        return m
    }

    /// Runs `body` as the measured region, launching a fresh app each iteration.
    func run(rows: Int, _ body: @escaping (XCUIApplication) -> Void) {
        let app = makeApp(rows: rows)
        measure(metrics: metrics(app), options: options(5)) {
            app.launch()
            sleep(2)
            startMeasuring()
            body(app)
            stopMeasuring()
            app.terminate()
        }
    }

    /// W1: ten seconds of nothing.
    func testW1Idle() throws {
        try XCTSkipIf(appKind != "todo")
        run(rows: 40) { _ in sleep(10) }
    }

    /// W2: ten fast swipes through a 1000-row list, one second apart.
    func testW2Fling() throws {
        try XCTSkipIf(appKind != "todo")
        run(rows: 1000) { app in
            for k in 0..<10 {
                let (a, b): (CGFloat, CGFloat) = k % 2 == 0 ? (700, 300) : (300, 700)
                self.at(app, 200, a).press(forDuration: 0.05, thenDragTo: self.at(app, 200, b), withVelocity: .fast, thenHoldForDuration: 0)
                sleep(1)
            }
        }
    }

    /// W3: type a title, add it, then toggle five rows.
    func testW3Interact() throws {
        try XCTSkipIf(appKind != "todo")
        run(rows: 1000) { app in
            self.at(app, 152, self.top + 114).tap()
            sleep(1)
            app.typeText("Buy oat milk")
            self.at(app, 337, self.top + 114).tap()
            usleep(500_000)
            self.at(app, 200, self.top + 30).tap() // dismiss the keyboard
            usleep(600_000)
            for k in 0..<5 {
                self.at(app, 100, self.top + 230 + 64 * CGFloat(k)).tap()
                usleep(400_000)
            }
        }
    }

    /// W4: twenty swipes on the 2048 board, 400 ms apart.
    func testW4Slide() throws {
        try XCTSkipIf(appKind != "game2048")
        run(rows: 0) { app in
            let (cx, cy, r): (CGFloat, CGFloat, CGFloat) = (196, 430, 100)
            let dirs: [(CGFloat, CGFloat, CGFloat, CGFloat)] = [(cx + r, cy, cx - r, cy), (cx, cy + r, cx, cy - r), (cx - r, cy, cx + r, cy), (cx, cy - r, cx, cy + r)]
            for k in 0..<20 {
                let d = dirs[k % 4]
                self.at(app, d.0, d.1).press(forDuration: 0.05, thenDragTo: self.at(app, d.2, d.3), withVelocity: .fast, thenHoldForDuration: 0)
                usleep(400_000)
            }
        }
    }

    /// W6: touch latency. Thirty taps on the Active / All filter chips (alternating, 0.7 s apart) with the
    /// TouchProbe compiled into both apps (`-touchprobe 1`); the app reports touch-up to commit times in ms
    /// through the accessibility label of the `touchprobe` view, reported here as the failure message `TOUCHPROBE <impl> <ms,ms,...>` (the only text of a test that reaches xcodebuild's log).
    func testW6Touch() throws {
        try XCTSkipIf(appKind != "todo")
        let app = XCUIApplication(bundleIdentifier: bundleId)
        app.launchArguments = ["-touchprobe", "1", "-rows", "40"]
        app.launch()
        sleep(2)
        for k in 0..<30 {
            at(app, k % 2 == 0 ? 200 : 70, top + 170).tap()
            usleep(700_000)
        }
        let probe = app.descendants(matching: .any)["touchprobe"].firstMatch
        XCTAssertTrue(probe.waitForExistence(timeout: 5))
        // xcodebuild does not forward a test's print(); a failure message reaches its log on every device and
        // simulator, so the result travels as one. The test is "failed" by design; touch_ios.py parses the line.
        XCTFail("TOUCHPROBE \(impl) \(probe.label)")
        app.terminate()
    }

    /// W5: cold start.
    func testW5ColdStart() throws {
        let app = makeApp(rows: 0)
        let o = XCTMeasureOptions()
        o.iterationCount = 5
        measure(metrics: [XCTApplicationLaunchMetric()], options: o) { app.launch() }
    }
}
