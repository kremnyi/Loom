import AppKit
import XCTest
import LoomNavigation

final class LoomSwipeTrackerTests: XCTestCase {
    func testScrollEventsDriveTheSwipeInBothLayoutDirections() throws {
        func wheel(dx: Int32, dy: Int32 = 0, phase: Int64) throws -> NSEvent {
            let cg = try XCTUnwrap(CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 2, wheel1: dy, wheel2: dx, wheel3: 0))
            cg.setIntegerValueField(.scrollWheelEventIsContinuous, value: 1)
            cg.setIntegerValueField(.scrollWheelEventScrollPhase, value: phase)
            return try XCTUnwrap(NSEvent(cgEvent: cg))
        }
        let direction = LoomNavigationStage.rightToLeft
        defer { LoomNavigationStage.rightToLeft = direction }
        for rightToLeft in [false, true] {
            LoomNavigationStage.rightToLeft = rightToLeft
            let began = try wheel(dx: 8, phase: 1)
            XCTAssertNil(LoomSwipeTracker(try wheel(dx: 8, phase: 2), inverted: true))
            XCTAssertNil(LoomSwipeTracker(try wheel(dx: 8, dy: 3, phase: 1), inverted: true))
            let swipe = try XCTUnwrap(LoomSwipeTracker(began, inverted: true))
            let finger = LoomSwipeTracker.fingerDelta(scrollingDeltaX: began.scrollingDeltaX, inverted: true, rightToLeft: rightToLeft)
            XCTAssertEqual(swipe.direction, finger > 0 ? .back : .forward)
            let first = try XCTUnwrap(swipe.advanced(by: try wheel(dx: 8, phase: 2), inverted: true, width: 400, flings: false))
            let second = try XCTUnwrap(first.advanced(by: try wheel(dx: 120, phase: 2), inverted: true, width: 400, flings: false))
            XCTAssertGreaterThan(second.distance, 100)
            XCTAssertEqual(second.advanced(by: try wheel(dx: 0, phase: 4), inverted: true, width: 400, flings: false)?.phase, .committed)
            XCTAssertNil(second.advanced(by: began, inverted: true, width: 400, flings: false))
            XCTAssertEqual(second.advanced(by: nil, inverted: true, width: 400, flings: false)?.phase, .cancelled)
        }
    }

    func testPreloadedStackShowsOnlyTheFinalPageWithoutMotion() {
        let root = NSObject(), first = NSObject(), second = NSObject(), last = NSObject()
        let navigation = LoomNavigationController(root: root)
        navigation.push(second)
        navigation.push(contentsOf: []) { _ in XCTFail("An empty batch cannot change the display") }
        var displayed: [NSObject] = []
        let disabled = CATransaction.disableActions()
        navigation.push(contentsOf: [first, second, first, last]) { page in
            XCTAssertTrue(CATransaction.disableActions())
            XCTAssertEqual(navigation.screens, [root, second, first, last])
            displayed.append(page)
        }
        XCTAssertEqual(CATransaction.disableActions(), disabled)
        XCTAssertEqual(displayed, [last])
        XCTAssertTrue(navigation.pop() === last)
        XCTAssertTrue(navigation.pop() === first)
        XCTAssertTrue(navigation.pop() === second)
        XCTAssertNil(navigation.pop())
    }

    func testStackAndInteractiveTransitionCommitFromTheTrackedDistance() {
        let root = NSObject(), child = NSObject()
        let navigation = LoomNavigationController(root: root)
        navigation.push(child)
        var swipe = LoomSwipeTracker(fingerDelta: 5, at: 0)
        swipe.track(fingerDelta: 5, at: 0.01)
        swipe.track(fingerDelta: 160, at: 0.02)
        let frame = LoomNavigationStage.swipePosition(delta: swipe.distance, width: 480, activeX: 0, previousX: -160, fullSlide: false)
        swipe.settle(at: frame.position)
        XCTAssertTrue(swipe.shouldCommit(width: 480, at: 0.03, cancelled: false, flings: true))
        let plan = LoomTransitionPlan(isPush: false, geometry: LoomStageGeometry(width: 480), incoming: .init(), outgoing: .init(),
                                      outgoingX: frame.position, interactiveX: frame.previous)
        XCTAssertEqual(plan.incomingFrom, frame.previous)
        XCTAssertEqual(plan.outgoingTo, 480)
        XCTAssertTrue(navigation.pop() === child)
        XCTAssertNil(navigation.pop())
        XCTAssertTrue(navigation.screens.first === root)
    }
}
