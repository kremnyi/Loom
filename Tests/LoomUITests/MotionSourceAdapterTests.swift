import AppKit
import XCTest
@testable import LoomCore
@testable import LoomTools
@testable import LoomUI

final class MotionSourceAdapterTests: XCTestCase {
    func testHostsInstallTheWorkspaceSource() throws {
        LoomAccessibilityDisplay.installMotionSource()
        let source = try XCTUnwrap(LoomStandardLibrary.reduceMotionSource)
        XCTAssertEqual(source.current(), NSWorkspace.shared.accessibilityDisplayShouldReduceMotion)
        var changes = 0
        let cancel = source.observe { changes += 1 }
        let center = NSWorkspace.shared.notificationCenter
        center.post(name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil)
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.1))
        XCTAssertEqual(changes, 1)
        cancel()
        center.post(name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil)
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.1))
        XCTAssertEqual(changes, 1)
    }

    #if DEBUG
    func testInspectorTokensAreLongAndDistinct() {
        let tokens = (0 ..< 64).map { _ in DevInspectorToken.generate() }
        XCTAssertTrue(tokens.allSatisfy { $0.count == 64 && $0.allSatisfy(\.isHexDigit) })
        XCTAssertEqual(Set(tokens).count, tokens.count)
    }
    #endif
}
