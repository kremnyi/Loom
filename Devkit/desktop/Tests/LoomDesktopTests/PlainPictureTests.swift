#if LOOM_CAPTURE && LOOM_PORTABLE
@testable import LoomDesktop
import CLoomHost
import LoomCompiler
import LoomCore
import LoomNavigation
import LoomUI
import XCTest

final class PlainPictureTests: XCTestCase {
    private typealias Color = (r: Int, g: Int, b: Int)

    private let size = CGSize(width: 224, height: 48), white: Color = (255, 255, 255), red: Color = (220, 30, 20), green: Color = (30, 180, 20), blue: Color = (40, 90, 200)
    private var named = LoomImageNames.named, wasDrawing = false
    private var pictures: [String: LoomImage] = [:], asked: [String] = []
    private var onAsk: (String) -> Void = { _ in }

    override func setUp() {
        super.setUp()
        (named, wasDrawing) = (LoomImageNames.named, Desktop.drawsFrames)
        DesktopStage.install()
        LoomImageNames.named = { [unowned self] name in
            let picture = pictures[name]
            asked.append(name)
            onAsk(name)
            return picture
        }
    }

    override func tearDown() {
        LoomImageNames.named = named
        (Desktop.layers, Desktop.screen, Desktop.back, Desktop.stage) = ([], nil, nil, nil)
        Desktop.drawsFrames = wasDrawing
        LoomHostMotion.now = { LoomHostClock.now }
        LoomHostMotion.onNeedsFrame = nil
        LoomView.makeSurface = nil
        super.tearDown()
    }

    private func drawing(_ width: Int = 16, _ height: Int = 16, fill: String = "#285ac8") throws -> LoomVector {
        try LoomSVG.compile("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"\(width)\" height=\"\(height)\" viewBox=\"0 0 \(width) \(height)\"><path d=\"M0 0h\(width / 2)v\(height)H0z\" fill=\"\(fill)\"/></svg>").vector
    }

    private func vector(_ width: Int = 16, _ height: Int = 16, fill: String = "#285ac8") throws -> LoomImage { try XCTUnwrap(LoomImage(vector: drawing(width, height, fill: fill))) }

    private func pixels() throws -> LoomPixelImage {
        let row = (0..<32).flatMap { $0 < 16 ? [200, 90, 40, 255] : [0, 0, 0, 0] as [UInt8] }
        return try XCTUnwrap(LoomPixelImage.made(width: 32, height: 32, bytesPerRow: row.count, pixels: (0..<32).flatMap { _ in row }))
    }

    private func bitmap() throws -> LoomImage { LoomImage(try pixels(), size: CGSize(width: 16, height: 16)) }

    private func show(_ source: String, _ theme: LoomTheme = .light, images: LoomImageSource? = nil) throws -> LoomView {
        let window = LoomViewWindow(size: size)
        let view = LoomView(document: try LoomCompiler.compile(source), theme: theme, frame: CGRect(origin: .zero, size: size), images: images, trust: .app)
        window.root.addSubview(view)
        try DesktopStage(window, title: "Icons").show()
        return view
    }

    private func shelf(_ pictures: String...) -> String { "HStack(spacing: 4) { \(pictures.joined(separator: " ")) Spacer() }.fillWidth().fillHeight()" }

    private func draw() { frame(Float(size.width), Float(size.height), 1, LoomHostClock.now) }

