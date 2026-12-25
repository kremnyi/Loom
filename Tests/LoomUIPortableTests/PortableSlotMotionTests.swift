#if LOOM_PORTABLE
import Foundation
import LoomCompiler
import LoomCore
@testable import LoomNavigation
@testable import LoomUI
import XCTest

final class PortableSlotMotionTests: XCTestCase {
    private final class Clip: LoomHostProvider, LoomNativePlaybackControl, LoomNativeMotionControl, LoomNativeAnimatedControl {
        let nativeHost: LoomHost
        let appearanceSpringPivot: CGPoint?
        let followsAncestorOpacity: Bool
        let playsInBackgroundWindow = false
        let clipsToScrollViewport = false
        private(set) var changes: [Bool] = []

        init(_ view: LoomHostView, pivot: CGPoint? = nil, opacity: Bool = false) {
            nativeHost = view
            appearanceSpringPivot = pivot
            followsAncestorOpacity = opacity
        }

        func update(_ element: Element, theme: LoomTheme, animated: Bool) {}
        func setPlayable(_ playable: Bool) { changes.append(playable) }
        func apply(_ values: [String: Double]) {}
        func move(to frame: CGRect, curve: LoomCurve?) { nativeHost.frame = frame }
    }

    private final class Framed: LoomHostProvider, LoomHostFramedControl {
        let nativeHost: LoomHost = LoomHostView(frame: .zero)
        func update(_ element: Element, theme: LoomTheme, animated: Bool) {}
        func slotChanged(_ frame: CGRect) { nativeHost.frame = frame }
    }

    private final class Watched: LoomHostView {
        private(set) var windows = 0
        override func viewDidMoveToWindow() { windows += 1 }
    }

    private static var clock = max(LoomHostClock.now, LoomHostMotion.latest)
    private let window = LoomViewWindow(size: CGSize(width: 300, height: 300))

    override func setUp() {
        super.setUp()
        Self.clock = max(Self.clock, LoomHostMotion.latest)
        LoomHostMotion.now = { Self.clock }
    }

    override func tearDown() {
        wait(60)
        LoomHostMotion.now = { LoomHostClock.now }
        super.tearDown()
    }

    private func wait(_ seconds: Double) {
        Self.clock += seconds
        LoomHostMotion.advance(to: Self.clock)
    }

    private func screen(_ source: String, trust: LoomTrust = .app, attached: Bool = true, _ media: @escaping LoomNativeControlFactory) throws -> LoomView {
        let view = LoomView(document: try LoomCompiler.compile(source), context: LoomUIContext(theme: .light, localize: { $0 }), frame: window.root.bounds, trust: trust)
        view.media = media
        if attached { window.root.addSubview(view) }
        view.updateNow()
        return view
    }

    private func steps(_ transition: String, around modifiers: String = "") -> String {
        """
        state step = 1
        ZStack(alignment: .topLeading) {
            if step == 1 { Media("one").frame(width: 80, height: 40).transition("\(transition)") }
            if step == 2 { Media("two").frame(width: 80, height: 40).transition("\(transition)") }
        }.padding(20).frame(width: 300, height: 300)\(modifiers)
        """
    }

    private func show(_ step: Int, in view: LoomView) {
        view.runtime.set("step", .int(step))
        view.updateNow()
    }

    private func hosts() -> (LoomHostView, LoomHostView) { (LoomHostView(frame: .zero), LoomHostView(frame: .zero)) }

