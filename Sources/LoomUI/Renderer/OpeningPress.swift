import Foundation
@_spi(LoomDesktop) import LoomUI

extension Screen {
    public func openingPressDidPresent() {
        _ = hostedPage?.readMotion()
        _ = inputRustPage(at: .zero, events: [[.int(37)]])
        cancelReorder()
    }

    public func openingPressDidFinish(at point: CGPoint?) {
        gestures.drag = nil
        settlePress(at: point)
        for screen in sequence(first: self, next: \.parent) { screen.pressedChild = nil }
        requestHostFrame(179)
    }
}
