import AppKit
import XCTest
@testable import LoomCompiler
@testable import LoomCore
@testable import LoomUI

final class HitShapeTests: XCTestCase {
    private func view(_ source: String) throws -> LoomMacPageView {
        let view = try openPage(source, width: 200, height: 200, trust: .app, encoded: true)
        let window = makeWindow(view)
        addTeardownBlock { window.close() }
        view.updateNow()
        return view
    }

    private func click(_ view: LoomMacPageView, _ p: CGPoint) throws {
        view.mouseDown(with: event(view, .leftMouseDown, p))
        view.mouseUp(with: event(view, .leftMouseUp, p))
        view.updateNow()
    }

    private func value(_ view: LoomMacPageView, _ name: String) -> Value? { view.runtime.value(of: name) }

    private final class StripeLayer: LoomHostedHitShape {
        let layer = CALayer()
        var taken: ClosedRange<CGFloat> = 40 ... 60
        func update(_ element: LoomMediaSlot, size: CGSize, scale: CGFloat, space: CGColorSpace, theme: LoomTheme) {}
        func takesPointer(at point: CGPoint) -> Bool { taken.contains(point.x) }
    }

    func testAHostedLayerShapesItsMediaHitArea() throws {
        let stripe = StripeLayer()
        let view = try view("""
        state below = 0
        state pressed = 0
        ZStack(alignment: .topLeading) {
            Rect().frame(width: 200, height: 200).onTap { below += 1 }
            Media("stripe").frame(width: 200, height: 200).margin(leading: 20).onTap { pressed += 10 }
        }
        """)
        view.hostedLayers = { $0.image == "stripe" ? stripe : nil }
        view.updateNow()
        try click(view, CGPoint(x: 70, y: 100))
        XCTAssertEqual(value(view, "pressed"), .int(10))
        XCTAssertEqual(value(view, "below"), .int(0))
        try click(view, CGPoint(x: 50, y: 100))
        try click(view, CGPoint(x: 150, y: 100))
        XCTAssertEqual(value(view, "below"), .int(2))
        stripe.taken = 100 ... 140
        try click(view, CGPoint(x: 150, y: 100))
        XCTAssertEqual(value(view, "pressed"), .int(20))
        XCTAssertEqual(value(view, "below"), .int(2))
    }
}