    func testAViewEntersAndTheOldOneLeavesWithTheTransitionOfTheirElements() throws {
        let (one, two) = hosts()
        let view = try screen(steps("slideRight/0.4/linear|fade/0.2/linear")) { element, _ in LoomHostedControl(element.style.image == "one" ? one : two) }
        let place = one.frame
        XCTAssertEqual(place, CGRect(x: 20, y: 20, width: 80, height: 40))
        XCTAssertEqual(one.shownFrame, place)
        XCTAssertFalse(LoomHostMotion.isRunning)
        show(2, in: view)
        XCTAssertEqual(two.frame, place)
        XCTAssertEqual(two.shownFrame, place.offsetBy(dx: 80, dy: 0))
        XCTAssertEqual(two.shownOpacity, 1)
        XCTAssertTrue(one.superview === view)
        XCTAssertNil(view.element(mounting: one))
        wait(0.1)
        XCTAssertEqual(two.shownFrame.minX, place.minX + 60, accuracy: 0.01)
        XCTAssertEqual(one.shownOpacity, 0.5, accuracy: 0.001)
        XCTAssertEqual(one.shownFrame, place)
        wait(0.11)
        XCTAssertNil(one.superview)
        XCTAssertEqual(one.shownOpacity, 1)
        XCTAssertEqual(two.shownFrame.minX, place.minX + 38, accuracy: 0.01)
        wait(0.2)
        XCTAssertEqual(two.shownFrame, place)
        XCTAssertFalse(LoomHostMotion.isRunning)
        show(2, in: view)
        XCTAssertFalse(LoomHostMotion.isRunning)
    }

    func testAKeyedStepLeavesWhileTheNextOneEnters() throws {
        var made: [String: LoomHostView] = [:]
        let view = try screen("""
        state name = "phone"
        ZStack(alignment: .topLeading) {
            for step in [name] key step { VStack { Media(step).frame(width: 80, height: 40) }.transition("slideBottom@30/0.2/linear|slideLeft@30/0.2/linear") }
        }.frame(width: 300, height: 300)
        """) { element, _ in
            let host = LoomHostView(frame: .zero)
            made[element.style.image] = host
            return LoomHostedControl(host)
        }
        view.runtime.set("name", .string("code"))
        view.updateNow()
        let phone = try XCTUnwrap(made["phone"]), code = try XCTUnwrap(made["code"])
        wait(0.1)
        XCTAssertEqual(code.shownFrame.minY - code.frame.minY, 15, accuracy: 0.01)
        XCTAssertEqual(phone.shownFrame.minX - phone.frame.minX, -15, accuracy: 0.01)
        XCTAssertTrue(phone.superview === view)
        wait(0.11)
        XCTAssertEqual(code.shownFrame, code.frame)
        XCTAssertNil(phone.superview)
    }

    func testAViewGrowsAndShrinksAroundItsMiddle() throws {
        let (one, two) = hosts()
        let view = try screen(steps("grow@0.5/0.4/linear|shrink@0.5/0.2/linear")) { element, _ in LoomHostedControl(element.style.image == "one" ? one : two) }
        let place = one.frame
        show(2, in: view)
        XCTAssertEqual(two.shownFrame, place.insetBy(dx: 20, dy: 10))
        XCTAssertEqual(two.shownScale, CGSize(width: 0.5, height: 0.5))
        XCTAssertEqual(two.shownOpacity, 0)
        XCTAssertEqual(one.shownFrame, place)
        wait(0.1)
        XCTAssertEqual(two.shownScale.width, 0.625, accuracy: 0.001)
        XCTAssertEqual(two.shownOpacity, 0.25, accuracy: 0.001)
        XCTAssertEqual(one.shownScale.width, 0.75, accuracy: 0.001)
        XCTAssertEqual(one.shownFrame.midX, place.midX, accuracy: 0.001)
        XCTAssertEqual(one.shownOpacity, 0.5, accuracy: 0.001)
        wait(0.31)
        XCTAssertEqual(two.shownFrame, place)
        XCTAssertNil(one.superview)
        XCTAssertEqual(one.shownScale, CGSize(width: 1, height: 1))
    }

