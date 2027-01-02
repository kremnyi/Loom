@testable import LoomDesktop
@testable import LoomRenderer
import LoomCompiler
import LoomCore
import XCTest

final class IconSetTests: XCTestCase {
    private func icons() throws -> LoomIconCatalog {
        let square = try LoomSVG.compile(##"<svg width="20" height="10"><rect width="20" height="10" fill="#ff0000"/></svg>"##).vector
        return try LoomIconCatalog(bytes: LoomVectorTable.encode([("card", square)]))
    }

    private func shot(_ body: String) throws -> Data {
        let folder = try temporaryFolder(), page = folder.appendingPathComponent("page.loom"), file = folder.appendingPathComponent("shot.png")
        try "ZStack { \(body) }".write(to: page, atomically: true, encoding: .utf8)
        let options = try Options([page.path, "--size", "60x60", "--shot", file.path]), screen = try Screen(options)
        screen.images.wear(icons: try icons(), pictures: nil)
        XCTAssertTrue(try runLed(screen, options))
        return try Data(contentsOf: file)
    }

    func testACheckmarkOfASetFillsItsFrame() throws {
        let frame = ".frame(width: 40, height: 40)"
        XCTAssertEqual(try shot("Image(\"card\").checkmark(\"card\").selected(true)" + frame), try shot("Image(\"card\")" + frame))
    }

    func testASetLeavesOtherNamesMissing() throws {
        let images = Images()
        images.wear(icons: try icons(), pictures: nil)
        XCTAssertEqual(images.size("card"), CGSize(width: 20, height: 10))
        XCTAssertTrue(images.takesInk("card"))
        XCTAssertNil(images.art("bell"))
        XCTAssertNil(images.art("theme:card:red"))
        XCTAssertFalse(images.takesInk("bell"))
    }
}
