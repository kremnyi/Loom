#if LOOM_PORTABLE
import Foundation
import LoomCompiler
import LoomCore
@testable import LoomNavigation
@_spi(LoomDesktop) @testable import LoomUI
import XCTest

final class PressTargetTests: XCTestCase {
    private final class Surface: TestSurface, LoomViewSurface {
        var pulses: [String] = []

        func pulse(_ element: Element, since: TimeInterval) { pulses.append("\(element.style.id) \(since)") }
    }

    private static let source = """
    state lit = ""
    state off = false
    VStack(alignment: .leading, spacing: 0) {
        ZStack(alignment: .trailing) {
            Rect().frame(width: 30, height: 40).onTap {}.id("child")
        }.frame(width: 120, height: 40).onTap {}.id("body")
        Rect().frame(width: 120, height: 20).onTap {}.disabled(off).windowPointerPress().id("judged")
        if lit != "" { Rect().frame(width: 120, height: 20).id(lit) }
    }
    """

    private let context = LoomUIContext(theme: .light, localize: { $0 })
    private let window = LoomViewWindow(size: CGSize(width: 200, height: 200))
    private var view: LoomView!

    override func setUpWithError() throws {
        LoomView.makeSurface = { Surface($0) }
        view = LoomView(document: try LoomCompiler.compile(Self.source), context: context, frame: CGRect(x: 10, y: 10, width: 120, height: 60), trust: .app)
        window.root.addSubview(view)
    }

    override func tearDown() { LoomView.makeSurface = nil }

    func testTheRulesOfTheHostOutliveItsDocument() throws {
        view.preservesPointerFocus = { $0.y > 20 }
        view.update(context: context, document: try LoomCompiler.compile(Self.source + "\nstate next = 1"))
        XCTAssertEqual(view.preservesPointerFocus?(CGPoint(x: 0, y: 30)), true)
    }

    func testAFocusPulseReachesAnElementThatJustCame() throws {
        view.pulseFocus(id: "row", since: 5)
        view.runtime.set("lit", .string("row"))
        view.pulseFocus(id: "row", since: 7)
        XCTAssertEqual((view.surface as? Surface)?.pulses, ["row 7.0"])
    }

    func testAPulseGoesToTheFlashAndBackOnTheSpringOfTheSlides() throws {
        for (passed, share) in [(0, 0), (0.05, 0.23223), (0.1, 0.54478), (0.25, 0.94203), (0.5, 1), (0.75, 0.94203), (0.9, 0.54478), (0.95, 0.23223)] {
            XCTAssertEqual(try XCTUnwrap(LoomRevealMotion.pulse(from: 0, at: passed)), 0.5 * share, accuracy: 0.0001, "\(passed)")
            XCTAssertEqual(try XCTUnwrap(LoomRevealMotion.pulse(from: 1, at: passed)), 1 - 0.5 * share, accuracy: 0.0001, "\(passed)")
        }
        XCTAssertEqual(LoomRevealMotion.pulse(from: 0.2, at: -3), 0.2)
        XCTAssertNil(LoomRevealMotion.pulse(from: 0, at: 1))
    }
}
#endif
