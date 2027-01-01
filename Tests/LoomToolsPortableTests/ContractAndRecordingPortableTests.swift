import Foundation
import XCTest
import LoomCompiler
@_spi(LoomTools) import LoomCore
@_spi(LoomDesktop) @testable import LoomTools

final class ContractAndRecordingPortableTests: XCTestCase {
    func testARecordingGuardsItsScreenAndReplaysThroughRust() throws {
        let sensitive = try LoomCompiler.compile("meta sensitive = true\nText(\"Secret\")")
        XCTAssertThrowsError(try LoomRecordingTrace<Int>(document: sensitive, seconds: 10, live: false))
        let document = try LoomCompiler.compile("state n = 1\nstate label = \"Bob\"\non advance() { n = n + 1 }\nText(label)")
        for seconds in [0, 61] {
            XCTAssertThrowsError(try LoomRecordingTrace<Int>(document: document, seconds: seconds, live: false))
        }
        let trace = try LoomRecordingTrace<Int>(document: document, seconds: 60, live: false)
        let session = try StubTestScreen(document, scenario: LoomScenario(), size: CGSize(width: 320, height: 240))
        let runtime = session.runtime
        try trace.attach(to: runtime)
        XCTAssertTrue(trace.isAttached(to: runtime))
        XCTAssertThrowsError(try trace.attach(to: runtime))
        let rows: [[String: Any]] = [["kind": "text", "text": "Bob", "depth": 0, "frame": [0, 0, 120, 20]]]
        for step in 1...2 {
            runtime.handle("advance")
            trace.capture(size: CGSize(width: 320, height: 240), slots: runtime.slots, scroll: step, scrollKey: nil, rows: rows)
        }
        XCTAssertEqual(trace.frames.map(\.scroll), [1, 2])
        trace.detach()
        XCTAssertFalse(trace.isAttached(to: runtime))
        let last = try trace.replay(index: -1, recording: false) { _, _ in (rows, rows) }
        XCTAssertEqual(last["matched"] as? Bool, true)
        XCTAssertEqual((last["state"] as? [String: Any])?["n"] as? Int, 3)
        let prior = try trace.replay(direction: "back", anonymize: true, recording: false) { _, _ in (rows, rows) }
        XCTAssertEqual((prior["state"] as? [String: Any])?["label"] as? String, "xxx")
        XCTAssertEqual(Set((prior["tree"] as? [[String: Any]])?.first?.keys.map { $0 } ?? []), ["kind", "frame", "depth"])
        XCTAssertTrue(FileManager.default.fileExists(atPath: try trace.export(to: temporaryFolder())))
    }

    func testFailedCaptureDrainsInputAndOversizedInputCountsAsDropped() throws {
        let document = try LoomCompiler.compile("Text(\"Hello\")")
        let trace = try LoomRecordingTrace<Int>(document: document, seconds: 1, live: false)
        let session = try StubTestScreen(document, scenario: LoomScenario(), size: .zero)
        try trace.attach(to: session.runtime)
        session.runtime.traceInput?("input", "old", [])
        let rejected = Array(repeating: ["frame": Array(repeating: 0, count: 4000)], count: 501)
        trace.capture(size: .zero, slots: [], scroll: nil, scrollKey: nil, rows: rejected)
        XCTAssertEqual(trace.summary(recording: true)["dropped"] as? Int, 1)
        let deep = (0..<60).reduce(Value.null) { item, _ in .list([item]) }
        session.runtime.traceInput?("input", "deep", [deep])
        XCTAssertEqual(trace.summary(recording: true)["dropped"] as? Int, 2)
        session.runtime.traceInput?("input", "new", [])
        trace.capture(size: .zero, slots: [], scroll: nil, scrollKey: nil, rows: [])
        let result = try trace.replay(recording: true) { _, _ in ([], []) }
        XCTAssertEqual((result["events"] as? [[String: Any]])?.compactMap { $0["name"] as? String }, ["new"])
        XCTAssertEqual(trace.summary(recording: true)["dropped"] as? Int, 2)
    }

