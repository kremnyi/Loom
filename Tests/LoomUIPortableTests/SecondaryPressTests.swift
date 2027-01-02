#if LOOM_PORTABLE
import Foundation
import LoomCompiler
import LoomCore
@testable import LoomNavigation
@testable import LoomUI
import XCTest

final class SecondaryPressTests: XCTestCase {
    private final class Catcher: LoomHostView {
        var points: [CGPoint] = []
        override func rightMouseDown(with event: LoomInputEvent) { points.append(event.locationInWindow) }
    }

    private final class Surface: TestSurface, LoomViewSurface {
        var asks: ((CGPoint) -> Bool)?
        func opensMenu(at point: CGPoint) -> Bool? { asks?(point) }
    }

    private let window = LoomViewWindow(size: CGSize(width: 200, height: 200))
    private let parent = Catcher(frame: CGRect(x: 10, y: 20, width: 180, height: 180))

    private func view(_ source: String) throws -> LoomView {
        window.root.addSubview(parent)
        let view = LoomView(document: try LoomCompiler.compile(source), context: LoomUIContext(theme: .light, localize: { $0 }), frame: CGRect(x: 0, y: 0, width: 100, height: 100), trust: .app)
        parent.addSubview(view)
        return view
    }

    private func press(_ host: LoomHostView, _ x: CGFloat, _ y: CGFloat) {
        host.rightMouseDown(with: InputEventStub(.secondaryDown, at: CGPoint(x: x + 10, y: y + 20)))
    }

    func testAPlainHostPassesTheSecondaryPressOn() {
        window.root.addSubview(parent)
        let inner = LoomHostView(frame: CGRect(x: 0, y: 0, width: 50, height: 50)), next = Catcher(frame: .zero)
        parent.addSubview(inner)
        press(inner, 5, 6)
        XCTAssertEqual(parent.points, [CGPoint(x: 15, y: 26)])
        inner.nextResponder = next
        press(inner, 5, 6)
        XCTAssertEqual([parent.points.count, next.points.count], [1, 1])
    }

    func testTheHostAnswersBeforeTheDocument() throws {
        let makeSurface = LoomView.makeSurface
        LoomView.makeSurface = { Surface($0) }
        defer { LoomView.makeSurface = makeSurface }
        let view = try view("Rect()"), surface = try XCTUnwrap(view.surface as? Surface)
        var points: [CGPoint] = [], asked: [CGPoint] = [], takes = true, opens = true
        surface.asks = { [unowned view] point in
            XCTAssertNotNil(view.menuEvent)
            asked.append(point)
            return opens
        }
        view.onHostSecondaryPointer = { points.append($1); return takes }
        press(view, 30, 40)
        XCTAssertEqual(points, [CGPoint(x: 30, y: 40)])
        XCTAssertEqual(asked, [])
        takes = false
        press(view, 30, 40)
        XCTAssertEqual(asked, [CGPoint(x: 30, y: 40)])
        XCTAssertNil(view.menuEvent)
        XCTAssertEqual(parent.points, [])
        opens = false
        press(view, 30, 40)
        XCTAssertEqual(parent.points, [CGPoint(x: 40, y: 60)])
    }

    func testAViewThatLeavesSpeakingToItsSubviewsHidesItsElements() throws {
        let view = try view("Text(\"Hidden\")")
        XCTAssertFalse(view.hidesElementsFromAccessibility)
        view.usesAppKitAccessibility = true
        XCTAssertTrue(view.hidesElementsFromAccessibility)
        XCTAssertFalse(view.isAccessibilityHidden)
        view.usesAppKitAccessibility = false
        view.hideFromAccessibility()
        XCTAssertTrue(view.hidesElementsFromAccessibility)
    }
}
#endif
