import XCTest

/// Drives either implementation (kiln host or native SwiftUI) of the todo or 2048 app with the same
/// gestures and measures it. Pick the cell with environment variables passed through xcodebuild as
/// `TEST_RUNNER_KILN_APP=todo|game2048` and `TEST_RUNNER_KILN_IMPL=kiln|native`.
/// Coordinates are points in the window, derived from the layout both apps share (16 pt padding,
/// 40/22 pt header, 48 pt field, 40 pt chips, 64 pt rows); `TOP` is the top safe-area inset.
final class PerfTests: XCTestCase {
    let appKind = ProcessInfo.processInfo.environment["KILN_APP"] ?? "todo"
    let impl = ProcessInfo.processInfo.environment["KILN_IMPL"] ?? "kiln"
    let top: CGFloat = 59

    var bundleId: String { impl == "native" ? "dev.kiln.bench.native" : "dev.kiln.bench.\(appKind)" }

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

    /// W5: cold start.
    func testW5ColdStart() throws {
        let app = makeApp(rows: 0)
        let o = XCTMeasureOptions()
        o.iterationCount = 5
        measure(metrics: [XCTApplicationLaunchMetric()], options: o) { app.launch() }
    }
}
