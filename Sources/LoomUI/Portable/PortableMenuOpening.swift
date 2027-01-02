#if LOOM_PORTABLE
import Foundation
import LoomCore

extension LoomView {
    func tapModifiers(onPress: Bool) -> Value { LoomView.keyModifiers((onPress ? pressTapEvent : activationEvent)?.eventModifiers ?? []) }

    func takesSecondaryPress(_ event: LoomPlatformEvent) -> Bool {
        releasePointerLock()
        let point = convert(event.locationInWindow, from: nil)
        if onHostSecondaryPointer?(event, point) == true { return true }
        updateIfPending()
        menuEvent = event
        defer { menuEvent = nil }
        return surface.opensMenu(at: point) == true
    }
}
#endif