    func testSharedContractsValidationRecordingAndPreviewAssembly() throws {
        let dir = try temporaryFolder()

        try Data(#"{"name":"Kit","contracts":"versioned.json","libraries":[]}"#.utf8).write(to: dir.appendingPathComponent(LoomHostProfileFile.fileName))
        try Data(#"{"version":1,"contracts":{"Btn":{"component":"RealBtn","family":"test","version":1,"summary":"","parameters":[],"events":{},"ids":[],"roles":[],"sample":""}}}"#.utf8).write(to: dir.appendingPathComponent("versioned.json"))
        let loaded = try LoomHostProfileFile.load(dir)
        XCTAssertEqual(loaded.previewContracts["Btn"]?.name, "RealBtn")
        XCTAssertEqual(loaded.contractNames, ["Btn"])

        let doc = try LoomCompiler.compile(#"""
        state n = 0
        on bump() { n = n + 1 }
        Text("\(n)").id("count")
        """#)
        let runtime = try XCTUnwrap(LoomHeadlessPage.open(document: doc, trust: .app))
        LoomTestState.disableTimers(on: runtime)
        XCTAssertNil(runtime.developerTimerClock?(.after, 1.0, {}))
        XCTAssertNil(runtime.developerAwaitClock?(1.0, {}))

        let registry = LoomLibraries()
        registry.declare(LoomLibrary(name: "demo", summary: "", functions: [LoomFunction("ping", [], kind: .action, summary: "")]))
        var fired = false
        registry.implementAction("demo.ping") { _, _ in fired = true }
        let actionDoc = try LoomCompiler.compile("import demo\nButton(\"Go\") { demo.ping() }", libraries: registry)
        let stubbed = LoomLibraries().merged(with: registry)
        LoomTestState.stubActions(in: stubbed, for: actionDoc, registry: registry)
        stubbed.callAction("demo.ping", [], LoomCall(send: { _, _ in }))
        XCTAssertFalse(fired)

        let trace = try LoomRecordingTrace<Int>(document: doc, seconds: 30, live: false)
        let recSession = try StubTestScreen(doc, scenario: LoomScenario())
        try trace.attach(to: recSession.runtime)
        trace.capture(size: CGSize(width: 200, height: 100), slots: recSession.runtime.slots, scroll: nil, scrollKey: nil, rows: [["kind": "text", "id": "count", "text": "0", "depth": 0, "frame": [0, 0, 40, 20]]])
        trace.detach()
        let replayed = try trace.replay(index: -1, recording: false) { _, _ in
            ([["kind": "text", "id": "count", "text": "0", "depth": 0, "frame": [0, 0, 40, 20]]], [["kind": "text", "id": "count", "frame": [0, 0, 40, 20], "depth": 0]])
        }
        XCTAssertEqual(replayed["matched"] as? Bool, true)

        XCTAssertThrowsError(try LoomPreviewSheet.assemble([LoomPreviewSheet.Candidate](), capture: { _, _, _ in
            LoomPreviewSheet.CapturedTile(image: 0, pixels: .init(width: 10, height: 10), label: "a", rows: [])
        }, compose: { _, _ in Data([1]) }))
        let candidate = LoomPreviewSheet.Candidate(source: "", skin: "builtin", scenario: LoomScenario(), label: "a", scale: 1)
        XCTAssertThrowsError(try LoomPreviewSheet.assemble([candidate], capture: { _, c, _ in
            LoomPreviewSheet.CapturedTile(image: 0, pixels: .init(width: 10, height: 10), label: c.label, rows: [])
        }, compose: { _, _ in nil }))
        let assembled = try LoomPreviewSheet.assemble([candidate], capture: { _, c, _ in
            LoomPreviewSheet.CapturedTile(image: 0, pixels: .init(width: 10, height: 10), label: c.label, rows: [])
        }, compose: { _, _ in Data([1, 2, 3]) })
        XCTAssertEqual((assembled["variants"] as? [[String: Any]])?.count, 1)
    }
}
