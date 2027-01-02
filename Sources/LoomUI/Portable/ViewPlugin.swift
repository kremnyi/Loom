import Foundation
import LoomCore

public enum LoomPlugins {
    public static func keyName(_ event: LoomInputEvent) -> String {
        keyName(keyCode: event.keyCode, charactersIgnoringModifiers: event.charactersIgnoringModifiers)
    }

    static func keyName(keyCode: UInt16, charactersIgnoringModifiers: String?) -> String {
        keyCode == 48 ? "tab" : LoomKeyNames.navigation(keyCode) ?? (charactersIgnoringModifiers ?? "").lowercased()
    }
}
