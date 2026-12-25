@testable import LoomDesktop
import LoomCompiler
import LoomCore
import XCTest

final class GlassWaveTests: XCTestCase {
    private struct Stage {
        private let session: LoomLayoutSession
        private let painter: Painter

        init(_ source: String) throws {
            let images = try Images(icons: nil, media: nil), type = Typesetter(palette: try Palette(file: nil, name: "Day"), images: images)
            session = LoomLayoutSession(document: try LoomCompiler.compile(source), measurer: type)
            painter = Painter(type: type, images: images, document: session.runtime.document)
        }

        func set(_ slot: String, _ value: Value) { session.runtime.set(slot, value) }

        func nextFrame(at time: Double) -> Double? {
            let size = CGSize(width: 400, height: 200)
            painter.time = time
            return painter.paint(session.layout(in: size), size: size, background: .clear)
        }
    }

    private final class Window: LoomRenderWindow {
        let id: UInt32
        var isActive = false
        var isOccluded = false
        var screen: Screen?
        var wake: Double?
        private(set) var redraws = 0
        var shown: [Screen] { [screen].compactMap { $0 } }
        var stage: DesktopStage? { nil }

        init(_ id: UInt32) { self.id = id }

        func perform<T>(_ work: () throws -> T) rethrows -> T {
            let current = RenderWindows.current
            RenderWindows.current = self
            defer { RenderWindows.current = current }
            return try work()
        }

        func redraw() { redraws += 1 }
        func wake(after seconds: Double) { wake = seconds }
        func retitle(_ title: String) {}
        func dragFiles(_ paths: [String], from screen: Screen) -> Bool { false }
    }

    private let main = Window(0), call = Window(1)

    override func setUp() {
        super.setUp()
        Desktop.window = Desktop.main
        RenderWindows.all = [main, call]
    }

    override func tearDown() {
        (Desktop.window, Desktop.main.screen) = (Desktop.main, nil)
        RenderWindows.all = Array(Desktop.windows.values)
        super.tearDown()
    }

    private func spec(_ fields: [String: Value]) -> LoomGlassWaveSpec { LoomGlassWaveSpec(.record(fields)) }

    private func update(_ wave: GlassWave, _ spec: LoomGlassWaveSpec, _ ends: [Ink] = [Ink(0, 0, 0), Ink(1, 1, 1)], active: Bool = true, still: Bool = false, at time: Double) {
        wave.update(spec, level: 1, ends, active: active, still: still, at: time)
    }

    private func wake(of window: Window, at time: Double) -> Double? {
        window.wake = nil
        (Desktop.window, RenderWindows.current) = (window === main ? Desktop.main : HostWindow(id: 1), window)
        frame(400, 100, 1, time)
        return window.wake
    }

    func testABarMovesWhileAnyWindowOfTheProgramHasTheFocus() throws {
        main.screen = try Screen(document: LoomCompiler.compile("GlassWave(level: 1, seed: 7)"), title: "", size: CGSize(width: 400, height: 100), state: [:])
        Desktop.main.screen = main.screen
        XCTAssertNil(wake(of: main, at: 1), "no window has the focus")
        main.isActive = true
        XCTAssertEqual(wake(of: main, at: 2), 1.0 / 60)
        (main.isActive, call.isActive) = (false, true)
        XCTAssertEqual(wake(of: main, at: 3), 1.0 / 60, "the other window has the focus")
        call.isOccluded = true
        XCTAssertNil(wake(of: main, at: 4), "a window that went out of sight with the focus has lost it")
        (call.isActive, call.isOccluded) = (false, false)
        XCTAssertNil(wake(of: main, at: 5), "another program has the focus")
    }

    func testAWindowBehindIsDrawnAgainWhenTheProgramComesBack() {
        _ = wake(of: main, at: 1)
        call.isActive = true
        _ = wake(of: call, at: 2)
        XCTAssertEqual([main.redraws, call.redraws], [1, 0])
        _ = wake(of: call, at: 3)
        (main.isActive, call.isActive) = (true, false)
        _ = wake(of: main, at: 4)
        XCTAssertEqual([main.redraws, call.redraws], [1, 0], "the focus stayed in the program")
        main.isActive = false
        _ = wake(of: main, at: 5)
        XCTAssertEqual([main.redraws, call.redraws], [1, 0], "nothing is drawn for a program that rests")
        main.isActive = true
        _ = wake(of: main, at: 6)
        XCTAssertEqual([main.redraws, call.redraws], [1, 1])
    }

    func testABarMovesOnlyInAnActiveWindow() {
        let spec = spec(["seed": .int(7)]), bar = GlassWave()
        update(bar, spec, active: false, at: 0)
        XCTAssertFalse(bar.isMoving)
        update(bar, spec, at: 1)
        XCTAssertTrue(bar.isMoving)
        update(bar, spec, at: 9)
        XCTAssertTrue(bar.isMoving)
        update(bar, spec, active: false, at: 10)
        XCTAssertFalse(bar.isMoving)
    }

