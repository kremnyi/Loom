import Foundation
import LoomCore
import LoomGeometry
import XCTest
@testable import LoomUI

final class LayerTransitionsTests: XCTestCase {
    func testCardFlipCurve() {
        let shades = (0...4).map { LoomCardFlipCurve.shade(at: Double($0) / 4) }
        let scales = (0...4).map { LoomCardFlipCurve.scale(at: Double($0) / 4) }
        XCTAssertEqual(shades[0], 0, accuracy: 1e-6)
        XCTAssertEqual(shades[2], LoomCardFlipCurve.maximumShade, accuracy: 1e-6)
        XCTAssertEqual(shades[4], 0, accuracy: 1e-6)
        XCTAssertEqual(scales[0], 1, accuracy: 1e-6)
        XCTAssertEqual(scales[2], LoomCardFlipCurve.minimumScale, accuracy: 1e-6)
        XCTAssertEqual(scales[4], 1, accuracy: 1e-6)

        let outgoing = LoomCardFlipCurve.faceRotationAngles(isOutgoing: true)
        let incoming = LoomCardFlipCurve.faceRotationAngles(isOutgoing: false)
        XCTAssertEqual(outgoing.from, 0, accuracy: 1e-6)
        XCTAssertEqual(outgoing.to, .pi, accuracy: 1e-6)
        XCTAssertEqual(incoming.from, -.pi, accuracy: 1e-6)
        XCTAssertEqual(incoming.to, 0, accuracy: 1e-6)
    }

    func testRippleGeometryRadiusAndWaveFrame() {
        let bounds = LoomRect(x: 0, y: 0, width: 200, height: 40)
        XCTAssertEqual(LoomRippleGeometry.radius(from: LoomPoint(x: 30, y: 10), in: bounds), hypot(170, 30), accuracy: 1e-4)
        XCTAssertEqual(LoomRippleGeometry.radius(from: LoomPoint(x: 100, y: 20), in: bounds), hypot(100, 20), accuracy: 1e-4)
        XCTAssertNil(LoomRippleGeometry.waveFrame(from: .zero, in: LoomRect(x: 0, y: 0, width: 0, height: 40)))

        let wave = LoomRippleGeometry.waveFrame(from: LoomPoint(x: 100, y: 20), in: bounds)
        let expectedRadius = hypot(100.0, 20.0)
        XCTAssertEqual(wave?.width ?? 0, expectedRadius * 2, accuracy: 1e-4)
        XCTAssertEqual(wave?.height ?? 0, expectedRadius * 2, accuracy: 1e-4)
        XCTAssertEqual(wave?.origin.x ?? 0, 100 - expectedRadius, accuracy: 1e-4)
        XCTAssertEqual(wave?.origin.y ?? 0, 20 - expectedRadius, accuracy: 1e-4)
    }
}
