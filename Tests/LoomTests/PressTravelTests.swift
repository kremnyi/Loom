import LoomCore
import XCTest

final class PressTravelTests: XCTestCase {
    private let start = CGPoint(x: 40, y: 60)

    private func point(_ dx: CGFloat, _ dy: CGFloat) -> CGPoint {
        CGPoint(x: start.x + dx, y: start.y + dy)
    }

    func testAPressThatDoesNotMoveIsNoDrag() {
        XCTAssertFalse(LoomPressTravel.reaches(start, from: start, threshold: 0))
        XCTAssertTrue(LoomPressTravel.reaches(point(0.5, 0), from: start, threshold: 0))
        XCTAssertFalse(LoomPressTravel.reaches(point(.nan, 0), from: start, threshold: 0))
    }

    func testTheThresholdMayBeNegativeHugeOrTiny() {
        XCTAssertTrue(LoomPressTravel.reaches(point(4, 0), from: start, threshold: -5))
        XCTAssertFalse(LoomPressTravel.reaches(CGPoint(x: 1e160, y: 0), from: .zero, threshold: 1e200))
        XCTAssertFalse(LoomPressTravel.reaches(CGPoint(x: 1e-201, y: 0), from: .zero, threshold: 1e-200))
    }

    func testALongPressStaysNearTheStartOnBothAxes() {
        XCTAssertFalse(LoomPressTravel.isStill(point(2.5, 0), from: start))
        XCTAssertTrue(LoomPressTravel.isStill(point(2, -2), from: start))
    }
}
