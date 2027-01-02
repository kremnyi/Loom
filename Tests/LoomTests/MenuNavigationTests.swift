import LoomCore
import XCTest

final class MenuNavigationTests: XCTestCase {
    private let separator = LoomMenuEntry(title: "", separator: true)

    func testPurifyCleansTheSeparatorsOfSubmenus() {
        let copy = LoomMenuEntry(title: "Copy")
        let inner = LoomMenuEntry(title: "Inner", submenu: [copy, separator])
        let outer = LoomMenuEntry(title: "More", submenu: [separator, inner, separator, separator, copy, separator])
        let submenu = LoomMenuEntry.purify([outer])[0].submenu
        XCTAssertEqual(submenu.map(\.title), ["Inner", "", "Copy"])
        XCTAssertEqual(submenu.first?.submenu.map(\.title), ["Copy"])
    }

    func testAReturnKeyIsNamedWithItsModifiers() {
        let label = { LoomMenuNavigation.returnKeyEquivalent(key: $0, modifiers: [.control, .option, .shift, .command]) }
        XCTAssertEqual(label("\r"), "⌃⌥⇧⌘↩")
        XCTAssertEqual(label("\u{3}"), "⌃⌥⇧⌘⌤")
        XCTAssertNil(label("r"))
    }
}
