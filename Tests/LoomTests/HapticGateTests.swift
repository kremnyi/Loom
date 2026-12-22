import LoomCore
import XCTest

final class HapticGateTests: XCTestCase {
    func testBudgetFollowsTrust() {
        for trust in LoomTrust.allCases {
            XCTAssertEqual(LoomHapticBudget.of(trust), trust == .app ? .app : .plugin)
        }
    }

    func testCallsNeedARecentUserAction() {
        var gate = LoomHapticGate(budget: .plugin)
        XCTAssertFalse(gate.admitCall(directInput: true, actions: 0, actionAge: 0))
        XCTAssertFalse(gate.admitCall(directInput: false, actions: 1, actionAge: -0.1))
        XCTAssertFalse(gate.admitCall(directInput: false, actions: 1, actionAge: 2.001))
        XCTAssertTrue(gate.admitCall(directInput: false, actions: 1, actionAge: 2))
        XCTAssertTrue(gate.admitCall(directInput: true, actions: 1, actionAge: 30))
        XCTAssertEqual(gate.refusedCalls, 3)
    }

    func testCallsPerActionResetWithTheNextAction() {
        var gate = LoomHapticGate(budget: .plugin)
        let first = (0..<6).map { _ in gate.admitCall(directInput: true, actions: 1, actionAge: 0) }
        XCTAssertEqual(first, [true, true, true, true, false, false])
        XCTAssertTrue(gate.admitCall(directInput: true, actions: 2, actionAge: 0))
        XCTAssertEqual(gate.refusedCalls, 2)

        var app = LoomHapticGate(budget: .app)
        XCTAssertTrue((0..<100).allSatisfy { _ in app.admitCall(directInput: false, actions: 0, actionAge: 100) })
    }

    func testTapsPerSecondSlideAndSurviveAClockThatGoesBack() {
        var gate = LoomHapticGate(budget: .plugin)
        for i in 0..<8 { XCTAssertTrue(gate.admitTap(at: 100 + Double(i) * 0.1)) }
        XCTAssertFalse(gate.admitTap(at: 100.9))
        XCTAssertTrue(gate.admitTap(at: 101))
        XCTAssertFalse(gate.admitTap(at: 101.05))
        XCTAssertTrue(gate.admitTap(at: 5))
        XCTAssertEqual(gate.performed, 10)
        XCTAssertEqual(gate.refusedTaps, 2)
    }

    func testPatternDelaysKeepTheMinimumGap() {
        let steps = LoomHapticGate.steps(.list([.int(30), .string("alignment"), .string("levelChange"), .int(5), .int(5), .string("generic"),
                                                .double(100), .bool(true), .string("alignment")]), budget: .plugin)
        XCTAssertEqual(steps.map { ($0.delay * 1000).rounded() }, [30, 50, 70, 170])
        XCTAssertEqual(steps.map(\.kind), [.alignment, .levelChange, .generic, .alignment])
    }

    func testPatternsStopAtTheTapAndTimeLimits() {
        let many = Value.list(Array(repeating: .string("generic"), count: 40))
        XCTAssertEqual(LoomHapticGate.steps(many, budget: .plugin).count, 8)
        XCTAssertEqual(LoomHapticGate.steps(many, budget: .app).count, 16)
        let late = LoomHapticGate.steps(.list([.string("generic"), .int(700), .string("generic"), .int(700), .string("generic"), .string("generic")]), budget: .plugin)
        XCTAssertEqual(late.map(\.delay), [0, 0.7])
    }

    func testBadPausesAreIgnoredOrClamped() {
        let steps = LoomHapticGate.steps(.list([.double(.nan), .double(.infinity), .int(-400), .string("generic"),
                                                .double(-.infinity), .double(.nan), .int(99999), .string("generic")]), budget: .plugin)
        XCTAssertEqual(steps.map(\.delay), [0, 1])
        XCTAssertTrue(LoomHapticGate.steps(.string("generic"), budget: .plugin).isEmpty)
        XCTAssertTrue(LoomHapticGate.steps(.list([.int(10)]), budget: .plugin).isEmpty)
    }

    func testUnknownNamesAreGeneric() {
        XCTAssertEqual(LoomHapticKind(name: nil), .generic)
        XCTAssertEqual(LoomHapticKind(name: "buzz"), .generic)
        for kind in LoomHapticKind.allCases { XCTAssertEqual(LoomHapticKind(name: kind.rawValue), kind) }
        XCTAssertEqual(LoomHapticTiming(rawValue: "drawCompleted"), .drawCompleted)
    }
}
