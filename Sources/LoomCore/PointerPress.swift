import Foundation

public enum LoomPointerPress {
    public static let holdDelay = 0.35

    public static func canActivate(_ element: Element, isBusy: Bool) -> Bool {
        !(element.kind == .button && element.style.disabled) && !isBusy
    }
}
