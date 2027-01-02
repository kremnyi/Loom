import AppKit
import LoomCore
import LoomUI

extension EditorDesignPalette.ColorValue {
    var color: NSColor { EditorDesign.color(hex, alpha: alpha) }
}

struct EditorDesign {
    static func color(_ hex: UInt32, alpha: CGFloat = 1) -> NSColor {
        NSColor(srgbRed: CGFloat((hex >> 16) & 0xff) / 255,
                green: CGFloat((hex >> 8) & 0xff) / 255,
                blue: CGFloat(hex & 0xff) / 255,
                alpha: alpha)
    }

    static func chromeTheme(dark: Bool) -> LoomTheme {
        LoomTheme(colors: EditorDesignPalette.chromeColors(dark: dark).mapValues { LoomTheme.rgb($0.hex, CGFloat($0.alpha)) }, isDark: dark)
    }
}
