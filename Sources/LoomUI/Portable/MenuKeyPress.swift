import CLoomBridge
import Foundation
import LoomCore

extension LoomMenuStroke {
    init(_ event: LoomInputEvent, priority: Bool = false) {
        self.init(time: ProcessInfo.processInfo.systemUptime, modifiers: UInt32(truncatingIfNeeded: event.eventModifiers.rawValue),
                  code: event.keyCode, rtl: LoomPlatformView.interfaceRightToLeft, repeated: event.isARepeat,
                  priority: priority, down: event.eventKind == .keyDown)
    }
}
