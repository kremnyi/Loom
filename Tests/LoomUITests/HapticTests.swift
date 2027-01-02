import AppKit
import XCTest
@testable import LoomCompiler
@testable import LoomCore
@testable import LoomUI

private final class RecordingHapticPerformer: LoomHapticPerformer {
    var played: [(LoomHapticKind, LoomHapticTiming)] = []

    func perform(_ kind: LoomHapticKind, timing: LoomHapticTiming) {
        played.append((kind, timing))
    }

    var kinds: [LoomHapticKind] { played.map(\.0) }
}

final class HapticTests: XCTestCase {
    private var performer = RecordingHapticPerformer()
    private var scheduled: [(Double, () -> Void)] = []
    private var savedPerformer: LoomHapticPerformer?
    private var savedSchedule: ((Double, @escaping () -> Void) -> Void)?

    override func setUp() {
        super.setUp()
        performer = RecordingHapticPerformer()
        scheduled = []
        savedPerformer = LoomHaptics.performer
        savedSchedule = LoomHaptics.schedule
        LoomHaptics.performer = performer
        LoomHaptics.schedule = { [unowned self] delay, work in self.scheduled.append((delay, work)) }
        LoomHaptics.presentedOverride = true
    }

    override func tearDown() {
        if let savedPerformer { LoomHaptics.performer = savedPerformer }
        if let savedSchedule { LoomHaptics.schedule = savedSchedule }
        LoomHaptics.presentedOverride = nil
        super.tearDown()
    }

    private let source = """
    import haptic
    state n = 0
    on tap(kind) { haptic.tap(kind) }
    on burst(times) { for i in range(times) { haptic.tap("generic") } }
    on drawn() { haptic.tap("alignment", "drawCompleted") }
    on rhythm(steps) { haptic.pattern(steps) }
    Text("\\(n)")
    """

    private func make(trust: LoomTrust = .untrusted) throws -> LoomMacPageView {
        return try rendered(source, width: 200, height: 100, trust: trust)
    }

    private func runScheduled() {
        let work = scheduled.sorted { $0.0 < $1.0 }
        scheduled = []
        for (_, run) in work { run() }
    }

    func testAppDocumentsNeedNoUserAction() throws {
        let view = try make(trust: .app)
        view.handle("burst", [.int(40)])
        XCTAssertEqual(performer.played.count, LoomHapticBudget.app.tapsPerSecond)
        let plugin = try make(trust: .app)
        plugin.hapticBudget = .plugin
        plugin.handle("tap", [.string("generic")])
        XCTAssertEqual(performer.played.count, LoomHapticBudget.app.tapsPerSecond, "a host can hold an app-trust view to the add-on budget")
    }

    @available(macOS 14.0, *)
    func testADirectPageOfTheAppPlaysTapsAndPatterns() throws {
        let app = LoomApplicationPage(id: "haptic", document: try LoomCompiler.compile(source), context: LoomUIContext(theme: .light, localize: { $0 }), initialState: [:],
                                      frame: CGRect(x: 0, y: 0, width: 200, height: 100), trust: .app)
        defer { app.page?.close() }
        XCTAssertTrue(app.platformView is LoomMacPageView)
        app.startSources()
        app.handle("tap", [.string("levelChange")])
        app.handle("drawn")
        XCTAssertEqual(performer.kinds, [.levelChange, .alignment])
        XCTAssertEqual(performer.played.last?.1, .drawCompleted)
        app.handle("rhythm", [.list([.string("generic"), .int(40), .string("alignment")])])
        runScheduled()
        XCTAssertEqual(performer.kinds, [.levelChange, .alignment, .generic, .alignment])
        LoomHaptics.presentedOverride = false
        app.handle("tap", [.string("generic")])
        XCTAssertEqual(performer.played.count, 4)
    }

    func testNothingPlaysWhileTheViewIsNotPresented() throws {
        let view = try make()
        LoomHaptics.presentedOverride = nil
        view.session.handle("tap", [.string("generic")], directInput: true)
        view.session.handle("rhythm", [.list([.string("generic"), .int(40), .string("generic")])], directInput: true)
        XCTAssertTrue(performer.played.isEmpty, "a view outside a window or an inactive app plays nothing")
        XCTAssertTrue(scheduled.isEmpty)
    }
}
