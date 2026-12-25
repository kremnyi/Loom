#if canImport(AppKit) && canImport(CoreText)
import CoreText
import Foundation

struct LetterLineBreaks {
    private enum Kind { case word, mark, quote, closingQuote, opener, hyphen, slash, dash, blank, other }

    private static let hebrew: ClosedRange<UInt16> = 0x5D0...0x5EA

    private var units: [UInt16]

    init?(_ text: NSAttributedString) {
        guard text.length >= 128 else { return nil }
        units = [UInt16](repeating: 0, count: text.length)
        (text.string as NSString).getCharacters(&units, range: NSRange(location: 0, length: text.length))
    }

    func count(at start: Int, width: Double, in typesetter: CTTypesetter) -> Int? {
        guard width > 1, canBreak(at: start) == true else { return nil }
        let count = CTTypesetterSuggestClusterBreak(typesetter, start, width), end = start + count
        guard end < units.count else { return count }
        switch (kind(end - 1), kind(end), kind(end + 1)) {
        case (_, _, .other), (_, .other, _), (.other, .blank, _), (.blank, .blank, _), (_, .blank, .blank): return nil
        case (_, .blank, _): return count + 1
        case (.other, _, _): return units[end - 1] == 0x0A ? count : nil
        default: break
        }
        var place = end
        while place > start, canBreak(at: place) == false { place -= 1 }
        return place > start && canBreak(at: place) == true ? place - start : nil
    }

    private func canBreak(at place: Int) -> Bool? {
        switch (kind(place - 2), kind(place - 1), kind(place)) {
        case (.opener, .blank, _), (.blank, .blank, _), (.other, .blank, _), (.quote, .blank, .opener), (.closingQuote, .blank, .opener), (.dash, .blank, .dash): return nil
        case (_, .blank, .word), (_, .blank, .quote), (_, .blank, .opener), (_, .blank, .hyphen), (_, .blank, .dash): return true
        case (_, .blank, _), (_, .other, _), (_, _, .blank), (_, _, .other): return nil
        case (.word, .hyphen, .word), (.word, .slash, .word), (.slash, .slash, .word):
            return units[place] > 0x39 && !Self.hebrew.contains(units[place]) && !Self.hebrew.contains(units[place - 2]) ? true : nil
        case (.word, .closingQuote, .word): return units[place - 1] == 0x2019 ? false : nil
        case (_, .mark, .word): return units[place - 1] == 0x2E && units[place] > 0x39 ? false : nil
        case (_, .word, .dash): return units[place] == 0x2014 ? nil : false
        case (_, .word, .word), (_, .word, .opener), (_, .opener, _), (_, .quote, _): return false
        case (_, _, .mark), (_, _, .quote), (_, _, .closingQuote), (_, _, .hyphen), (_, _, .slash): return false
        default: return nil
        }
    }

    private func kind(_ place: Int) -> Kind {
        guard units.indices.contains(place) else { return .other }
        switch units[place] {
        case 0x30...0x39, 0x41...0x5A, 0x61...0x7A, 0xC0...0xD6, 0xD8...0xF6, 0xF8...0x24F, 0x386, 0x388...0x481, 0x48A...0x52F, 0x1E00...0x1EFF: return .word
        case Self.hebrew, 0x620...0x64A, 0x671...0x6D3: return .word
        case 0x21, 0x29, 0x2C, 0x2E, 0x3A, 0x3B, 0x3F, 0x5D, 0x7D, 0x60C, 0x61B, 0x61F: return .mark
        case 0x22, 0x27: return .quote
        case 0xBB, 0x2019, 0x201D: return .closingQuote
        case 0x28, 0x5B, 0x7B, 0xA1, 0xAB, 0xBF, 0x2018, 0x201A, 0x201C, 0x201E: return .opener
        case 0x2D: return .hyphen
        case 0x2F: return .slash
        case 0x2013, 0x2014, 0x2026: return .dash
        case 0x20: return .blank
        default: return .other
        }
    }
}
#endif