    func testABarThatRestsKeepsItsShape() {
        let spec = spec(["seed": .int(7)]), bar = GlassWave()
        func shape(active: Bool, at time: Double) -> [Float]? {
            update(bar, spec, active: active, at: time)
            return bar.shapes.parameters(width: 400, spec: spec)
        }
        let first = shape(active: true, at: 0), moved = shape(active: true, at: 0.05)
        XCTAssertNotEqual(moved, first)
        XCTAssertEqual(shape(active: true, at: 0.05), moved, "a frame that is drawn twice moves it once")
        let last = shape(active: false, at: 0.1)
        XCTAssertNotEqual(last, moved)
        for time in [0.15, 5] { XCTAssertEqual(shape(active: false, at: time), last) }
        XCTAssertEqual(shape(active: true, at: 9), last, "it goes on where it stopped")
        XCTAssertNotEqual(shape(active: true, at: 9.05), last)
    }

    func testAFlatOrStillBarRests() {
        for fields in [["flat": Value.bool(true)], ["animated": Value.bool(false)]] {
            let bar = GlassWave()
            update(bar, spec(fields), at: 0)
            XCTAssertFalse(bar.isMoving)
        }
    }

    func testReducedMotionStopsTheWaveAndTheColorFade() {
        let black = Ink(0, 0, 0), white = Ink(1, 1, 1)
        for fields in [["seed": Value.int(7)], ["seed": Value.int(7), "disc": Value.int(40)]] {
            let wave = GlassWave()
            update(wave, spec(fields), [black, black], at: 0)
            XCTAssertTrue(wave.isMoving)
            update(wave, spec(fields), [white, white], still: true, at: 1)
            XCTAssertFalse(wave.isMoving)
            XCTAssertEqual(wave.colors.shown, [white, white])
        }
    }

    func testADiscRestsAfterItsRingsAreBack() throws {
        let stage = try Stage("""
        state on = false
        GlassWave(level: 1, animated: on, disc: 40, seed: 7)
        """)
        XCTAssertNil(stage.nextFrame(at: 0))
        stage.set("on", .bool(true))
        for i in 0..<30 { XCTAssertNotNil(stage.nextFrame(at: Double(i) / 60)) }
        stage.set("on", .bool(false))
        XCTAssertNotNil(stage.nextFrame(at: 0.5))
        var next: Double? = 0
        for i in 31..<45 { next = stage.nextFrame(at: Double(i) / 60) }
        XCTAssertNil(next)
    }

    func testAWaveWithoutRoomAsksForNoFrames() throws {
        for width in [0, 40] {
            let stage = try Stage("ZStack { GlassWave(level: 1, disc: 40).frame(width: \(width), height: 40) }")
            for time in [0.0, 1] { XCTAssertEqual(stage.nextFrame(at: time) == nil, width == 0, "\(width)") }
        }
    }

