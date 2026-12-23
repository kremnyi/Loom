import Foundation
import LoomCoreAnimation
import XCTest

final class GlideFollowKeyframeTests: XCTestCase {
    func testKinksInOneSegmentFollowTheDirectionOfTravel() {
        let path = LoomGlideFollow.keyframes(times: [0, 1], offsets: [100, 0], kinks: [25, 75], base: 0) { $0 }
        XCTAssertEqual(path.times, [0, 0.25, 0.75, 1])
        XCTAssertEqual(path.values, [100, 75, 25, 0])
    }

    func testAShorterInputLimitsThePath() {
        let path = LoomGlideFollow.keyframes(times: [0, 1, 2], offsets: [0, 10], kinks: [], base: 0) { $0 }
        XCTAssertEqual(path.times, [0, 1])
        XCTAssertEqual(path.values, [0, 10])
        XCTAssertTrue(LoomGlideFollow.keyframes(times: [], offsets: [1], kinks: [0], base: 0) { $0 }.values.isEmpty)
    }

    func testAnInstalledPathMatchesWithinItsTolerance() {
        func matches(_ times: [TimeInterval], _ values: [CGFloat]) -> Bool {
            LoomGlideFollow.matches(times: times, values: values, base: 10, installedTimes: [0, 1], positions: [10, 30])
        }
        XCTAssertTrue(matches([0, 1.0000001], [0, 20.0005]))
        XCTAssertFalse(matches([0, 1.001], [0, 20]))
        XCTAssertFalse(matches([0, 1], [0, 20.01]))
        XCTAssertFalse(matches([0], [0, 20]))
        XCTAssertFalse(matches([0, 1], [0]))
    }
}
