import XCTest
import LoomCore

final class LoomSwipeTrackerTests: XCTestCase {
    func testOnlyAnActiveHorizontalAncestorConsumesTheSwipe() {
        final class Item: LoomHorizontalScrollConsumer {
            var parent: Item?
            var enabled = false
            func consumesHorizontalScroll(atWindowPoint point: CGPoint) -> Bool { enabled && point.x > 0 }
        }
        let child = Item(), parent = Item()
        child.parent = parent
        parent.enabled = true
        XCTAssertTrue(LoomSwipeTracker.isConsumed(at: CGPoint(x: 1, y: 0), startingAt: child, parent: \.parent))
        XCTAssertFalse(LoomSwipeTracker.isConsumed(at: .zero, startingAt: child, parent: \.parent))
        XCTAssertFalse(LoomSwipeTracker.isConsumed(at: .zero, startingAt: parent.parent, parent: \.parent))
    }

    func testFingerDeltaFollowsScrollDirectionAndLayoutDirection() {
        XCTAssertEqual(LoomSwipeTracker.fingerDelta(scrollingDeltaX: 5, inverted: true, rightToLeft: false), 5)
        XCTAssertEqual(LoomSwipeTracker.fingerDelta(scrollingDeltaX: 5, inverted: false, rightToLeft: false), -5)
        XCTAssertEqual(LoomSwipeTracker.fingerDelta(scrollingDeltaX: 5, inverted: true, rightToLeft: true), -5)
        XCTAssertTrue(LoomSwipeTracker.begins(scrollingDeltaX: 3, scrollingDeltaY: 0))
        XCTAssertFalse(LoomSwipeTracker.begins(scrollingDeltaX: 3, scrollingDeltaY: 1))
        XCTAssertFalse(LoomSwipeTracker.begins(scrollingDeltaX: 0, scrollingDeltaY: 0))
    }

    func testTheFirstMoveStartsAtZeroAndLaterMovesAccumulateTowardTheDirection() {
        var back = LoomSwipeTracker(fingerDelta: 4, at: 0)
        XCTAssertEqual(back.direction, .back)
        back.track(fingerDelta: 4, at: 0.01)
        XCTAssertTrue(back.moved)
        XCTAssertEqual(back.distance, 0)
        back.track(fingerDelta: 30, at: 0.02)
        back.track(fingerDelta: -10, at: 0.03)
        XCTAssertEqual(back.distance, 20)

        var forward = LoomSwipeTracker(fingerDelta: -4, at: 0)
        XCTAssertEqual(forward.direction, .forward)
        forward.track(fingerDelta: -4, at: 0.01)
        forward.track(fingerDelta: -30, at: 0.02)
        XCTAssertEqual(forward.distance, 30)
        forward.settle(at: 12)
        XCTAssertEqual(forward.distance, 12)
    }

    func testFinishingPreservesTravelAndAbortingNeverCommits() {
        var swipe = LoomSwipeTracker(fingerDelta: 2, at: 0)
        XCTAssertEqual(swipe.phase, .began)
        swipe.track(fingerDelta: 2, at: 0.01)
        swipe.track(fingerDelta: 140, at: 0.02)
        XCTAssertEqual(swipe.phase, .changed)
        let finished = swipe.ending(width: 400, at: 0.03, cancelled: false, flings: true)
        XCTAssertEqual(finished.phase, .committed)
        XCTAssertEqual(finished.distance, 140)
        var cancelled = swipe.aborted
        cancelled.track(fingerDelta: 60, at: 0.04)
        cancelled.settle(at: 10)
        XCTAssertEqual(cancelled.distance, 140)
        XCTAssertEqual(cancelled.ending(width: 400, at: 0.05, cancelled: false, flings: true).phase, .cancelled)
        XCTAssertEqual(swipe.ending(width: 400, at: 0.03, cancelled: true, flings: true).phase, .cancelled)
    }

    func testDistancePastAQuarterCommitsAndACancelNeverFlings() {
        var swipe = LoomSwipeTracker(fingerDelta: 4, at: 0)
        swipe.track(fingerDelta: 4, at: 0.2)
        swipe.track(fingerDelta: 210, at: 0.4)
        XCTAssertTrue(swipe.shouldCommit(width: 800, at: 0.41, cancelled: false, flings: true))
        XCTAssertFalse(swipe.shouldCommit(width: 800, at: 0.41, cancelled: true, flings: true))
        XCTAssertTrue(swipe.shouldCommit(width: 800, at: 0.41, cancelled: true, flings: false))
        swipe.settle(at: 150)
        XCTAssertFalse(swipe.shouldCommit(width: 800, at: 0.41, cancelled: false, flings: false))
    }

    func testAFastShortSwipeFlingsOnlyRightAfterItsLastMove() {
        var swipe = LoomSwipeTracker(fingerDelta: 4, at: 0)
        swipe.track(fingerDelta: 4, at: 0.008)
        swipe.track(fingerDelta: 30, at: 0.016)
        swipe.track(fingerDelta: 30, at: 0.024)
        XCTAssertEqual(swipe.distance, 60)
        XCTAssertGreaterThan(swipe.velocity, LoomSwipeTracker.flingMinimumVelocity)
        XCTAssertTrue(swipe.shouldCommit(width: 800, at: 0.03, cancelled: false, flings: true))
        XCTAssertFalse(swipe.shouldCommit(width: 800, at: 0.2, cancelled: false, flings: true))
        XCTAssertFalse(swipe.shouldCommit(width: 800, at: 0.03, cancelled: false, flings: false))
    }

    func testFlingProjectsIntoTheRequestedDirectionAndRequiresAStage() {
        for sign: CGFloat in [-1, 1] {
            var swipe = LoomSwipeTracker(fingerDelta: sign * 4, at: 0)
            swipe.track(fingerDelta: sign * 4, at: 0.008)
            swipe.track(fingerDelta: sign * 30, at: 0.016)
            swipe.track(fingerDelta: sign * 30, at: 0.024)
            XCTAssertTrue(swipe.shouldCommit(width: 800, at: 0.03, cancelled: false, flings: true))
            XCTAssertFalse(swipe.shouldCommit(width: 0, at: 0.03, cancelled: false, flings: false))
            XCTAssertFalse(swipe.shouldCommit(width: 800, at: 0.03, cancelled: true, flings: true))
        }
    }

    func testAPauseResetsTheVelocity() {
        var swipe = LoomSwipeTracker(fingerDelta: 4, at: 0)
        swipe.track(fingerDelta: 4, at: 0.008)
        swipe.track(fingerDelta: 40, at: 0.016)
        swipe.track(fingerDelta: 1, at: 0.5)
        XCTAssertEqual(swipe.velocity, 0)
        XCTAssertFalse(swipe.shouldCommit(width: 800, at: 0.51, cancelled: false, flings: true))
    }
}
