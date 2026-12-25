import Foundation
import LoomCore
import LoomGeometry
import XCTest

final class ChartFrameTests: XCTestCase {
    private let bounds = CGRect(x: 0, y: 0, width: 301, height: 338)

    private func options(loading: Bool = false, error: String = "") -> ChartOptions {
        var options = ChartOptions()
        options.loading = loading
        options.error = error
        return options
    }

    func testAnErrorStandsBeforeTheLoadingPictureAndBothBeforeThePlot() {
        XCTAssertEqual(options().stage, .plot)
        XCTAssertEqual(options(loading: true).stage, .skeleton)
        XCTAssertEqual(options(error: "Offline").stage, .error)
        XCTAssertEqual(options(loading: true, error: "Offline").stage, .error)
    }

    func testTheSpokenTextFollowsTheStage() {
        func spoken(_ options: ChartOptions) -> String { ChartAccessibility(options: options, type: .line, seriesCount: 2).value }
        XCTAssertEqual(spoken(options()), "line, 2 series")
        XCTAssertEqual(spoken(options(loading: true)), "Loading")
        XCTAssertEqual(spoken(options(loading: true, error: "Offline")), "Offline")
    }

    func testAnErrorStandsInTheMiddleOnWholePoints() {
        XCTAssertEqual(ChartErrorLayout.maxWidth(in: bounds), 269)
        XCTAssertEqual(ChartErrorLayout.labelFrame(in: bounds, size: CGSize(width: 60, height: 17)), CGRect(x: 120, y: 160, width: 60, height: 17))
        XCTAssertEqual(ChartErrorLayout.labelFrame(in: bounds, size: CGSize(width: 400, height: 18)), CGRect(x: 16, y: 160, width: 269, height: 18))
    }

    func testThePlotIsCutBesideItsEdgePointsAndAboveItsTopLine() {
        let plot = ChartHoverState.plotRect(in: bounds, header: true)
        XCTAssertEqual(plot, CGRect(x: 16, y: 40, width: 269, height: 263))
        XCTAssertEqual(ChartHoverState.plotClip(plot), CGRect(x: 0, y: 39, width: 301, height: 265))
    }

    func testTheZoomButtonIsAPillWithTheInkOfItsStyle() {
        var options = ChartOptions()
        XCTAssertEqual(ChartHeaderLayout.buttonRadius, 13)
        XCTAssertEqual(ChartHeaderLayout(options: options).zoomInk, "text")
        options.style = .classic
        XCTAssertEqual(ChartHeaderLayout(options: options).zoomInk, "accent")
    }

    func testTheShineCrossesTheLoadingPictureOnceInItsDuration() {
        XCTAssertEqual(ChartSkeletonGradient.duration, 1.35)
        XCTAssertEqual(ChartSkeletonGradient.start.bends, [-1, -0.5, 0])
        XCTAssertEqual(ChartSkeletonGradient.still.bends, [0, 0.5, 1])
        XCTAssertEqual(ChartSkeletonGradient.end.bends, [1, 1.5, 2])
        for (time, middle) in [(0, -0.5), (0.3375, 0), (0.675, 0.5), (1.0125, 1), (1.35, -0.5), (14.175, 0.5)] {
            XCTAssertEqual(ChartSkeletonGradient(at: time).bends[1], middle, accuracy: 1e-9, "\(time)")
        }
    }

    func testTheLoadingPictureStandsStillWithoutMotion() {
        var options = ChartOptions()
        options.skeletonSeries = 3
        func layout(reduceMotion: Bool) -> ChartSkeletonLayout { ChartSkeletonLayout(size: bounds.size, options: options, isDark: false, reduceMotion: reduceMotion) }
        XCTAssertEqual(layout(reduceMotion: false).seriesCount, 3)
        XCTAssertTrue(layout(reduceMotion: false).animated)
        XCTAssertFalse(layout(reduceMotion: true).animated)
        options.animated = false
        XCTAssertFalse(layout(reduceMotion: false).animated)
    }
}
