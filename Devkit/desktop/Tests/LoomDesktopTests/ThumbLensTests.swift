@testable import LoomDesktop
import LoomCompiler
import LoomCore
import XCTest

final class ThumbLensTests: XCTestCase {
    private let size = CGSize(width: 400, height: 70)
    private let slider = #"StepSlider(value: step, steps: ["1h", "1d", "1w", "Never"]).padding(h: 14, v: 12).fillWidth().onChange { step = newValue }"#
    private let toggle = "Toggle(isOn: $on).frame(width: 44, height: 24)"
    private let sides: [KeyPath<CGRect, CGFloat>] = [\.minX, \.minY, \.width, \.height]
    private var programs: [[UInt8]] = []

    override class func setUp() {
        super.setUp()
        prepareDesktopText()
    }

    override func setUp() {
        GlassSetting.requested = .gpui
        GlassSetting.supported = { true }
    }

    override func tearDown() {
        GlassSetting.requested = nil
        LoomStandardLibrary.reduceMotionOverride = nil
        Desktop.draw = nil
    }

    private func open(_ control: String, rightToLeft: Bool = false) throws -> Screen {
        let screen = try Screen(document: LoomCompiler.compile("state step = 0\nstate on = false\nZStack { \(control) }.fillWidth().fillHeight()"), title: "", size: size, state: [:], rightToLeft: rightToLeft)
        screen.clock.uptime = { 0 }
        screen.painter.glass.keyWindow = { true }
        screen.painter.glass.send = { [unowned self] in
            programs.append($0)
            return true
        }
        draw(screen, at: 0)
        return screen
    }

    private func draw(_ screen: Screen, at time: Double) { screen.frame(size, scale: 1, time: time) }

    private func find(_ kind: NodeKind, in screen: Screen) throws -> Element {
        func search(_ e: Element) -> Element? { e.kind == kind ? e : e.children.lazy.compactMap(search).first }
        return try XCTUnwrap(search(screen.runtime.root))
    }

    private func press(_ screen: Screen, _ x: CGFloat, y: CGFloat = 47) { screen.down(CGPoint(x: x, y: y), button: 0, clicks: 1, modifiers: 0) }

    private func release(_ screen: Screen, _ x: CGFloat, y: CGFloat = 47) { screen.up(CGPoint(x: x, y: y), button: 0, clicks: 1, modifiers: 0) }

    private func openSlider() throws -> (screen: Screen, track: LoomStepSliderGeometry) {
        let screen = try open(slider)
        return (screen, screen.painter.track(try find(.stepSlider, in: screen)))
    }

    private func thumb(_ screen: Screen) throws -> StepThumb { try XCTUnwrap(screen.painter.stepThumbs.values.first) }

    private func slide(_ screen: Screen) throws -> SwitchSlide { try XCTUnwrap(screen.painter.look(find(.toggle, in: screen)).slide) }

    private func lifted(_ thumb: CGRect) -> CGRect { thumb.insetBy(dx: -7, dy: -4) }

    private func assertMoves(_ look: (Double) -> TabLens.Look?, from: CGRect, to: CGRect, lift: (Double, Double), shares: [(steps: Double, share: Double)], since start: Double, line: UInt = #line) throws {
        for (steps, share) in shares {
            let shown = try XCTUnwrap(look(start + steps / 300), line: line)
            XCTAssertTrue(shown.moves, line: line)
            XCTAssertEqual(shown.lift, lift.0 + (lift.1 - lift.0) * share, accuracy: 2e-4, line: line)
            for side in sides {
                let start = Double(from[keyPath: side]), end = Double(to[keyPath: side])
                XCTAssertEqual(Double(shown.frame[keyPath: side]), start + (end - start) * share, accuracy: 0.03, line: line)
            }
        }
    }

    private let travel = [(15.5, 0.2446), (30.5, 0.5507), (60.5, 0.8742), (90.5, 0.9686)]
    private let growth = [(15.5, 0.3857), (30.5, 0.7278), (60.5, 0.9571), (90.5, 0.9937)]