    func testASoftGrowthTakesTheSoftSpringAndAShortFade() throws {
        let (one, two) = hosts()
        let view = try screen(steps("nativeSoftGrow@0.5/0.4|nativeSoftShrink@0.5/0.4")) { element, _ in LoomHostedControl(element.style.image == "one" ? one : two) }
        show(2, in: view)
        XCTAssertEqual(two.shownScale.width, 0.5)
        wait(0.1)
        let grown = two.shownScale.width
        XCTAssertGreaterThan(grown, 0.5)
        XCTAssertEqual(one.shownScale.width, 1.5 - grown, accuracy: 0.001)
        XCTAssertGreaterThan(two.shownOpacity, 0.5)
        wait(0.11)
        XCTAssertEqual(two.shownOpacity, 1)
        XCTAssertLessThan(two.shownScale.width, 1)
        XCTAssertEqual(one.shownOpacity, 0)
        XCTAssertTrue(one.superview === view)
        wait(0.2)
        XCTAssertEqual(two.shownScale.width, 1)
        XCTAssertNil(one.superview)
    }

    func testASpringingGrowthStartsAtThePivotOfTheControl() throws {
        let (one, two) = hosts()
        let view = try screen(steps("springGrow@0.5/0.4|springShrink@0.5/0.4")) { element, _ in
            Clip(element.style.image == "one" ? one : two, pivot: CGPoint(x: 80, y: 40))
        }
        let place = one.frame
        show(2, in: view)
        XCTAssertEqual(two.shownFrame, CGRect(x: place.minX + 40, y: place.minY + 20, width: 40, height: 20))
        wait(0.2)
        XCTAssertEqual(two.shownFrame.maxX, place.maxX, accuracy: 0.001)
        XCTAssertEqual(one.shownFrame.midX, place.midX, accuracy: 0.001)
        XCTAssertLessThan(one.shownScale.width, 1)
        wait(0.21)
        XCTAssertEqual(two.shownFrame, place)
    }

    func testAViewKeepsTheOpacityAndTheCornersOfItsPlaceUntilItIsGone() throws {
        let (one, two) = hosts()
        let source = steps("fade/0.2/linear|fade/0.2/linear", around: ".opacity(0.5)").replacingOccurrences(of: ".transition", with: ".cornerRadius(8).transition")
        let view = try screen(source) { element, _ in Clip(element.style.image == "one" ? one : two, opacity: true) }
        XCTAssertEqual(one.shownOpacity, 0.5)
        show(2, in: view)
        XCTAssertEqual(two.shownOpacity, 0)
        XCTAssertEqual(one.shownOpacity, 0.5)
        wait(0.1)
        XCTAssertEqual(two.shownOpacity, 0.25, accuracy: 0.001)
        XCTAssertEqual(one.shownOpacity, 0.25, accuracy: 0.001)
        XCTAssertEqual(one.cornerRadius, 8)
        wait(0.11)
        XCTAssertEqual(two.shownOpacity, 0.5)
        XCTAssertNil(one.superview)
        XCTAssertEqual(one.alphaValue, 1)
        XCTAssertEqual(one.cornerRadius, 0)
    }

    func testAnEntranceAndMirroredKeyframesShowTogether() throws {
        let (one, two) = hosts()
        let view = try screen(steps("slideRight/0.4/linear|")) { element, _ in LoomHostedControl(element.style.image == "one" ? one : two) }
        two.applyKeyframes(LoomKeyframes(values: ["y": [30, 30], "scale": [0.5, 0.5], "opacity": [0.4, 0.4]], duration: 1, repeatCount: 0, autoreverse: false, delay: 0, timing: .named("linear")),
                           LoomKeyframeMirrorOptions(maximumDuration: 60, maximumRepeats: 1), completion: nil)
        show(2, in: view)
        wait(0.2)
        XCTAssertNil(one.superview)
        XCTAssertEqual(two.shownFrame.midX, two.frame.midX + 40, accuracy: 0.01)
        XCTAssertEqual(two.shownFrame.midY, two.frame.midY + 30, accuracy: 0.01)
        XCTAssertEqual(two.shownScale.width, 0.5)
        XCTAssertEqual(two.shownOpacity, 0.4, accuracy: 0.001)
    }

