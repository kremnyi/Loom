import AppKit
import XCTest
@testable import LoomUI

final class MagnifyTests: XCTestCase {
    private func make() -> (LoomMagnifyView, NSView, NSWindow) {
        let content = NSView(frame: .zero)
        let view = LoomMagnifyView(content, contentSize: NSSize(width: 160, height: 100))
        let window = makeWindow(frame: NSRect(x: 0, y: 0, width: 240, height: 160), deferred: true)
        view.frame = NSRect(x: 0, y: 0, width: 240, height: 160)
        window.contentView?.addSubview(view)
        view.layoutSubtreeIfNeeded()
        return (view, content, window)
    }

    func testViewIsFreedWithPendingCallbacks() {
        weak var weakView: LoomMagnifyView?
        autoreleasepool {
            let (view, _, window) = make()
            view.onMagnify = { _ in }
            view.zoomIn()
            weakView = view
            view.removeFromSuperview()
            window.close()
        }
        XCTAssertNil(weakView)
    }
}