    func testAPressAndAReleaseMoveTheLensOfAStepSliderWithTheSpringsOfTheMac() throws {
        let (screen, track) = try openSlider(), rest = [0, 2].map { track.thumbRect(at: $0) }
        press(screen, track.center(2))
        let thumb = try thumb(screen), look = { (time: Double) in thumb.lens.look(at: time)?.glass }
        try assertMoves(look, from: rest[0], to: lifted(rest[1]), lift: (0, 1), shares: travel, since: 0)
        draw(screen, at: 2)
        XCTAssertEqual(look(2)?.frame, lifted(rest[1]))
        release(screen, track.center(2))
        try assertMoves(look, from: lifted(rest[1]), to: rest[1], lift: (1, 0), shares: growth, since: 2)
        draw(screen, at: 4)
        XCTAssertFalse(thumb.lens.isInstalled)
        press(screen, track.center(2))
        try assertMoves(look, from: rest[1], to: lifted(rest[1]), lift: (0, 1), shares: growth, since: 4)
    }

    func testADragPutsTheLensAtThePointerAtOnceAndAReleaseCarriesItToTheStep() throws {
        let (screen, track) = try openSlider()
        press(screen, track.center(0))
        draw(screen, at: 0.05)
        let x = track.center(1) + 20
        screen.move(CGPoint(x: x, y: 47), held: true)
        let thumb = try thumb(screen), held = CGRect(x: x - 23, y: 33, width: 46, height: 28)
        for time in [0.05, 1] {
            let look = try XCTUnwrap(thumb.lens.look(at: time)).glass
            for side in sides { XCTAssertEqual(look.frame[keyPath: side], held[keyPath: side], accuracy: 1e-6) }
            XCTAssertEqual(look.lift, 1)
            XCTAssertFalse(look.moves)
        }
        draw(screen, at: 1)
        release(screen, x)
        try assertMoves({ thumb.lens.look(at: $0)?.glass }, from: held, to: track.thumbRect(at: 1), lift: (1, 0), shares: travel, since: 1)
    }

    func testTheThumbOfAStepSliderFadesUnderItsLensAndBack() throws {
        let (screen, track) = try openSlider()
        func fades(_ times: [Double], _ expected: [Double], line: UInt = #line) throws {
            let thumb = try thumb(screen)
            for (time, opacity) in zip(times, expected) { XCTAssertEqual(try XCTUnwrap(thumb.lens.look(at: time)).thumb, opacity, accuracy: 1e-3, "\(time)", line: line) }
        }
        press(screen, track.center(0))
        try fades([0, 0.05, 0.1], [1, 0.6219, 0.3154])
        draw(screen, at: 0.1)
        release(screen, track.center(0))
        try fades([0.1, 0.2], [0.3154, 0.3154 + 0.6846 * 0.6846])
        draw(screen, at: 2)
        press(screen, track.center(0))
        draw(screen, at: 3)
        release(screen, track.center(0))
        try fades([3, 3.05, 3.1, 3.2], [0, 0.3781, 0.6846, 1])
    }

    func testTheLensAndTheThumbOfASwitchMoveAsOnTheMac() throws {
        let screen = try open(toggle), rest = CGRect(x: -13, y: -8, width: 26, height: 16), held = CGRect(x: -20, y: -12, width: 40, height: 24)
        XCTAssertFalse(try slide(screen).lens.isInstalled)
        press(screen, 190, y: 35)
        draw(screen, at: 1)
        let slide = try slide(screen), look = { (time: Double) in slide.lens.look(at: time)?.glass }
        XCTAssertEqual([1, 1.05, 1.1, 1.2].map { ((slide.lens.look(at: $0)?.thumb ?? -1) * 100).rounded() }, [100, 87, 50, 0])
        try assertMoves(look, from: rest, to: held, lift: (0, 1), shares: growth, since: 1)
        release(screen, 190, y: 35)
        draw(screen, at: 3)
        XCTAssertEqual([3, 3.05, 3.1, 3.2].map { ((slide.lens.look(at: $0)?.thumb ?? -1) * 100).rounded() }, [0, 13, 50, 100])
        try assertMoves(look, from: held, to: rest, lift: (1, 0), shares: growth, since: 3)
        draw(screen, at: 5)
        XCTAssertFalse(slide.lens.isInstalled)
    }

