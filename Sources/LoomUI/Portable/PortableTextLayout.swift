import Foundation
import LoomCore
import LoomGeometry

extension LoomCoreTextBackend {
    public func lineHeight(_ font: FontSpec, palette: LoomTextPalette) -> CGFloat {
        let resolved = LoomTextMetrics.font(font, theme: palette as? LoomTheme)
        return LoomTextBaseline.lineHeight(resolved)
    }

    func make(_ request: LoomTextRequest, theme: LoomTheme, nativeFont: LoomFont?, nativeInk: LoomColor?, nativeFaces: NativeFaces?) -> LoomCoreTextLayout? {
        let rich = request.text.rich
        let quotes = rich.quotes
        guard let attributed = LoomSpanShaper.attributed(rich, font: request.font, color: request.color, theme: theme, resolvesInk: true,
                                                       nativeFont: nativeFont, nativeInk: nativeInk, nativeFaces: nativeFaces, allowsQuotes: request.lineMode == .standard) else { return nil }
        let label = Label(storage: LoomTextInk.forLayout(attributed.text))
        let shaped: Shaped
        var boxes: [TextQuote] = []
        if quotes.isEmpty {
            guard let result = Self.shape(label.storage, maxWidth: request.maxWidth, alignment: request.alignment,
                                          lineLimit: request.lineLimit == 0 ? nil : request.lineLimit,
                                          truncation: Self.truncation(request.truncation), mode: request.lineMode, alignsToSystemBaseline: request.alignsToSystemBaseline,
                                          wrapsBeforeTruncating: request.wrapsBeforeTruncating,
                                          embedded: nativeFaces == nil ? [] : attributed.emojis.map(\.range), pixelScale: request.pixelScale) else { return nil }
            shaped = result
        } else {
            let font = nativeFont ?? LoomTextMetrics.font(request.font, theme: theme)
            let height = LoomTextBaseline.lineHeight(font)
            let breaker = label.breaker
            let result = TextSystem.quotedLines(breaker, text: label.storage, width: request.maxWidth, limit: request.lineLimit > 0 ? request.lineLimit : Int.max,
                                                quotes: quotes, lineHeight: height, spacing: LoomTextBaseline.spacing(lineHeight: height), truncation: Int(request.truncation.rawValue),
                                                attrs: Style(font: font), font: request.font, theme: theme)
            boxes = result.boxes
            shaped = Shaped(lines: result.lines, origins: result.origins, size: CGSize(width: result.width, height: result.height),
                            lineHeight: height, truncated: result.truncated)
        }
        let length = attributed.text.length
        let placed = attributed.emojis.filter { $0.range.location >= 0 && $0.range.length > 0 && NSMaxRange($0.range) <= length }
        let emojis: [(range: NSRange, id: String, rect: CGRect)]
        if let paragraph = shaped.paragraph, nativeFaces != nil {
            emojis = paragraph.embeddedItems.compactMap { item in
                attributed.emojis.indices.contains(item.index) ? (range: item.range, id: attributed.emojis[item.index].id, rect: item.rect) : nil
            }
        } else {
            let rects = placed.isEmpty ? [] : LoomEmbeddedText.rects(placed.map(\.range), lines: shaped.lines, origins: shaped.origins)
            emojis = zip(placed, rects).compactMap { emoji, rect in rect.map { (range: emoji.range, id: emoji.id, rect: $0) } }
        }
        guard var host = LoomHostTextLayout(lines: shaped.lines, origins: shaped.origins, size: shaped.size, lineHeight: shaped.lineHeight,
                                            string: attributed.text.string, paletteIdentity: theme.identity, supported: true,
                                            emojis: emojis, trusted: true) else { return nil }
        if !request.text.isPlain {
            host.attach(request.text, quotes: boxes, scale: theme.resolvedImageScale(fallback: request.pixelScale ?? 2))
        }
        if !attributed.links.isEmpty { host = host.withLinks(attributed.links, paletteIdentity: theme.identity) }
        return LoomCoreTextLayout(host: host, truncated: shaped.truncated,
                                  selectionText: nativeFont == nil ? nil : attributed.text.copy() as? NSAttributedString,
                                  paragraph: shaped.paragraph)
    }

    static func shape(_ text: NSAttributedString, maxWidth: CGFloat, alignment: LoomTextAlignment, lineLimit: Int?, truncation: LoomLineTruncation, mode: LoomTextLineMode = .standard,
                      alignsToSystemBaseline: Bool = true, wrapsBeforeTruncating: Bool = false, embedded: [NSRange] = [], pixelScale: CGFloat? = nil) -> Shaped? {
        guard text.length > 0, maxWidth.isFinite, maxWidth > 0 else { return nil }

        if mode == .textView {
            guard LoomFont.attribute(text.attribute(.font, at: 0, effectiveRange: nil)) != nil else { return nil }
            var options = TextSystem.AttributedParagraphOptions()
            options.rules = .textView
            options.lineLimit = lineLimit
            options.truncation = truncation
            options.penFlush = alignment == .center ? 0.5 : alignment == .trailing ? 1 : 0
            options.embeddedPixelScale = pixelScale
            let paragraph = TextSystem.AttributedParagraph(LoomCoreTextBackend.Label(storage: text), embeddedRanges: embedded, undecoratedRanges: embedded).shape(width: maxWidth, options: options)
            guard !paragraph.lines.isEmpty else { return nil }
            return Shaped(lines: paragraph.lines.map(\.line), origins: paragraph.glyphOrigins(), size: paragraph.size,
                          lineHeight: paragraph.lineHeight, truncated: paragraph.truncated, paragraph: paragraph)
        }
        return stacked(text, width: maxWidth, lineLimit: lineLimit, alignment: alignment, truncation: truncation, mode: mode,
                       alignsToSystemBaseline: alignsToSystemBaseline, wrapsBeforeTruncating: wrapsBeforeTruncating)
    }
}

