import Foundation
import LoomCore
#if canImport(CoreText)
import CoreText
#endif

#if LOOM_PORTABLE
#if !canImport(CoreText)
extension LoomTypesetter {
    static func line(_ text: NSAttributedString) -> LoomShapedLine { clusters(text).breaker().rest(at: 0) }

    static func clusters(_ text: NSAttributedString) -> LoomClusterText {
        var runs: [LoomClusterText.Run] = []
        let source = text.string as NSString
        var font: LoomFont?
        text.enumerateAttributes(in: NSRange(location: 0, length: text.length)) { fields, range, _ in
            let current = LoomFont.attribute(fields[.font]) ?? font ?? .systemFont(ofSize: 12)
            font = current
            var style = LoomClusterStyle(font: current, color: LoomColor.attribute(fields[LoomCoreTextBackend.colorKey]), kern: number(fields[.kern]),
                                         strikethrough: number(fields[.strikethroughStyle]) != 0, underline: number(fields[.underlineStyle]) != 0)
            style.attachment = fields[spacerKey].map(number)
            runs.append(.init(source.substring(with: range), style: style))
        }
        return LoomClusterText(runs, shaper: LoomTextShapers.current)
    }

    private static func number(_ value: Any?) -> CGFloat {
        switch value {
        case let value as CGFloat: return value
        case let value as Double: return CGFloat(value)
        case let value as Int: return CGFloat(value)
        case let value as NSNumber: return CGFloat(value.doubleValue)
        default: return 0
        }
    }
}
#endif

extension LoomCoreTextBackend {
    struct Style {
        private var fields: [NSAttributedString.Key: Any]
        private(set) var plain = true

        init(font: LoomFont) { fields = [.font: font] }

        var font: LoomFont? { LoomFont.attribute(fields[.font]) }

        mutating func apply(_ key: TextKey, font: LoomFont) {
            guard key.kern != 0 || key.strike || key.underline else { return }
            plain = false
            if key.kern != 0 { fields[.kern] = Double(key.kern) }
            if key.strike, key.legacyStrike {
                fields[LoomCoreTextBackend.legacyStrikeKey] = LoomLegacyStrike.cap(font)
            } else if key.strike {
                fields[.strikethroughStyle] = 1
            }
            if key.underline { fields[LoomCoreTextBackend.underlineKey] = true }
        }

        mutating func setInk(_ index: Int?, color: LoomColor?) {
            plain = false
            fields[LoomCoreTextBackend.colorKey] = color
            fields[LoomCoreTextBackend.inkKey] = index
        }

        func label(_ text: String) -> Label { Label(storage: NSAttributedString(string: text, attributes: fields)) }

        func text(_ string: String) -> NSMutableAttributedString { NSMutableAttributedString(string: string, attributes: fields) }

        var hidden: [NSAttributedString.Key: Any] {
            var style = self
            style.setInk(nil, color: .clear)
            return style.fields
        }

        var truncationToken: LoomShapedLine {
            var token = fields
            token[LoomCoreTextBackend.truncationTokenKey] = true
            return LoomTypesetter.line(NSAttributedString(string: "…", attributes: token))
        }
    }

    static func foregroundColor(_ fields: [NSAttributedString.Key: Any]) -> LoomColor? { LoomColor.attribute(fields[colorKey]) }

    static func wordRange(_ text: String, at index: Int) -> NSRange {
        let text = text as NSString, unit = text.rangeOfComposedCharacterSequence(at: index), paragraph = text.paragraphRange(for: unit)
        guard let word = LoomTextEdit(text.substring(with: paragraph)).doubleClicked(at: index - paragraph.location) else { return unit }
        return NSUnionRange(unit, NSRange(location: paragraph.location + word.lowerBound, length: word.count))
    }
}

extension NSMutableAttributedString {
    func replaceFields(_ fields: [NSAttributedString.Key: Any], _ range: NSRange) { setAttributes(fields, range: range) }
    func useNativeColors() {}
}

extension LoomCoreTextBackend.Label {
    var characters: NSString { string as NSString }
    var containsNewline: Bool { string.rangeOfCharacter(from: .newlines) != nil }
    func contains(_ set: CharacterSet) -> Bool { string.rangeOfCharacter(from: set) != nil }

    func tailBreaker(at start: Int, paragraphStart: (Int) -> Int) -> LoomTypesetter.Breaker? { nil }

    func matches(_ previous: Self, from start: Int, to end: Int) -> Bool {
        guard start < end, end < length, end < previous.length else { return false }
        let range = NSRange(location: start, length: end - start)
        return storage.attributedSubstring(from: range).isEqual(to: previous.storage.attributedSubstring(from: range))
    }

