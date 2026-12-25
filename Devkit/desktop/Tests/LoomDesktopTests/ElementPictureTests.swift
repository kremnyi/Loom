#if LOOM_PORTABLE
@testable import LoomDesktop
import LoomCompiler
import LoomCore
import LoomNavigation
@testable import LoomUI
import XCTest

final class ElementPictureTests: XCTestCase {
    private static let button = """
    ZStack(alignment: .topLeading) {
        Rect().fill("#ffff00").frame(width: 60, height: 60)
        Rect().fill("#0000ff").frame(width: 40, height: 40).margin(leading: 10, top: 10).id("blob")
        Rect().fill("#ff0000").frame(width: 10, height: 10).margin(leading: 25, top: 25).id("icon")
        Rect().fill("#00ff00").frame(width: 10, height: 10).margin(leading: 45, top: 45).id("lock")
    }.frame(width: 60, height: 60, alignment: .topLeading)
    """
    private var stage: DesktopStage?

    override func tearDown() { stage = nil }

    private func show(_ source: String, size: CGSize = CGSize(width: 60, height: 60)) throws -> LoomView {
        let window = LoomViewWindow(size: size)
        let view = LoomView(document: try LoomCompiler.compile(source), context: LoomUIContext(theme: .light, localize: { $0 }), frame: window.root.bounds, trust: .app)
        window.root.addSubview(view)
        stage = try DesktopStage(window, title: "Picture")
        draw()
        return view
    }

    private func draw() {
        guard let stage else { return }
        stage.screen.frame(stage.window.root.frame.size, scale: 1, time: 0)
    }

    private func colors(_ image: LoomPixelImage?, _ points: [(x: Int, y: Int)]) throws -> [String] {
        let image = try XCTUnwrap(image)
        let names: [[UInt8]: String] = [[0, 255, 255, 255]: "yellow", [0, 255, 0, 255]: "green", [0, 0, 255, 255]: "red", [255, 0, 0, 255]: "blue", [0, 0, 0, 0]: "clear"]
        return points.map { x, y in
            let pixel = Array(image.pixels[(y * image.bytesPerRow + x * 4)...].prefix(4))
            return names[pixel] ?? "\(pixel)"
        }
    }

    func testThePictureOfAnElementShowsWhatIsSeenInItsPlace() throws {
        let view = try show(Self.button), picture = try XCTUnwrap(view.snapshot(id: "blob"))
        XCTAssertEqual([picture.width, picture.height], [40, 40])
        XCTAssertEqual(try colors(picture, [(2, 2), (20, 20), (37, 37)]), ["blue", "red", "green"])
        view.setInteractionHidden(true, id: "lock")
        XCTAssertEqual(try colors(view.snapshot(id: "blob"), [(2, 2), (20, 20), (37, 37)]), ["blue", "red", "blue"])
    }

    func testAHiddenElementIsInItsPictureAndStaysHidden() throws {
        let view = try show(Self.button)
        view.setInteractionHidden(true, id: "blob")
        draw()
        XCTAssertEqual(try colors(view.snapshot(id: "blob"), [(2, 2), (20, 20)]), ["blue", "red"])
        XCTAssertEqual(try colors(view.snapshotImage(scale: 1), [(12, 12), (30, 30)]), ["yellow", "red"])
        view.setInteractionHidden(false, id: "blob")
        XCTAssertEqual(try colors(view.snapshotImage(scale: 1), [(12, 12), (30, 30)]), ["blue", "red"])
    }
}
#endif
