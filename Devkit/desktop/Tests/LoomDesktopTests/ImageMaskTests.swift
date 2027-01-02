import LoomApp; @testable import LoomDesktop
@testable import LoomRenderer
import LoomCompiler
import LoomCore
import XCTest
import LoomUI

final class ImageMaskTests: XCTestCase {
    private let content = """
    ZStack {
        Rect().fill("red")
        Rect().fill("blue").frame(width: 35, height: 18).offset(x: 11, y: 3)
    }.frame(width: 120, height: 90)
    """

    private func icons() throws -> LoomIconCatalog {
        let svg = """
        <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 60">
          <path d="M0 0H120L55 60H0Z" fill="red"/>
          <path d="M75 35H120V60H75Z" fill="blue" fill-opacity=".4"/>
        </svg>
        """
        return try LoomIconCatalog(bytes: LoomVectorTable.encode([("icon.Wedge", LoomSVG.compile(svg).vector)]))
    }

    private func shot(_ suffix: String) throws -> Data {
        let folder = try temporaryFolder(), document = folder.appendingPathComponent("mask.loom")
        let file = folder.appendingPathComponent(UUID().uuidString + ".png")
        let source = "ZStack { \(self.content)\(suffix) }.frame(width: 140, height: 110)"
        try source.write(to: document, atomically: true, encoding: .utf8)
        let options = try Options([document.path, "--size", "140x110", "--scale", "1", "--shot", file.path])
        let screen = try Screen(options)
        screen.images.wear(icons: try icons(), pictures: nil)
        XCTAssertTrue(try Desktop.run(screen, options))
        return try Data(contentsOf: file)
    }

    func testMissingImageAndUnsupportedVectorSliceLeaveContentVisible() throws {
        let plain = try shot("")
        XCTAssertEqual(try shot(#".mask(image: "icon.Missing")"#), plain)
        XCTAssertEqual(try shot(#".mask(image: "icon.Wedge", slice: "nine 8")"#), plain)
    }
}