    func testAViewThatComesBackWhileItLeavesStays() throws {
        let one = Watched(frame: .zero), two = LoomHostView(frame: .zero)
        let view = try screen(steps("fade/0.2/linear|fade/0.4/linear")) { element, _ in LoomHostedControl(element.style.image == "one" ? one : two) }
        let windows = one.windows
        show(2, in: view)
        wait(0.1)
        XCTAssertEqual(one.shownOpacity, 0.75, accuracy: 0.001)
        XCTAssertEqual(two.shownOpacity, 0.5, accuracy: 0.001)
        show(1, in: view)
        XCTAssertEqual(one.shownOpacity, 0)
        XCTAssertNotNil(view.element(mounting: one))
        wait(0.1)
        XCTAssertEqual(one.shownOpacity, 0.5, accuracy: 0.001)
        XCTAssertEqual(two.shownOpacity, 0.375, accuracy: 0.001)
        wait(0.11)
        XCTAssertEqual(one.shownOpacity, 1)
        wait(1)
        XCTAssertTrue(one.superview === view)
        XCTAssertEqual(one.shownOpacity, 1)
        XCTAssertNil(two.superview)
        show(2, in: view)
        wait(0.1)
        view.runtime.set("step", .int(1))
        view.updateNow(quietAppears: true)
        XCTAssertEqual(one.shownOpacity, 1)
        XCTAssertNil(two.superview)
        XCTAssertEqual(one.windows, windows)
    }

    func testAViewThatAnotherElementTakesStaysInPlace() throws {
        let (one, _) = hosts()
        let view = try screen(steps("fade/0.2/linear|fade/0.2/linear")) { _, _ in LoomHostedControl(one) }
        show(2, in: view)
        XCTAssertTrue(one.superview === view)
        XCTAssertEqual(one.shownOpacity, 1)
        XCTAssertFalse(LoomHostMotion.isRunning)
        XCTAssertNotNil(view.element(mounting: one))
        show(0, in: view)
        XCTAssertTrue(one.superview === view)
        wait(0.21)
        XCTAssertNil(one.superview)
    }

    func testALeavingPlayerStopsAtOnce() throws {
        let (one, two) = hosts()
        let first = Clip(one), second = Clip(two)
        let source = steps("fade/0.2|fade/0.2").replacingOccurrences(of: ".transition", with: ".keyframes(duration: 1, params: [\"level\": [0, 10]]).transition")
        let view = try screen(source) { element, _ in element.style.image == "one" ? first : second }
        XCTAssertEqual(first.changes, [true])
        show(2, in: view)
        XCTAssertEqual(first.changes, [true, false])
        XCTAssertEqual(second.changes, [true])
        XCTAssertEqual(view.controlTimelines.count, 1)
        XCTAssertTrue(one.superview === view)
        wait(0.21)
        XCTAssertNil(one.superview)
        XCTAssertEqual(first.changes, [true, false])
    }