    private func capture(_ scale: Int = 1) throws -> (Int, Int) -> Color {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".png")
        defer { try? FileManager.default.removeItem(at: file) }
        XCTAssertTrue(loom_host_capture(file.path, Float(size.width), Float(size.height), Float(scale), { frame($0, $1, $2, $3) },
                                        { _, _, _, _, _, _ in }, { _, _, _, _, _ in }, { _, _, _ in }, { _ in false }))
        let picture = try XCTUnwrap(TestPNG.decode(Data(contentsOf: file)))
        return { picture.rgb($0 * scale, $1 * scale) }
    }

    private func check(_ found: Color, _ expected: Color, _ message: String = "", line: UInt = #line) { XCTAssertTrue(found == expected, "\(message) \(found)", line: line) }

    private func images(_ view: LoomView) throws -> Images { try XCTUnwrap(view.surface as? Screen).images }

    private func change(_ picture: LoomImage, _ view: LoomView, comesBack: Bool = true) {
        pictures = ["Late": picture]
        LoomImageNames.invalidate(["Late"])
        draw()
        guard comesBack else { return }
        view.isHidden = true
        draw()
        view.isHidden = false
        draw()
    }

    func testAPageShowsAPictureOfTheAppInItsInk() throws {
        let looks = ["", ".color(\"#dc1e14\")", ".tint(\"#1eb414\")", ".renderingMode(\"original\")", ".renderingMode(\"original\").tint(\"#1eb414\")", ".color(\"#ff0000\").grayscale(linear: true)", ".renderingMode(\"original\").grayscale(linear: true)"]
        let source = "HStack(spacing: 4) { Rect().fill(.accent).frame(width: 24, height: 24) \(looks.map { "Image(\"Icon_Test\")\($0).frame(width: 24, height: 24)" }.joined(separator: " ")) Spacer() }.fillWidth().fillHeight()"
        for (kind, picture) in [("vector", try vector()), ("bitmap", try bitmap())] {
            pictures = ["Icon_Test": picture]
            for scale in [1, 2] {
                _ = try show(source)
                let color = try capture(scale)
                let accent = color(8, 24), gray = color(204, 24)
                XCTAssertFalse(accent == white)
                for (place, expected) in [accent, red, green, blue, green, (130, 130, 130), (gray.g, gray.g, gray.g)].enumerated() {
                    check(color(28 * place + 34, 24), expected, "\(kind)\(looks[place]) at \(scale)x")
                    check(color(28 * place + 46, 24), white, "\(kind)\(looks[place]) at \(scale)x")
                }
                XCTAssertTrue((60...130).contains(gray.g), "\(kind) \(gray)")
            }
        }
    }

    func testAPictureOfTheAppFitsIntoItsFrameInEveryMode() throws {
        pictures = ["Wide": try vector(20, 10), "icontest": try bitmap()]
        for mode in ["", ".contentMode(\"fit\")", ".contentMode(\"fill\")", ".contentMode(\"stretch\")", ".contentMode(\"center\")"] {
            let look = ".color(\"#dc1e14\")\(mode).frame(width: 40, height: 40)"
            _ = try show(shelf("Image(\"Wide\")\(look)", "Image(\"Wide\")\(look).cornerRadius(20)", "Image(\"icontest\").symbol(size: 8)\(look)", "Image(\"icontest\").symbol(size: 8, fallback: \"Wide\")\(look)"))
            let color = try capture()
            for place in [0, 44, 132] {
                check(color(place + 10, 24), red, mode)
                for (x, y) in [(10, 10), (10, 38), (30, 24)] { check(color(place + x, y), white, mode) }
            }
            check(color(0, 14), red, mode)
            check(color(44, 14), mode.contains("fill") || mode.contains("center") ? white : red, mode)
            check(color(88 + 16, 24), red, mode)
            for (x, y) in [(8, 24), (24, 24), (16, 12), (16, 36)] { check(color(88 + x, y), white, mode) }
        }
    }

    func testTheAppIsAskedOnlyForWhatNothingElseShows() throws {
        LoomImageNames.watch("Watched")
        defer { LoomImageNames.unwatch("Watched") }
        let picture = try pixels(), hosted = LoomSnapshotImages()
        hosted.set(picture, for: "Hosted")
        var theme = LoomTheme.light
        theme.images = { $0 == "themed.icon" ? picture : nil }
        theme.icons = LoomIconSet(table: try LoomVectorTable(bytes: LoomVectorTable.encode([("Packed", try drawing())])))
        let symbols = LoomImage(symbol: "lock.fill", size: 20, weight: .regular) == nil ? [] : ["lock.fill"]
        let names = ["themed.icon", "Packed", "Hosted", "Watched", "asset:Icon", "../Icon", "a/Icon"] + symbols + ["Icon_Test", "Icon_Test"]
        for symbolsOnly in [false, true] {
            (asked, theme.symbolsOnly) = ([], symbolsOnly)
            let view = try show("HStack(spacing: 2) { \(names.map { "Image(\"\($0)\").frame(width: 16, height: 16)" }.joined(separator: " ")) }.fillWidth().fillHeight()", theme, images: hosted)
            for _ in 0..<3 { draw() }
            let source = try images(view)
            for name in ["Hosted", "Watched", "themed.icon"] {
                XCTAssertNil(source.plainPicture(name), name)
            }
            XCTAssertEqual(asked, symbolsOnly ? [] : ["Icon_Test"])
            XCTAssertEqual(source.kind("Icon_Test"), .hosted)
        }
    }

    func testAPageKeepsItsLayoutAndFadesBetweenPicturesOfTheApp() throws {
        pictures = ["Large": try vector(90, 90)]
        let view = try show(shelf("Image(\"Large\").color(\"#dc1e14\").id(\"icon\")", "Image(\"Nothing\").id(\"nothing\")"))
        let color = try capture()
        XCTAssertEqual(view.element(id: "icon")?.frame.size, view.element(id: "nothing")?.frame.size)
        check(color(4, 24), red)
        check(color(14, 24), white)
        XCTAssertEqual(try images(view).kind("Large"), .plain)
        XCTAssertNil(try images(view).size("Large"))
    }

    func testAPictureThatChangesIsShownWhenItsViewReturns() throws {
        let view = try show(shelf("Image(\"Late\").color(\"#dc1e14\").frame(width: 24, height: 24)"))
        for _ in 0..<2 { draw() }
        XCTAssertEqual(asked, ["Late"])
        change(try bitmap(), view, comesBack: false)
        XCTAssertEqual(asked, ["Late"])
        change(try bitmap(), view)
        XCTAssertEqual(asked, ["Late", "Late"])
        let shown = try XCTUnwrap(images(view).plainPicture("Late")?.owner).id
        change(try vector(), view, comesBack: false)
        XCTAssertGreaterThan(loom_image_width(shown), 0)
        change(try vector(), view)
        XCTAssertEqual(loom_image_width(shown), 0)
        XCTAssertEqual(asked, ["Late", "Late", "Late"])
        check(try capture()(6, 24), red)
        view.theme = .dark
        draw()
        XCTAssertEqual(asked.count, 4)
    }

    func testAChangedPictureTakesItsGrayCopyWithIt() throws {
        var view: LoomView? = try show(shelf("Image(\"Late\").renderingMode(\"original\").grayscale(linear: true).frame(width: 24, height: 24)"))
        func shown() throws -> LoomView { try XCTUnwrap(view) }
        func grayCopy() throws -> UInt32? {
            let all = try images(shown())
            guard let art = all.plainPicture("Late")?.art, case let .bitmap(gray, _) = all.gray(art, of: "Late") else { return nil }
            return gray
        }
        change(try bitmap(), try shown())
        let gray = try XCTUnwrap(grayCopy())
        XCTAssertGreaterThan(loom_image_width(gray), 0)
        change(try vector(), try shown())
        XCTAssertEqual(loom_image_width(gray), 0)
        let first = try capture()(6, 24)
        change(try vector(fill: "#f0e0d0"), try shown())
        let second = try capture()(6, 24)
        XCTAssertTrue(first.r == first.g && second.r == second.g && first.g + 60 < second.g && second.g < 250, "\(first) \(second)")
        XCTAssertEqual(Screen.askers["Late"]?.count, 1)
        view?.removeFromSuperview()
        view = nil
        for _ in 0..<2 { draw() }
        XCTAssertNil(Screen.askers["Late"])
    }

    func testAPictureMayArriveWhileTheAppIsAsked() throws {
        let picture = try bitmap()
        onAsk = { [unowned self] name in
            onAsk = { _ in }
            pictures[name] = picture
            LoomImageNames.invalidate([name])
        }
        let view = try show(shelf("Image(\"Late\").color(\"#dc1e14\").frame(width: 24, height: 24)"))
        draw()
        XCTAssertEqual(asked, ["Late"])
        view.isHidden = true
        draw()
        view.isHidden = false
        check(try capture()(6, 24), red)
        XCTAssertEqual(asked, ["Late", "Late"])
    }

    func testInkShowsAPictureOfTheApp() throws {
        pictures = ["Icon_Test": try vector()]
        let ink = LoomContextInk(document: try LoomCompiler.compile("Image(\"Icon_Test\").color(\"#dc1e14\").frame(width: 40, height: 40)"))
        ink.prepare(state: [:], size: CGSize(width: 40, height: 40), theme: .light)
        for scale in [1, 2] {
            let image = try XCTUnwrap(ink.renderedImage(scale: CGFloat(scale)))
            func pixel(_ x: Int) -> [UInt8] { Array(image.pixels[(20 * scale * image.bytesPerRow + x * scale * 4)...].prefix(4)) }
            XCTAssertEqual(pixel(4), [20, 30, 220, 255])
            XCTAssertEqual(pixel(30), [0, 0, 0, 0])
        }
    }
}
#endif
