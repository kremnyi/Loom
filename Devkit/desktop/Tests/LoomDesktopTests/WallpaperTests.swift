@testable import LoomDesktop
@testable import LoomRenderer
import LoomCompiler
@testable import LoomCore
import XCTest

final class WallpaperTests: XCTestCase {
    private func patterned(_ options: String, _ modifiers: String = "", colors: String = "[\"#6080a0\", \"#6080a0\"]", prepare: (Screen) throws -> Void = { _ in }) throws -> Data {
        let folder = try temporaryFolder()
        let source = "ZStack { Rect().gradient(colors: \(colors), type: \"wallpaper\"\(options)).frame(width: 120, height: 100)\(modifiers) }.fillWidth().fillHeight()"
        try Data(source.utf8).write(to: folder.appendingPathComponent("wall.loom"))
        let picture = folder.appendingPathComponent("out.png")
        let options = try Options([folder.appendingPathComponent("wall.loom").path, "--size", "160x120", "--shot", picture.path])
        let screen = try Screen(options)
        let stars = (0..<4096).flatMap { at -> [UInt8] in [UInt8(at % 64 * 4), UInt8(at / 64 * 4), 90, 255] }
        screen.images.wear(icons: nil, pictures: { $0 == "stars" ? (stars, 64, 1) : nil })
        try prepare(screen)
        XCTAssertTrue(try runLed(screen, options))
        return try Data(contentsOf: picture)
    }

    func testAPatternOfTheHostIsPaintedLikeAPatternOfTheDocument() throws {
        for options in ["", ", invert: true", ", patternSize: [300, 100]"] {
            var asked: [CGSize] = []
            let hosted = try patterned(", pattern: \"app:stars\"" + options) { screen in
                let images = screen.images
                guard case let .bitmap(id, scale)? = images.art("stars") else { return XCTFail("The picture isn't a bitmap") }
                images.asksHost = { $0 == "app:stars" }
                images.host = { name, size in
                    asked.append(size)
                    return name == "app:stars" ? HostPicture(id: id, scale: scale) : nil
                }
            }
            XCTAssertFalse(asked.isEmpty)
            XCTAssertEqual(hosted, try patterned(", pattern: \"stars\"" + options), options)
        }
        let pending = try patterned(", pattern: \"app:stars\"") { $0.images.asksHost = { $0 == "app:stars" } }
        XCTAssertEqual(pending, try patterned(""))
    }
}