    func testAViewShowsAtOnceWhereNothingMayMove() throws {
        let moving = "slideRight/0.4/linear|fade/0.2/linear"
        func rests(_ source: String, attached: Bool = true, framed: Bool = false, change: (LoomView) -> Void) throws -> Bool {
            var made: [LoomHostView] = []
            let view = try screen(source, attached: attached) { _, _ in
                let control: LoomNativeControl = framed ? Framed() : LoomHostedControl(LoomHostView(frame: .zero))
                control.mountHost.hostView.map { made.append($0) }
                return control
            }
            defer {
                view.removeFromSuperview()
                wait(1)
            }
            change(view)
            guard let shown = made.last, made.count == 2 else { return false }
            return shown.shownFrame == shown.frame && shown.superview === view && made[0].superview == nil && !LoomHostMotion.isRunning
        }
        XCTAssertFalse(try rests(steps(moving), change: { self.show(2, in: $0) }))
        XCTAssertTrue(try rests(steps("none"), change: { self.show(2, in: $0) }))
        XCTAssertTrue(try rests(steps(moving), change: {
            $0.runtime.set("step", .int(2))
            $0.updateNow(quietAppears: true)
        }))
        XCTAssertTrue(try rests(steps(moving), change: {
            self.window.inLiveResize = true
            self.show(2, in: $0)
            self.window.inLiveResize = false
        }))
        XCTAssertTrue(try rests(steps(moving), change: { view in LoomAppearance.change { self.show(2, in: view) } }))
        XCTAssertTrue(try rests(steps(moving), attached: false, change: { self.show(2, in: $0) }))
        XCTAssertTrue(try rests(steps("none|fade/0.2"), change: {
            self.window.root.addSubview($0.subviews[0])
            self.show(2, in: $0)
        }))
        XCTAssertTrue(try rests(steps(moving), framed: true, change: { self.show(2, in: $0) }))
        let list = steps(moving).replacingOccurrences(of: "ZStack(alignment: .topLeading) {", with: "ScrollView {")
        XCTAssertTrue(try rests(list, change: { self.show(2, in: $0) }))
        XCTAssertTrue(try rests(steps(moving), change: { view in
            let media = view.media
            view.media = { media?($0, $1) }
        }))
    }

    func testOnlyTheUpdateThatAsksForItIsQuiet() throws {
        let (one, two) = hosts()
        let factory: LoomNativeControlFactory = { element, _ in LoomHostedControl(element.style.image == "one" ? one : two) }
        let view = try screen(steps("slideRight/0.4/linear|"), factory)
        view.runtime.set("step", .int(2))
        view.updateNow(quietAppears: true)
        XCTAssertEqual(two.shownFrame, two.frame)
        show(1, in: view)
        XCTAssertEqual(one.shownFrame.minX, one.frame.minX + 80)
        wait(1)
        view.media = factory
        show(2, in: view)
        XCTAssertEqual(two.shownFrame.minX, two.frame.minX + 80)
    }

    func testAnAdoptedViewDoesNotEnterAgain() throws {
        let (one, two) = hosts()
        let source = steps("fade/0.2|fade/0.2").replacingOccurrences(of: ".transition", with: ".id(\"clip\").transition")
        let view = try screen(source) { _, _ in LoomHostedControl(one) }
        view.runtime.set("step", .int(0))
        view.updateNow(quietAppears: true)
        XCTAssertFalse(view.adoptNative(LoomHostedControl(two), forElementId: "clip"))
        show(2, in: view)
        XCTAssertTrue(two.superview === view)
        XCTAssertEqual(two.shownOpacity, 1)
        XCTAssertFalse(LoomHostMotion.isRunning)
    }

    func testStrangeLengthsAndScalesComeToAnEnd() throws {
        for transition in ["fade/nan|fade/nan", "fade/inf|fade/inf", "grow@nan/1e300|shrink@inf/1e300", "springGrow@-3/-1|springShrink@1e300/-1", "slideRight@inf/1|slideLeft@nan/1"] {
            let (one, two) = hosts()
            let view = try screen(steps(transition), trust: .untrusted) { element, _ in LoomHostedControl(element.style.image == "one" ? one : two) }
            show(2, in: view)
            for _ in 0 ..< 2 {
                for shown in [one, two] {
                    XCTAssertTrue([shown.shownFrame.minX, shown.shownFrame.width, CGFloat(shown.shownOpacity)].allSatisfy { $0.isFinite && abs($0) <= 200_000 }, transition)
                }
                wait(5.1)
            }
            XCTAssertNil(one.superview, transition)
            XCTAssertEqual(two.shownFrame, two.frame, transition)
            XCTAssertFalse(LoomHostMotion.isRunning, transition)
            view.removeFromSuperview()
        }
    }
}
#endif