extension LoomCoreTextBackend.Label {
    public func layout(width: CGFloat, lineLimit: Int? = nil, alignment: LoomTextAlignment = .leading, truncation: LoomLineTruncation = .end) -> LoomHostTextLayout? {
        TextSystem.shapeAttributedText(storage, maxWidth: width, alignment: alignment, lineLimit: lineLimit, truncation: truncation)
    }

    public func singleLine(maxWidth: CGFloat) -> LoomHostTextLayout? {
        TextSystem.prepareSingleLine(storage, maxWidth: maxWidth)
    }

    func stacked(width: CGFloat, lineLimit: Int? = nil, alignment: LoomTextAlignment = .leading, truncation: LoomLineTruncation = .end, mode: LoomTextLineMode = .standard, wrapsBeforeTruncating: Bool = false) -> LoomCoreTextBackend.Shaped? {
        LoomCoreTextBackend.stacked(storage, width: width, lineLimit: lineLimit, alignment: alignment, truncation: truncation, mode: mode, wrapsBeforeTruncating: wrapsBeforeTruncating)
    }
}

extension LoomCoreTextBackend {
    static func stacked(_ text: NSAttributedString, width maxWidth: CGFloat, lineLimit: Int?, alignment: LoomTextAlignment, truncation: LoomLineTruncation,
                        mode: LoomTextLineMode, alignsToSystemBaseline: Bool = false, wrapsBeforeTruncating: Bool = false) -> Shaped? {
        #if canImport(CoreText)
        guard text.length > 0, let font = LoomFont.attribute(text.attribute(.font, at: 0, effectiveRange: nil)) else { return nil }
        guard let shaped = LoomTypesetter.lines(text, maxWidth: maxWidth, lineLimit: lineLimit, truncation: truncation, mode: mode, wrapsBeforeTruncating: wrapsBeforeTruncating, token: { site in
            switch site {
            case let .attributes(at):
                return LoomTypesetter.line(NSAttributedString(string: "…", attributes: text.attributes(at: at, effectiveRange: nil)))
            case let .lastLine(start, breaker):
                let colorIndex = min(text.length - 1, breaker.clusterEnd(at: start, width: maxWidth))
                let color = text.attribute(LoomTextInk.key, at: colorIndex, effectiveRange: nil) ?? LoomTextInk.value(.black)
                return LoomTypesetter.line(NSAttributedString(string: "…", attributes: [.font: font, LoomTextInk.key: color, LoomCoreTextBackend.truncationTokenKey: true]))
            }
        }) else { return nil }
        let lines = shaped.lines, lineHeight = shaped.lineHeight, spacing = shaped.spacing, width = shaped.width, truncated = shaped.truncated
        let lift = mode != .compact && alignsToSystemBaseline ? LoomTextBaseline.lift(font, lineHeight: lineHeight, spacing: spacing) : 0
        let origins = LoomStackedLines.origins(lines, width: width, height: lineHeight, spacing: spacing, alignment: alignment, mode: mode,
                                               lineLimit: lineLimit, wrapsBeforeTruncating: wrapsBeforeTruncating, lift: lift)
        let size = CGSize(width: width, height: CGFloat(lines.count) * (lineHeight + spacing))
        return Shaped(lines: lines, origins: origins, size: size, lineHeight: lineHeight, truncated: truncated)
        #else
        return LoomStackedLines(LoomTypesetter.clusters(text), maxWidth: maxWidth, alignment: alignment, lineLimit: lineLimit, truncation: truncation, mode: mode, wrapsBeforeTruncating: wrapsBeforeTruncating).map {
            Shaped(lines: $0.lines, origins: $0.origins, size: $0.size, lineHeight: $0.lineHeight, truncated: $0.truncated)
        }
        #endif
    }
}

extension TextSystem {
    public static func prepareSingleLine(_ text: NSAttributedString, maxWidth: CGFloat) -> LoomHostTextLayout? {
        prepareSingleLine(text, maxWidth: maxWidth, centered: true)
    }

    public static func prepareSingleLine(_ text: NSAttributedString, maxWidth: CGFloat, centered: Bool) -> LoomHostTextLayout? {
        shapeAttributedText(text, maxWidth: maxWidth, alignment: centered ? .center : .leading, mode: .singleLine)
    }

    public static func prepareParagraph(_ text: NSAttributedString, maxWidth: CGFloat, centered: Bool) -> LoomHostTextLayout? {
        return shapeAttributedText(text, maxWidth: maxWidth, alignment: centered ? .center : .leading)
    }

    public static func shapeAttributedText(_ text: NSAttributedString, maxWidth: CGFloat, alignment: AttributedTextAlignment, lineLimit: Int? = nil, truncation: LoomLineTruncation = .end, mode: LoomTextLineMode = .standard, vouchedKeys: Set<String> = []) -> LoomHostTextLayout? {
        guard let shaped = LoomCoreTextBackend.shape(text, maxWidth: maxWidth, alignment: alignment, lineLimit: lineLimit, truncation: truncation, mode: mode) else { return nil }
        return LoomHostTextLayout(lines: shaped.lines, origins: shaped.origins, size: shaped.size, lineHeight: shaped.lineHeight,
                                  string: text, paletteIdentity: 0, supported: true, vouchedKeys: vouchedKeys)
    }
}