    func testABarAFlatBarAndADiscAreDrawn() throws {
        func shot(_ source: String) throws -> Data {
            let screen = try Screen(document: LoomCompiler.compile("ZStack { \(source) }"), title: "", size: CGSize(width: 120, height: 120), state: [:])
            let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".png")
            defer { try? FileManager.default.removeItem(at: file) }
            XCTAssertTrue(try Desktop.run(screen, Options(["wave.loom", "--shot", file.path])))
            return try Data(contentsOf: file)
        }
        let pictures = try ["", "GlassWave(seed: 7)", "GlassWave(flat: true, seed: 7)", "GlassWave(seed: 7, disc: 40)"].map {
            try shot($0.isEmpty ? "Spacer()" : $0 + ".frame(width: 100, height: 100)")
        }
        XCTAssertEqual(Set(pictures).count, pictures.count)
    }

    func testAColorChangeFadesAndThenRests() {
        let wave = GlassWave(), spec = spec(["animated": .bool(false), "seed": .int(7)]), black = Ink(0, 0, 0), white = Ink(1, 1, 1)
        update(wave, spec, [black, black], at: 0)
        XCTAssertFalse(wave.isMoving)
        update(wave, spec, [white, white], at: 1)
        XCTAssertTrue(wave.isMoving)
        XCTAssertEqual(wave.colors.shown[0].r, 0)
        for time in [1.03, 1.06, 1.09, 1.12, 1.15] { update(wave, spec, [white, white], at: time) }
        XCTAssertTrue(wave.isMoving)
        XCTAssertEqual(wave.colors.shown[0].r, 0.5, accuracy: 1e-9)
        update(wave, spec, [white, white], at: 9)
        XCTAssertEqual(wave.colors.shown[0].r, 2.0 / 3, accuracy: 1e-9, "a late frame counts for 50 ms")
        for time in [9.05, 9.11, 9.2] { update(wave, spec, [white, white], at: time) }
        XCTAssertFalse(wave.isMoving)
        XCTAssertEqual(wave.colors.shown, [white, white])
    }

    func testCrestsJoinTheEndsOfTheBar() {
        let spec = spec(["seed": .int(7)])
        var model = LoomGlassWaveModel(crests: 3, seed: 7)
        model.setLevel(1)
        for _ in 0..<40 { model.advance(by: 1.0 / 60) }
        let values = model.parameters(width: 400, spec: spec)
        for shape in 0..<3 {
            let arcs = GlassWave.arcs(values, shape, corners: LoomGlassWaveModel.pointCount, handle: 0.5, closed: false) { CGPoint(x: $0.x * 400, y: spec.rest + $0.y * spec.amplitude) }
            XCTAssertEqual(arcs.count, 5)
            XCTAssertEqual(arcs[0].start.x, 17.5, accuracy: 0.001)
            XCTAssertEqual(arcs[0].start.y, 35, accuracy: 0.001)
            XCTAssertEqual(arcs[4].end.x, 382.5, accuracy: 0.001)
            XCTAssertEqual(arcs[4].end.y, 35, accuracy: 0.001)
            for (a, b) in zip(arcs, arcs.dropFirst()) { XCTAssertEqual(a.end, b.start) }
        }
    }

    private func render(_ source: String, width: Int, height: Int, wait: Double = 0) throws -> TestPNG.Picture {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let page = folder.appendingPathComponent("wave.loom"), picture = folder.appendingPathComponent("wave.png")
        try Data(source.utf8).write(to: page)
        let options = try Options([page.path, "--size", "\(width)x\(height)", "--scale", "1", "--wait", "\(wait)", "--shot", picture.path])
        XCTAssertTrue(try Desktop.run(Screen(options), options))
        return try XCTUnwrap(TestPNG.decode(try Data(contentsOf: picture)))
    }

    func testDiscRespectsCrestsAndComputesExactCubicHorizontalBounds() throws {
        let one = try render("ZStack { GlassWave(level: 1.5, animated: false, disc: 40, crests: 1, colors: [\"#FF3B30\", \"#0A84FF\"], seed: 7).frame(width: 40, height: 40) }.frame(width: 100, height: 100).background(\"#FFFFFF\")", width: 100, height: 100)
        let three = try render("ZStack { GlassWave(level: 1.5, animated: false, disc: 40, crests: 3, colors: [\"#FF3B30\", \"#0A84FF\"], seed: 7).frame(width: 40, height: 40) }.frame(width: 100, height: 100).background(\"#FFFFFF\")", width: 100, height: 100)
        XCTAssertNotEqual(one.rgba, three.rgba)
        let arc = GlassWave.Arc(start: CGPoint(x: 10, y: 0), out: CGPoint(x: -10, y: 5), into: CGPoint(x: 30, y: 10), end: CGPoint(x: 10, y: 15))
        let range = arc.boundsX
        XCTAssertLessThan(range.min, 10)
        XCTAssertGreaterThan(range.max, 10)
    }

    func testHalfOpacityMatchesHalfOfOpaqueWaveAndTurnsGradient() throws {
        let opaque = try render("GlassWave(level: 1.5, animated: false, colors: [\"#FF3B30\", \"#0A84FF\"], seed: 7).frame(width: 220, height: 80).background(\"#FFFFFF\")", width: 220, height: 80)
        let half = try render("ZStack { GlassWave(level: 1.5, animated: false, colors: [\"#FF3B30\", \"#0A84FF\"], seed: 7).frame(width: 220, height: 80).opacity(0.5) }.frame(width: 220, height: 80).background(\"#FFFFFF\")", width: 220, height: 80)
        for y in 2..<78 {
            let a = opaque.rgb(110, y), b = half.rgb(110, y)
            XCTAssertLessThanOrEqual(abs(b.r - (a.r + 255) / 2), 2)
            XCTAssertLessThanOrEqual(abs(b.g - (a.g + 255) / 2), 2)
            XCTAssertLessThanOrEqual(abs(b.b - (a.b + 255) / 2), 2)
        }
        let turned = try render("ZStack { GlassWave(level: 1.5, animated: false, colors: [\"#FF3B30\", \"#0A84FF\"], seed: 7).frame(width: 150, height: 70).rotation(90) }.frame(width: 180, height: 180).background(\"#FFFFFF\")", width: 180, height: 180)
        let top = turned.rgb(105, 30), bottom = turned.rgb(105, 150)
        XCTAssertGreaterThan(top.r, bottom.r + 40)
        XCTAssertGreaterThan(bottom.b, top.b + 40)
    }
}
