import AppKit
import XCTest
@testable import LoomCompiler
@testable import LoomCore
@testable import LoomCoreAnimation
@testable import LoomUI

final class FramePacingTests: LoomUITestCase {
    override func tearDown() {
        LoomFramePacing.mode = .auto
        LoomFramePacing.systemCapped = false
        super.tearDown()
    }

    func testModeSettings() {
        XCTAssertEqual(LoomFrameRateMode(setting: "auto"), .auto)
        XCTAssertEqual(LoomFrameRateMode(setting: "60"), .fixed(60))
        XCTAssertEqual(LoomFrameRateMode(setting: "120"), .native)
        XCTAssertEqual(LoomFrameRateMode(setting: "NATIVE"), .native)
        XCTAssertEqual(LoomFrameRateMode(setting: "40"), .fixed(40))
        XCTAssertEqual(LoomFrameRateMode(setting: "24"), .fixed(24))
        XCTAssertEqual(LoomFrameRateMode(setting: "10"), .fixed(10))
        XCTAssertNil(LoomFrameRateMode(setting: "fast"))
        XCTAssertNil(LoomFrameRateMode(setting: nil))
    }

    private func makeView(source: String = #"Rect().frame(height: 100)"#) throws -> LoomMacPageView {
        let view = try openPage(source, width: 300, height: 400, encoded: true)
        shown(view)
        view.frameClock.visibilityOverride = true
        return view
    }

    func testModeAndSystemChangesBumpTheGenerationARunningClockChecks() throws {
        guard #available(macOS 14.0, *) else { return }
        let view = try makeView()
        let stop = view.frameClock.add(maxFps: 0, fast: true) { _ in }
        defer { stop() }
        let clock = try XCTUnwrap(view.frameClock)
        XCTAssertTrue(clock.isRunning)
        let high = Float(view.window?.screen?.maximumFramesPerSecond ?? 60) >= LoomFramePacing.pacedScreenRate
        var generation = LoomFramePacing.generation
        LoomFramePacing.mode = .fixed(60)
        XCTAssertNotEqual(LoomFramePacing.generation, generation)
        generation = LoomFramePacing.generation
        LoomFramePacing.mode = .fixed(60)
        XCTAssertEqual(LoomFramePacing.generation, generation)
        clock.refresh()
        XCTAssertEqual(clock.rateDivisor, high ? 2 : 1)
        LoomFramePacing.mode = .native
        LoomFramePacing.systemCapped = true
        clock.refresh()
        XCTAssertEqual(clock.rateDivisor, 1)
        LoomFramePacing.mode = .auto
        clock.refresh()
        XCTAssertEqual(clock.rateDivisor, high ? 2 : 1)
        LoomFramePacing.systemCapped = false
        clock.refresh()
        XCTAssertEqual(clock.rateDivisor, 1)
    }
}
