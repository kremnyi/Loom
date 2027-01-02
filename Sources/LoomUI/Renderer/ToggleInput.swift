import CLoomHost
import Foundation
import LoomCore

extension Screen {
    var holdsSwitch: Bool {
        guard let pressed = painter.pressed, pressed.kind == .toggle, !pressed.style.disabled else { return false }
        return painter.below(pressed, pressed)
    }

    func cancelToggle() -> Bool {
        var cancelled = false
        for child in nested.values where child.cancelToggle() { cancelled = true }
        guard holdsSwitch else { return cancelled }
        if drawsRustPage { hostedPointer([[.int(7)]], at: .zero, modifiers: 0) }
        painter.pressed = nil
        requestHostFrame(271)
        return true
    }
}