    func testTheThumbIsDrawnWithItsFade() throws {
        func red(_ screen: Screen, _ x: CGFloat, _ y: CGFloat, at time: Double) throws -> Double {
            let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".png")
            defer { try? FileManager.default.removeItem(at: file) }
            Desktop.draw = { [unowned self] _ in
                PressFades.areInstant = false
                draw(screen, at: time)
            }
            XCTAssertTrue(try Desktop.run(screen, Options(["lens.loom", "--scale", "1", "--shot", file.path])))
            return Double(try XCTUnwrap(TestPNG.decode(Data(contentsOf: file))).rgb(Int(x), Int(y)).r)
        }
        for (control, y, opacity) in [(slider, 47, 0.3154), (toggle, 35, 0.5)] as [(String, CGFloat, Double)] {
            let screen = try open(control), x = control == slider ? screen.painter.track(try find(.stepSlider, in: screen)).center(0) : 193
            XCTAssertEqual(try red(screen, x, y, at: 0), 255)
            press(screen, x, y: y)
            XCTAssertEqual(try red(screen, x, y, at: 0), 255)
            let half = try red(screen, x, y, at: 0.1), bare = try red(screen, x, y, at: 2)
            XCTAssertLessThan(bare, 230, control)
            XCTAssertEqual(half, bare + (255 - bare) * opacity, accuracy: 3, control)
        }
    }

    func testLessMotionShowsNoLens() throws {
        LoomStandardLibrary.reduceMotionOverride = true
        for (control, x, y) in [(slider, 200, 47), (toggle, 190, 35)] as [(String, CGFloat, CGFloat)] {
            let screen = try open(control)
            press(screen, x, y: y)
            draw(screen, at: 0.1)
            screen.move(CGPoint(x: x + 20, y: y), held: true)
            draw(screen, at: 0.2)
            XCTAssertEqual(programs.count, 0, control)
            release(screen, x + 20, y: y)
            draw(screen, at: 0.3)
            XCTAssertEqual(programs.count, 0, control)
        }
    }

    func testAPressAboveTheTrackShowsNoLens() throws {
        let screen = try open(slider)
        press(screen, 200, y: 19)
        draw(screen, at: 0.1)
        XCTAssertEqual(programs.count, 0)
        press(screen, 200, y: 32)
        draw(screen, at: 0.2)
        XCTAssertEqual(programs.count, 1)
    }

    func testTheLensGoesAtOnceWithoutMotionOrGlassAndAfterACancel() throws {
        let known = LoomStandardLibrary.reduceMotionOverride
        for (name, stops) in [("less motion", true), ("flat", true), ("cancel", false)] {
            for control in [slider, toggle] {
                let screen = try open(control), x: CGFloat = control == slider ? 200 : 190, y: CGFloat = control == slider ? 47 : 35
                press(screen, x, y: y)
                draw(screen, at: 0.1)
                XCTAssertEqual(programs.count, 1, name)
                switch name {
                case "less motion": LoomStandardLibrary.reduceMotionOverride = true
                case "flat": GlassSetting.requested = .flat
                default: screen.settlePress()
                }
                if stops { screen.move(CGPoint(x: x + 10, y: y), held: true) }
                programs = []
                draw(screen, at: 0.12)
                XCTAssertEqual(programs.count, 0, "\(name) \(control)")
                if control == slider { XCTAssertEqual(screen.painter.stepThumbs.values.map(\.state.tracking), stops ? [true] : [], name) }
                LoomStandardLibrary.reduceMotionOverride = known
                GlassSetting.requested = .gpui
            }
        }
    }

    func testAValueOfTheAppMovesTheLensAtOnce() throws {
        let (screen, track) = try openSlider()
        press(screen, track.center(2))
        draw(screen, at: 1)
        release(screen, track.center(2))
        draw(screen, at: 1.05)
        XCTAssertTrue(try thumb(screen).lens.isInstalled)
        screen.perform(try XCTUnwrap(screen.accessNodes().first), .increment, value: .nan, text: "")
        XCTAssertFalse(try XCTUnwrap(try thumb(screen).lens.look(at: 1.05)?.glass.moves ?? false))
        draw(screen, at: 1.3)
        XCTAssertTrue(screen.painter.stepThumbs.isEmpty)
    }
}
