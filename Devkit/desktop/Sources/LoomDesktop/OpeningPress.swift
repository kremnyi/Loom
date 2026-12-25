#if LOOM_PORTABLE
import Foundation
@_spi(LoomDesktop) import LoomUI

extension Screen {
    func tapOnPress(_ activate: () -> Void) {
        if let hostingView { hostingView.tapOnPress(activate) } else { activate() }
    }

    func openingPressDidPresent() {
        cancelLongPress()
        cancelReorder()
    }

    func openingPressDidFinish(at point: CGPoint?) {
        gesture = nil
        if let point { pressedPoint = point }
        settlePress()
        loom_host_redraw()
    }
}
#else
extension Screen {
    func tapOnPress(_ activate: () -> Void) { activate() }
}
#endif
