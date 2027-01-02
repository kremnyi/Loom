import Foundation
@testable import LoomUI
import XCTest

final class PluginHostPlanTests: XCTestCase {
    func testKeyNameMapsNavigationEditingAndFallbackCharacters() {
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 123, charactersIgnoringModifiers: "A"), "left")
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 124, charactersIgnoringModifiers: nil), "right")
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 125, charactersIgnoringModifiers: nil), "down")
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 126, charactersIgnoringModifiers: nil), "up")
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 49, charactersIgnoringModifiers: " "), "space")
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 36, charactersIgnoringModifiers: "\r"), "return")
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 76, charactersIgnoringModifiers: nil), "return")
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 53, charactersIgnoringModifiers: nil), "escape")
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 48, charactersIgnoringModifiers: "\t"), "tab")
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 51, charactersIgnoringModifiers: nil), "delete")
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 116, charactersIgnoringModifiers: "\u{f72c}"), "pageUp")
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 0, charactersIgnoringModifiers: "W"), "w")
        XCTAssertEqual(LoomPlugins.keyName(keyCode: 0, charactersIgnoringModifiers: nil), "")
    }
}
