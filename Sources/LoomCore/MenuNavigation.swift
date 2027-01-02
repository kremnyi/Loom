import Foundation

public struct LoomMenuEntry {
    public var title: String, enabled: Bool, separator: Bool, key: String
    public var submenu: [LoomMenuEntry], data: Value, id = Value.null, menuHeightLimit: CGFloat?
    public var hovers: Bool, source: AnyObject?, inert = false, picksWithSubmenu = false
    public var loadSubmenu: ((@escaping ([LoomMenuEntry]) -> Void) -> Void)?

    public init(title: String, enabled: Bool = true, separator: Bool = false, key: String = "", submenu: [LoomMenuEntry] = [], data: Value = .null, hovers: Bool = false, source: AnyObject? = nil, loadSubmenu: ((@escaping ([LoomMenuEntry]) -> Void) -> Void)? = nil) {
        (self.title, self.enabled, self.separator, self.key) = (title, enabled, separator, key)
        (self.submenu, self.data, self.hovers, self.source, self.loadSubmenu) = (submenu, data, hovers, source, loadSubmenu)
    }

    package var menuFlags: UInt8 {
        var bits: UInt8 = separator ? 1 : 0
        if inert { bits |= 2 }
        if enabled { bits |= 4 }
        if hasSubmenu { bits |= 8 }
        if picksWithSubmenu { bits |= 16 }
        if hovers { bits |= 32 }
        return bits
    }

    public var selectable: Bool { !separator && !inert }

    public var hasSubmenu: Bool { !submenu.isEmpty || loadSubmenu != nil }

    public static func purify(_ entries: [LoomMenuEntry]) -> [LoomMenuEntry] {
        var kept: [LoomMenuEntry] = []
        for var entry in entries {
            if entry.separator && (kept.last?.separator ?? true) { continue }
            if !entry.submenu.isEmpty { entry.submenu = purify(entry.submenu) }
            kept.append(entry)
        }
        if kept.last?.separator == true { kept.removeLast() }
        return kept
    }
}

public enum LoomMenuNavigation {
    public static func returnKeyEquivalent(key: String, modifiers: LoomModifierFlags) -> String? {
        guard key == "\r" || key == "\u{3}" else { return nil }
        let marks: [(LoomModifierFlags, String)] = [(.control, "⌃"), (.option, "⌥"), (.shift, "⇧"), (.command, "⌘")]
        return marks.filter { modifiers.contains($0.0) }.map(\.1).joined() + (key == "\r" ? "↩" : "⌤")
    }

    package static func typed(_ characters: String) -> String {
        let scalars = characters.unicodeScalars, isWord: (Unicode.Scalar) -> Bool = { $0.properties.isAlphabetic || $0.properties.numericType != nil }
        guard let start = scalars.firstIndex(where: isWord), let last = scalars.lastIndex(where: isWord) else { return "" }
        return String(scalars[start...last])
    }
}
