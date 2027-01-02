#if LOOM_PORTABLE
import Foundation
import LoomCompiler
@testable import LoomCore
@testable import LoomNavigation
@testable import LoomUI
import XCTest

final class PortableDrawerTests: HeldMotionTestCase {
    private let window = LoomViewWindow(size: CGSize(width: 800, height: 500))
    private var root: LoomHostView { window.root }
    private var savedReduce = LoomDrawer.reducesMotion
    private var timers: [(id: Int, due: Double, fire: () -> Void)] = []
    private var timerCount = 0

    override func setUp() {
        super.setUp()
        savedReduce = LoomDrawer.reducesMotion
        LoomDrawer.reducesMotion = { false }
        LoomActionTimers.scheduleFactory = { [unowned self] _, delay, fire in
            timerCount += 1
            let id = timerCount
            timers.append((id, now + delay, fire))
            return { [weak self] in self?.timers.removeAll { $0.id == id } }
        }
    }

    override func pass(_ seconds: Double, steps: Int? = nil) {
        let end = now + seconds
        while let next = timers.filter({ $0.due <= end + 1e-9 }).min(by: { $0.due < $1.due }) {
            timers.removeAll { $0.id == next.id }
            super.pass(max(0, next.due - now))
            next.fire()
        }
        super.pass(max(0, end - now), steps: steps)
    }

    override func tearDown() {
        LoomActionTimers.scheduleFactory = nil
        for view in root.subviews { view.removeFromSuperview() }
        LoomDrawer.reducesMotion = savedReduce
        super.tearDown()
    }

    private func page(_ text: String = "Menu") throws -> LoomView {
        let document = try LoomCompiler.compile("state count = 0\nVStack { Text(\"\(text)\") }.fillWidth().fillHeight().background(.card)")
        return LoomView(document: document, frame: .zero, trust: .user, rendersInitially: false)
    }

    private func drawer(_ content: LoomView, _ curve: String? = "desktop", _ milliseconds: Double? = 200, rightToLeft: Bool = false) -> LoomDrawer {
        let drawer = LoomDrawer(content: content, motion: .named(curve, milliseconds: milliseconds))
        drawer.rightToLeft = rightToLeft
        return drawer
    }

    private func press(_ x: CGFloat, on drawer: LoomDrawer) {
        let event = HostEvent(.primaryDown, in: window, at: CGPoint(x: x, y: 100))
        drawer.view.hitTest(event.locationInWindow)?.deliver(event)
    }

    private func key(_ code: UInt16, _ modifiers: LoomModifierFlags = [], in other: LoomViewWindow? = nil) -> Bool {
        LoomView.input.deliver(HostEvent(.keyDown, in: other ?? window, key: code, modifiers: modifiers)) { _ in false }
    }

    func testReducedMotionOfTheSystemIsFollowed() throws {
        LoomDrawer.reducesMotion = savedReduce
        LoomView.input.reducesMotion = true
        defer { LoomView.input.reducesMotion = false }
        let drawer = drawer(try page())
        drawer.present(in: root)
        XCTAssertNil(drawer.content.layer?.animationKeys())
        drawer.removeImmediately()
    }

    func testAPressOutsideThePanelClosesAndOneInsideDoesNot() throws {
        let content = try page(), drawer = drawer(content)
        drawer.present(in: root)
        pass(0.21)
        press(100, on: drawer)
        XCTAssertFalse(drawer.isClosing)
        XCTAssertTrue(drawer.view.hitTest(CGPoint(x: 100, y: 100))?.isDescendant(of: content) == true)
        XCTAssertTrue(drawer.view.hitTest(CGPoint(x: 600, y: 100)) === drawer.view)
        press(600, on: drawer)
        XCTAssertTrue(drawer.isClosing)
        XCTAssertNil(drawer.view.hitTest(CGPoint(x: 600, y: 100)))
        XCTAssertNil(drawer.view.hitTest(CGPoint(x: 100, y: 100)))
    }

    func testAnOpenDrawerLivesUntilAnotherOneTakesItsPlace() throws {
        LoomDrawer.reducesMotion = { true }
        weak var first: LoomDrawer?
        var dismissed = 0
        try { () throws -> Void in
            let drawer = drawer(try page())
            drawer.onDismiss = { dismissed += 1 }
            drawer.present(in: root)
            first = drawer
        }()
        let shown = try XCTUnwrap(first?.view)
        XCTAssertTrue(LoomDrawer.hosting(shown) === first)
        XCTAssertEqual(shown.frame, root.bounds)
        let second = drawer(try page("Second"))
        second.present(in: root)
        XCTAssertNil(shown.superview)
        XCTAssertEqual(dismissed, 1)
        XCTAssertNil(first)
        XCTAssertTrue(second.view.superview === root)
        second.removeImmediately()
    }

    func testAClosingWindowStopsWatchingKeys() throws {
        let drawer = drawer(try page())
        drawer.present(in: root)
        XCTAssertTrue(key(0))
        drawer.view.removeFromSuperview()
        XCTAssertFalse(key(0))
    }

    func testDrawerMotionMoveUsesTheEnterCurveInsteadOfEaseOut() {
        let desktop = LoomHostView(frame: CGRect(x: 0, y: 0, width: 100, height: 100))
        let easeOut = LoomHostView(frame: CGRect(x: 0, y: 0, width: 100, height: 100))
        root.addSubview(desktop)
        root.addSubview(easeOut)
        let target = CGRect(x: 200, y: 0, width: 100, height: 100)
        LoomDrawerMotion.named("desktop", milliseconds: 200).move(desktop, to: target)
        LoomDrawerMotion.named("easeOut", milliseconds: 200).move(easeOut, to: target)
        pass(0.04)
        XCTAssertGreaterThan(desktop.shownFrame.minX, easeOut.shownFrame.minX + 20)
        pass(0.17)
        XCTAssertEqual(desktop.shownFrame, target)
        XCTAssertEqual(easeOut.shownFrame, target)
    }

    func testDrawerMotionMoveWithZeroDurationPlacesImmediately() {
        let host = LoomHostView(frame: CGRect(x: 0, y: 0, width: 100, height: 100))
        root.addSubview(host)
        let target = CGRect(x: 180, y: 20, width: 100, height: 100)
        LoomDrawerMotion.named("desktop", milliseconds: 0).move(host, to: target)
        XCTAssertEqual(host.frame, target)
        XCTAssertEqual(host.shownFrame, target)
        XCTAssertNil(host.layer?.animationKeys())
    }
}
#endif
