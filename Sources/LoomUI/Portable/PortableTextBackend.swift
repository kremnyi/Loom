#if LOOM_PORTABLE
import Foundation
import LoomCore
import LoomGeometry

public enum LoomLabelAlignment: Int {
    case left, right, center, justified, natural

    var text: LoomTextAlignment {
        switch self {
        case .left, .justified: return .leading
        case .right: return .trailing
        case .center: return .center
        case .natural: return .natural
        }
    }
}

public enum LoomLabelLineBreak: Int {
    case byWordWrapping, byCharWrapping, byClipping, byTruncatingHead, byTruncatingTail, byTruncatingMiddle
}

public typealias LoomLabelAttachment = LoomTextInlineAttachment

extension LoomLabelAlignment {
    func paragraphValue(_ lineBreak: LoomLabelLineBreak?) -> Any { rawValue }
}

extension LoomTextInk {
    static let key = LoomCoreTextBackend.colorKey
    static let standard: Any = LoomColor.black
    static let fromContext: [NSAttributedString.Key: Any] = [:]

    static func value(_ color: LoomColor) -> Any { color }
}

public final class LoomCoreTextBackend: LoomTextBackend {
    static let alignmentKey = NSAttributedString.Key("LoomAlignment")
    #if canImport(CoreText)
    static let colorKey = NSAttributedString.Key("CTForegroundColor")
    #else
    static let colorKey = NSAttributedString.Key.foregroundColor
    #endif

    public func width(_ text: String, font: FontSpec, trailingWhitespace: Bool, palette: LoomTextPalette) -> CGFloat {
        guard !text.isEmpty else { return 0 }
        let metrics = Label(text, font: LoomTextMetrics.font(font, theme: palette as? LoomTheme)).line.metrics
        return trailingWhitespace ? metrics.width : metrics.inkWidth
    }

    public func coreLayout(_ request: LoomTextRequest, theme: LoomTheme, nativeFont: LoomFont? = nil, nativeInk: LoomColor? = nil,
                           nativeFaces: NativeFaces? = nil) -> LoomCoreTextLayout? {
        guard !request.text.string.isEmpty, request.maxWidth.isFinite, request.maxWidth > 0 else { return nil }
        return make(request, theme: theme, nativeFont: nativeFont, nativeInk: nativeInk, nativeFaces: nativeFaces)
    }

    public static func line(_ text: String, font: LoomFont? = nil, ink: LoomColor? = nil, kern: CGFloat? = nil, fromContext: Bool = false) -> LoomShapedLine {
        Label(text, font: font ?? .systemFont(ofSize: 12), color: fromContext ? nil : ink, kern: kern).line
    }

    public static func fittedLine(_ text: String, font: LoomFont, ink: LoomColor? = nil, kern: CGFloat? = nil, width: CGFloat) -> LoomShapedLine {
        let full = Label(text, font: font, color: ink, kern: kern)
        return full.stacked(width: width, mode: .singleLine)?.lines.first ?? full.line
    }
}

extension LoomCoreTextBackend.Label {
    public var size: CGSize { stacked(width: .greatestFiniteMagnitude)?.size ?? .zero }
    public var typesetter: LoomTypesetter.Breaker { LoomTypesetter.breaker(storage) }
}
#endif
