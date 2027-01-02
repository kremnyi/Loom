import Foundation

public enum LoomPinchRule {
    public static func action(_ kind: LoomEventKind, on e: Element) -> Int32? {
        kind == .rotate ? e.style.onRotate : e.style.onMagnify
    }
}

package extension LoomGestureHost {
    func activePointerTarget(_ handles: (Element) -> Bool) -> Element? {
        guard let e = heldElement, !e.style.disabled, !isBusy(e), handles(e) else { return nil }
        return e
    }
}
