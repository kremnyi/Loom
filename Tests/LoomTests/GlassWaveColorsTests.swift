import LoomCore
import XCTest

final class GlassWaveColorsTests: XCTestCase {
    private func mix(_ from: Double, _ to: Double, _ share: Double) -> Double { from + (to - from) * share }

    private func colors(_ first: Double) -> LoomGlassWaveColors<Double, Double> {
        var colors = LoomGlassWaveColors<Double, Double>()
        XCTAssertTrue(colors.change(to: [first], fades: true))
        XCTAssertFalse(colors.isFading, "the first colours are there at once")
        colors.show([first], mix: mix)
        return colors
    }

    func testOtherColorsFadeOver300MillisecondsFromWhatIsShown() {
        var wave = colors(0)
        XCTAssertFalse(wave.change(to: [0], fades: true))
        XCTAssertFalse(wave.isFading)
        XCTAssertTrue(wave.change(to: [1], fades: true))
        for step in 0 ..< 3 {
            wave.show([1], mix: mix)
            XCTAssertEqual(wave.shown[0], Double(step) / 6, accuracy: 1e-9)
            wave.advance(by: 0.05)
        }
        wave.show([1], mix: mix)
        XCTAssertEqual(wave.shown[0], 0.5, accuracy: 1e-9)
        XCTAssertTrue(wave.change(to: [3], fades: true))
        wave.show([3], mix: mix)
        XCTAssertEqual(wave.shown[0], 0.5, accuracy: 1e-9, "the next fade starts from the mixture")
        wave.advance(by: 0.15)
        wave.show([3], mix: mix)
        XCTAssertEqual(wave.shown[0], 1.75, accuracy: 1e-9)
        wave.advance(by: 0.14)
        XCTAssertTrue(wave.isFading)
        wave.advance(by: 0.02)
        XCTAssertFalse(wave.isFading)
        wave.show([3], mix: mix)
        XCTAssertEqual(wave.shown, [3])
    }

    func testAChangeWithoutAFadeIsThereAtOnceAndEndsTheFadeBefore() {
        var wave = colors(0)
        XCTAssertTrue(wave.change(to: [1], fades: true))
        XCTAssertTrue(wave.change(to: [2], fades: false))
        XCTAssertFalse(wave.isFading)
        wave.show([2], mix: mix)
        XCTAssertEqual(wave.shown, [2])
    }

    func testBothEndsTakeTheFirstColorAndWithoutOneTheForeground() {
        func ends(_ colors: [Value]) -> [ColorRef?] {
            LoomGlassWaveSpec(.record(["colors": .list(colors)])).ends(foreground: .token("ink"))
        }
        XCTAssertEqual(ends([.string("red"), .string("blue")]), [ColorRef(.string("red")), ColorRef(.string("blue"))])
        XCTAssertEqual(ends([.string("red")]), [ColorRef(.string("red")), ColorRef(.string("red"))])
        XCTAssertEqual(ends([.string("red"), .null]), [ColorRef(.string("red")), .token("ink")])
        XCTAssertEqual(ends([]), [.token("ink"), .token("ink")])
        XCTAssertNotEqual(ColorRef(.string("red")), ColorRef(.string("blue")))
    }

    func testTheFrontCrestIsOpaqueAndTheOnesBehindItAreFainter() {
        XCTAssertEqual(LoomGlassWaveSpec.strengths(disc: false), [0.35, 0.55, 1])
        XCTAssertEqual(LoomGlassWaveSpec.strengths(disc: true), [0.15, 0.3, 1])
    }
}
