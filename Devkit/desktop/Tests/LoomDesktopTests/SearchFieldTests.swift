@testable import LoomDesktop
@testable import LoomRenderer
import LoomCompiler
import LoomCore
import XCTest

final class SearchFieldTests: ScreenTestCase {
    override var size: CGSize { CGSize(width: 300, height: 30) }

    private func value(_ screen: Screen) -> String? {
        events = []
        screen.send("read")
        return events.last
    }

    private static func bound(_ query: String, _ options: String = "", chrome: Bool = true) -> String {
        """
        state query = "\(query)"
        on read() { emit("query", query) }
        VStack { SearchField("Search", text: $query, chrome: \(chrome))\(options) }
        """
    }

    func testThemeIconsTintOnlyTheMagnifierAndTokenClearButton() throws {
        let folder = try temporaryFolder()
        var icons: [String: [UInt8]] = [:]
        func shot(_ field: String) throws -> Data {
            let page = folder.appendingPathComponent("page.loom"), file = folder.appendingPathComponent("shot.png")
            try Data("state query = \"a\"\nVStack { \(field).frame(width: 300, height: 30) }".utf8).write(to: page)
            let options = try Options([page.path, "--size", "300x30", "--shot", file.path]), screen = try Screen(options)
            screen.images.wear(icons: nil, pictures: { name in icons[name].map { color in ((0..<256).flatMap { _ in color }, 16, 1) } })
            XCTAssertTrue(try runLed(screen, options))
            return try Data(contentsOf: file)
        }
        let search = "SearchField(\"Find\", text: $query)", tinted = search + ".tint(.red)"
        let tokens = "TokenField(\"Find\", text: $query, tokens: [[\"id\": 1, \"title\": \"One\"]])"
        let plain = try shot(search), token = try shot(tokens)
        icons["icon.searchField"] = [0, 255, 0, 255]
        let green = try shot(search), red = try shot(tinted)
        XCTAssertNotEqual(green, plain)
        icons["icon.searchField"] = [255, 0, 0, 255]
        XCTAssertNotEqual(try shot(search), green)
        XCTAssertEqual(try shot(tinted), red)
        icons["icon.searchClear"] = [0, 255, 0, 255]
        let clear = try shot(tinted), chip = try shot(tokens)
        XCTAssertNotEqual(clear, red)
        XCTAssertNotEqual(chip, token)
        icons["icon.searchClear"] = [255, 0, 0, 255]
        XCTAssertNotEqual(try shot(tinted), clear)
        XCTAssertEqual(try shot(tokens), chip)
    }
}
