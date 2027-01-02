import CLoomBridge
import LoomCore
@testable import LoomUI
import XCTest

final class MenuKeyPressTests: XCTestCase {
    private func key(_ code: UInt16, _ characters: String = "", _ modifiers: LoomModifierFlags = []) -> InputEventStub {
        InputEventStub(.keyDown, key: code, characters: characters, modifiers: modifiers)
    }

    func testReturnKeysMatchTheEntryWithTheSameModifiers() {
        let label = LoomMenuNavigation.returnKeyEquivalent(key: "\r", modifiers: [.command, .shift])
        XCTAssertEqual(label, "⇧⌘↩")
        for code: UInt16 in [36, 76] {
            let press = LoomMenuStroke(key(code, "\r", [.command, .shift]))
            XCTAssertEqual(LoomKeyNames.navigation(press.code), "return")
            XCTAssertEqual(LoomMenuNavigation.returnKeyEquivalent(key: "\r", modifiers: .init(rawValue: UInt(press.modifiers))), "⇧⌘↩")
        }
        XCTAssertNotEqual(LoomKeyNames.navigation(LoomMenuStroke(key(0, "a", [.command, .shift])).code), "return")
    }

    func testAKeyEventBecomesAPress() {
        XCTAssertEqual(LoomKeyNames.navigation(LoomMenuStroke(key(125)).code), "down")
        XCTAssertEqual(LoomKeyNames.navigation(LoomMenuStroke(key(53)).code), "escape")
        let event = key(8, "c", .command)
        let copy = LoomMenuStroke(event, priority: true)
        XCTAssertEqual(copy.code, 8)
        XCTAssertTrue(copy.priority)
        XCTAssertEqual(UInt(copy.modifiers), LoomModifierFlags.command.rawValue)
        XCTAssertFalse(copy.repeated)
    }
}
