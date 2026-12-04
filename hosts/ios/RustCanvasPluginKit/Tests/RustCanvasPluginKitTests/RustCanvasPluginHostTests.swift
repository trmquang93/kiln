import XCTest
@testable import RustCanvasPluginKit

/// A stand-in for the app's Rust `UiApp`: counts every call the host makes into it.
final class FakeApp: RustCanvasPluginApp {
    var registered: [RustCanvasNativeDecl] = []
    var problems: [String] = []
    var queue: [RustCanvasCall] = []
    var delivered: [[RustCanvasEvent]] = []
    var takeCalls = 0

    func rustCanvasRegister(_ halves: [RustCanvasNativeDecl]) -> [String] {
        registered = halves
        return problems
    }
    func rustCanvasTakeCalls() -> [RustCanvasCall] {
        takeCalls += 1
        defer { queue = [] }
        return queue
    }
    func rustCanvasDeliver(_ events: [RustCanvasEvent]) { delivered.append(events) }
}

final class Echo: RustCanvasPlugin {
    let ns = "echo"
    let api: UInt32 = 4
    var ctx: RustCanvasContext?
    var seen: [String] = []
    func start(_ ctx: RustCanvasContext) { self.ctx = ctx }
    func call(_ c: RustCanvasCall) {
        seen.append(c.op)
        ctx?.reply(c.token, ["text": c.args["text"] as Any])
    }
}

final class RustCanvasPluginHostTests: XCTestCase {
    func testRegistersEveryLinkedHalfWithItsApiAndKeepsTheProblemsRustReturned() {
        let app = FakeApp()
        app.problems = ["plugin 'x': native half missing."]
        let host = RustCanvasPluginHost(app: app, plugins: [Echo()], omit: [])
        XCTAssertEqual(app.registered.map { "\($0.ns)=\($0.api)" }, ["echo=4"])
        XCTAssertEqual(host.problems, app.problems)
    }

    func testOmitLeavesAHalfOutOfTheHandshake() {
        let app = FakeApp()
        _ = RustCanvasPluginHost(app: app, plugins: [Echo()], omit: ["echo"])
        XCTAssertEqual(app.registered.count, 0)
    }

    func testIdleFramesMakeNoCallIntoRust() {
        let app = FakeApp()
        let host = RustCanvasPluginHost(app: app, plugins: [Echo()], omit: [])
        for _ in 0..<1000 { host.pump(0) }  // what the view does after each `status()` with calls == 0
        XCTAssertEqual(app.takeCalls, 0)
        XCTAssertEqual(host.takes, 0)
    }

    func testABurstIsOneTakeAndEveryCallReachesItsPlugin() {
        let app = FakeApp()
        let echo = Echo()
        let host = RustCanvasPluginHost(app: app, plugins: [echo], omit: [])
        app.queue = (1...3).map { RustCanvasCall(ns: "echo", op: "op\($0)", token: 0, json: "{}", bytes: Data()) }
        host.pump(3)
        XCTAssertEqual(app.takeCalls, 1)
        XCTAssertEqual(echo.seen, ["op1", "op2", "op3"])
    }

    func testRepliesFromAnyThreadAreDeliveredAndWakeTheHost() {
        let app = FakeApp()
        let echo = Echo()
        let host = RustCanvasPluginHost(app: app, plugins: [echo], omit: [])
        let woke = expectation(description: "wake")
        host.onWake = { woke.fulfill() }
        DispatchQueue.global().async { echo.ctx?.reply(7, ["text": "hi"]) }
        wait(for: [woke], timeout: 2)
        XCTAssertEqual(app.delivered.count, 1)
        XCTAssertEqual(app.delivered[0][0].json, #"{"text":"hi","token":7}"#)
    }

    func testEventsOfOneBurstAreDeliveredTogether() {
        let app = FakeApp()
        let echo = Echo()
        let host = RustCanvasPluginHost(app: app, plugins: [echo], omit: [])
        let woke = expectation(description: "wake")
        host.onWake = { woke.fulfill() }
        DispatchQueue.main.async {  // one main-thread turn: reply, event and a second event
            echo.ctx?.reply(7, ["text": "hi"])
            echo.ctx?.emit("ping", ["n": 1])
            echo.ctx?.emit("ping", ["n": 2])
        }
        wait(for: [woke], timeout: 2)
        XCTAssertEqual(app.delivered.count, 1, "one deliver per burst")
        XCTAssertEqual(app.delivered[0].map { $0.name }, ["reply", "ping", "ping"])
    }

    func testACallThatWantsAnAnswerForAMissingHalfIsFailedNotLeftPending() {
        let app = FakeApp()
        let host = RustCanvasPluginHost(app: app, plugins: [Echo()], omit: [])
        let woke = expectation(description: "wake")
        host.onWake = { woke.fulfill() }
        app.queue = [RustCanvasCall(ns: "ghost", op: "x", token: 5, json: "{}", bytes: Data())]
        host.pump(1)
        wait(for: [woke], timeout: 2)
        XCTAssertEqual(app.delivered[0][0].name, "fail")
        XCTAssertTrue(app.delivered[0][0].json.contains(#""token":5"#))
    }
}

final class RustCanvasGeometryTests: XCTestCase {
    private func slot(_ x: Double, _ y: Double, _ w: Double, _ h: Double, visible: (Double, Double, Double, Double)? = nil, live: Bool = true, alpha: Double = 1) -> RustCanvasSlot {
        let v = visible ?? (x, y, w, h)
        return RustCanvasSlot(id: "a", ns: "n", kind: "k", x: x, y: y, w: w, h: h, vx: v.0, vy: v.1, vw: v.2, vh: v.3, radius: 12, alpha: alpha, live: live, interactive: true)
    }

    func testAFullyVisibleSlotIsPlacedAtItsRectWithTheInnerViewAtTheOrigin() {
        let g = RustCanvasGeometry(slot(16, 287, 361, 240))
        XCTAssertFalse(g.hidden)
        XCTAssertTrue(g.outer == (16, 287, 361, 240))
        XCTAssertTrue(g.inner == (0, 0, 361, 240))
    }

    func testAScrolledSlotKeepsItsWholeViewAndClipsToTheVisiblePart() {
        // The top 100 pt are scrolled under a header: the view keeps its size, the outer wrapper shows the rest.
        let g = RustCanvasGeometry(slot(16, 40, 361, 240, visible: (16, 140, 361, 140)))
        XCTAssertTrue(g.outer == (16, 140, 361, 140))
        XCTAssertTrue(g.inner == (0, -100, 361, 240))
    }

    func testAnOutgoingOrScrolledOutSlotIsHidden() {
        XCTAssertTrue(RustCanvasGeometry(slot(0, 0, 10, 10, live: false)).hidden)
        XCTAssertTrue(RustCanvasGeometry(slot(0, 0, 10, 10, visible: (0, 0, 0, 0))).hidden)
        XCTAssertTrue(RustCanvasGeometry(slot(0, 0, 10, 10, alpha: 0)).hidden)
    }
}
