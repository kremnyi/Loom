import Foundation
import XCTest
import LoomGeometry

final class SpinnerBlurGeometryTests: XCTestCase {
    func testSpinnerFinFollowsTheShorterSide() {
        for size in [CGSize(width: 64, height: 128), CGSize(width: 128, height: 64)] {
            let fin = SpinnerDrawing.fin(for: size)
            XCTAssertEqual(fin.start, CGPoint(x: 0, y: 15))
            XCTAssertEqual(fin.end, CGPoint(x: 0, y: 27))
            XCTAssertEqual(fin.lineWidth, 5.5)
            XCTAssertEqual(fin.stepAngle, CGFloat.pi / 6, accuracy: 0.000001)
        }
    }

    func testSpinnerAlphaDecaysAroundTheTurn() {
        XCTAssertEqual(SpinnerDrawing.alpha(at: 0, phase: 0), 1)
        XCTAssertEqual(SpinnerDrawing.alpha(at: 11, phase: 1), 1)
        XCTAssertEqual(SpinnerDrawing.alpha(at: 1, phase: 0), 0.85, accuracy: 0.000001)
    }

    func testBlurStopsAreNormalisedAndOrdered() {
        let stops = LoomVariableBlurMask.stops
        XCTAssertEqual(stops.count, 90)
        XCTAssertEqual(stops.map(\.location), stops.map(\.location).sorted())
        XCTAssertEqual(stops.first?.alpha, 1)
        XCTAssertEqual(stops.last?.alpha, 0)
        XCTAssertEqual(stops.first?.location, 0)
        XCTAssertEqual(stops.last?.location, 1)
    }

    func testBottomFadeSitsUnderTheSolidPart() {
        let frames = LoomVariableBlurMask.frames(size: CGSize(width: 1, height: 100), height: 100, edgeSize: 40, fade: .bottom)
        XCTAssertEqual(frames.solid, CGRect(x: 0, y: 0, width: 1, height: 60))
        XCTAssertEqual(frames.gradient, CGRect(x: 0, y: 60, width: 1, height: 40))
        XCTAssertEqual(frames.start, CGPoint(x: 0, y: 60))
        XCTAssertEqual(frames.end, CGPoint(x: 0, y: 100))
    }

    func testTopFadeSitsOverTheSolidPartAndRunsBackwards() {
        let frames = LoomVariableBlurMask.frames(size: CGSize(width: 1, height: 100), height: 200, edgeSize: 40, fade: .top)
        XCTAssertEqual(frames.gradient, CGRect(x: 0, y: 0, width: 1, height: 20))
        XCTAssertEqual(frames.solid, CGRect(x: 0, y: 20, width: 1, height: 80))
        XCTAssertEqual(frames.start, CGPoint(x: 0, y: 20))
        XCTAssertEqual(frames.end, CGPoint(x: 0, y: 0))
    }

    func testBlurEdgeIsLimitedToTheMask() {
        let size = CGSize(width: 1, height: 30)
        for fade in [LoomVariableBlurMask.Fade.bottom, .top] {
            let tall = LoomVariableBlurMask.frames(size: size, height: 30, edgeSize: 90, fade: fade)
            XCTAssertEqual(tall.gradient.height, 30)
            XCTAssertEqual(tall.solid.height, 0)
            let flat = LoomVariableBlurMask.frames(size: CGSize(width: 1, height: 0), height: 0, edgeSize: 90, fade: fade)
            XCTAssertEqual(flat.gradient.height, 0)
            XCTAssertEqual(flat.solid.height, 0)
        }
    }
}
