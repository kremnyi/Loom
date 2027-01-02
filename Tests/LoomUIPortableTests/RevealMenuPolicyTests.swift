@testable import LoomUI
import XCTest

final class RevealMenuPolicyTests: XCTestCase {
    func testMenuLabels() {
        let title = String(repeating: "é", count: 30), item = ContextMenuItem(title + "!")
        XCTAssertEqual(item.title, title + "…")
        XCTAssertEqual(ContextMenuItem(title + "!", removeTail: false).title, title + "!")
        XCTAssertEqual(item, ContextMenuItem(title + "!"))
        XCTAssertNotEqual(ContextMenuItem(title + "!", state: .on), item)
        XCTAssertEqual(LoomContextMenuKeyEquivalent.cmdc.rawValue, "⌘C")
    }
}