    func collectInks(_ used: inout Set<Int>, limit: Int) {
        var range = NSRange()
        while NSMaxRange(range) < length {
            if let index = storage.attribute(LoomCoreTextBackend.inkKey, at: NSMaxRange(range), effectiveRange: &range) as? Int, index < limit { used.insert(index) }
        }
    }

    var decorationFlags: (strikethrough: Bool, underline: Bool) {
        func marks(_ key: NSAttributedString.Key) -> Bool {
            var range = NSRange()
            while NSMaxRange(range) < length {
                if storage.attribute(key, at: NSMaxRange(range), effectiveRange: &range) != nil { return true }
            }
            return false
        }
        return (marks(.strikethroughStyle), marks(.underlineStyle))
    }
}

extension LoomCoreTextBackend.Label {
    #if canImport(CoreText)
    var paragraphText: Self { self }
    #else
    var paragraphText: LoomClusterText { LoomTypesetter.clusters(storage) }
    #endif
}

extension LoomTypesetter {
    #if canImport(CoreText)
    static func breaker(_ text: NSAttributedString, offset: Double = 0) -> Breaker { Breaker(text, offset: offset) }
    #else
    static func breaker(_ text: NSAttributedString, offset: Double = 0) -> Breaker { clusters(text).breaker() }
    #endif
}
#endif

extension LoomCoreTextBackend.Label: LoomParagraphText {
    public func lineBreaker(offset: Double) -> LoomLineBreaking { LoomTypesetter.breaker(storage, offset: offset) }

    public func foregroundColor(at location: Int, effectiveRange: inout NSRange) -> LoomColor? {
        LoomTypesetter.color(storage.attribute(LoomTextInk.key, at: location, effectiveRange: &effectiveRange))
    }

    public func forEachDecorationRun(in range: NSRange, _ body: (NSRange, LoomDecorationRun) -> Void) {
        storage.enumerateAttributes(in: range, options: []) { fields, range, _ in
            body(range, LoomDecorationRun(font: LoomFont.attribute(fields[.font]), color: LoomTypesetter.color(fields[LoomTextInk.key]),
                                          strikethrough: fields[.strikethroughStyle] != nil, underline: fields[.underlineStyle] != nil))
        }
    }
}

extension LoomCoreTextBackend.Label {
    func paragraphStart(at index: Int) -> Int { characters.paragraphRange(for: NSRange(location: index, length: 0)).location }

    func startsWithLetter(at index: Int) -> Bool {
        guard index < length else { return false }
        let text = characters
        let first = text.character(at: index)
        if first < 0x80 { return (65...90).contains(first) || (97...122).contains(first) }
        return text.substring(with: text.rangeOfComposedCharacterSequence(at: index)).first?.isLetter == true
    }

    var isSingleParagraph: Bool { !contains(Self.paragraphChanges) }
    var keepsDirection: Bool { !contains(Self.directionChanges) }

    var breaker: LoomTypesetter.Breaker { LoomTypesetter.breaker(storage) }

    func hidingGlyphs(in ranges: [NSRange]) -> Self {
        guard !ranges.isEmpty else { return self }
        let text = NSMutableAttributedString(attributedString: storage)
        for range in ranges { text.recolor(LoomTextInk.value(.clear), range) }
        return Self(storage: text)
    }

    public func fitting(width: CGFloat) -> (label: Self, truncated: Bool) {
        guard length > 0, width > 0 else { return (self, length > 0) }
        guard line.metrics.width > width else { return (self, false) }
        let tail = NSAttributedString(string: "\u{2026}", attributes: storage.attributes(at: length - 1, effectiveRange: nil))
        let remaining = width - LoomTypesetter.line(tail).metrics.width
        guard remaining > 0 else { return (Self(storage: tail), true) }
        #if canImport(CoreText)
        let count = min(CTTypesetterSuggestClusterBreak(CTTypesetterCreateWithAttributedString(storage), 0, remaining), length)
        guard count > 0 else { return (Self(storage: tail), true) }
        #else
        let last = min(breaker.clusterEnd(at: 0, width: remaining), length - 1)
        let count = NSMaxRange((string as NSString).rangeOfComposedCharacterSequence(at: last))
        #endif
        let result = NSMutableAttributedString(attributedString: storage.attributedSubstring(from: NSRange(location: 0, length: count)))
        #if !canImport(CoreText)
        guard LoomTypesetter.line(result).metrics.width <= remaining else { return (Self(storage: tail), true) }
        #endif
        result.append(tail)
        return (Self(storage: result), true)
    }
}
