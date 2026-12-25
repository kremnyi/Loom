#if canImport(AppKit) && canImport(CoreText)
import AppKit
import CoreText
import XCTest
@testable import LoomCore

final class LetterLineBreaksTests: XCTestCase {
    private final class CountedText: NSString, @unchecked Sendable {
        var units: [UInt16] = []
        var reads = 0
        override var length: Int { units.count }
        override func character(at index: Int) -> unichar {
            reads += 1
            return units[index]
        }
        override func copy(with zone: NSZone? = nil) -> Any { self }
    }

    private struct Random {
        var state: UInt64

        mutating func below(_ limit: Int) -> Int {
            state = state &* 6364136223846793005 &+ 1442695040888963407
            return Int((state >> 33) % UInt64(limit))
        }

        mutating func pick<T>(_ values: [T]) -> T { values[below(values.count)] }
    }

    private static let words = ["the", "office", "WAVE", "To", "naïve", "Straße", "Việt", "fi", "I", "это", "Сообщение", "и", "ґанок", "Ώρα", "καλημέρα", "שלום", "א", "العالم",
                                "لا", "پیام", "42", "2024", "3.14", "1,000", "e-mail", "well-known", "l’avion", "don't", "24/7", "and/or", "ה-Mac", "https://example.com/a"]
    private static let marks = [",", ".", ":", "!", "?", ")", "(", "[", "\"", "'", "“", "”", "‘", "’", "«", "»", "„", "-", "–", "—", "/", "…", "،", "؟", "$", "%", "&", "#", "_", "»,", ".”", "--", "()"]
    private static let rare = ["\u{A0}", "\t", "\r", "\r\n", "\u{2028}", "\u{200B}", "\u{200D}", "\u{200E}", "\u{2060}", "\u{3000}", "\u{AD}", "\u{301}", "\u{64B}", "\u{FFFC}",
                               "😀", "👍🏽", "👨‍👩‍👧", "🇺🇦", "❤️", "1️⃣", "\u{1F3FD}", "中文", "，", "「", "かな", "ー", "한국어", "ไทย", "हिन्दी", "€", "№", "©", "•", "‑", "¿"]
    private static let language = NSAttributedString.Key(kCTLanguageAttributeName as String)
    private static let fonts = ["Helvetica", "Times New Roman", "Menlo", "Hoefler Text", "Geeza Pro", "Arial Hebrew", "Zapfino"].compactMap { NSFont(name: $0, size: 15) } + [.boldSystemFont(ofSize: 11)]

    private func plain(_ string: String) -> NSAttributedString { NSAttributedString(string: string, attributes: [.font: NSFont.systemFont(ofSize: 13)]) }

    private func text(_ random: inout Random) -> NSMutableAttributedString {
        var string = ""
        while string.utf16.count < 140 {
            string += random.pick(Self.words)
            if random.below(3) == 0 { string += random.pick(Self.marks) }
            if random.below(12) == 0 { string += random.pick(Self.rare) }
            string += random.below(14) == 0 ? random.pick(["\n", "\n\n", " \n", "\n  ", "  ", ""]) : " "
            if random.below(10) == 0 { string += random.pick(Self.marks) }
        }
        let text = NSMutableAttributedString(attributedString: plain(string))
        for _ in 0 ..< random.below(4) {
            let start = random.below(text.length), range = NSRange(location: start, length: 1 + random.below(text.length - start))
            switch random.below(4) {
            case 0: text.addAttribute(.font, value: random.pick(Self.fonts), range: range)
            case 1: text.addAttribute(.kern, value: random.pick([-0.4, 0.3, 4]), range: range)
            case 2: text.addAttribute(Self.language, value: random.pick(["ja", "zh-Hans", "th", "fi", "en"]), range: range)
            default: text.addAttribute(.foregroundColor, value: NSColor.red, range: range)
            }
        }
        return text
    }

    func testTheLinesOfALongParagraphReadEachLetterAFewTimes() {
        for sentence in ["The quick brown fox jumps over the lazy dog, ", "Съешь же ещё этих мягких французских булок, "] {
            let counted = CountedText()
            counted.units = Array(String(repeating: sentence, count: 100).utf16)
            let text = plain(counted as String), breaker = LoomTypesetter.Breaker(text)
            var start = 0, lines = 0
            counted.reads = 0
            while start < text.length {
                start += breaker.count(at: start, width: 360)
                lines += 1
            }
            XCTAssertGreaterThan(lines, 60)
            XCTAssertLessThan(counted.reads, 20 * text.length)
        }
    }

    func testRandomTextsBreakWhereCoreTextBreaksThem() {
        var random = Random(state: 7), places = 0, decided = 0
        for _ in 0 ..< 300 {
            let text = text(&random), length = text.length, breaker = LoomTypesetter.Breaker(text), letters = LetterLineBreaks(text), typesetter = CTTypesetterCreateWithAttributedString(text)
            let starts = (1 ..< length).filter { [0x20, 0x2D, 0x2F].contains(text.mutableString.character(at: $0 - 1)) }
            for _ in 0 ..< 150 {
                let start = random.below(4) == 0 ? random.below(length) : random.pick(starts)
                var width = 2 + Double(random.below(3000)) / 10
                if random.below(3) == 0 {
                    let line = CTTypesetterCreateLine(typesetter, CFRange(location: start, length: 1 + random.below(min(60, length - start))))
                    width = CTLineGetTypographicBounds(line, nil, nil, nil) + random.pick([0, -0.0001, 0.0001, -0.0003, 0.0003])
                }
                let count = CTTypesetterSuggestLineBreak(typesetter, start, width)
                places += 1
                if letters?.count(at: start, width: width, in: typesetter) != nil { decided += 1 }
                guard breaker.suggestedCount(at: start, width: width) == count else {
                    return XCTFail("\(text.string.debugDescription) from \(start) at \(width): \(breaker.suggestedCount(at: start, width: width)), Core Text \(count)")
                }
            }
        }
        XCTAssertGreaterThan(decided, places / 4)
    }

    func testTheLettersEndEveryLineOfProse() throws {
        for phrase in ["Words, more words. And: some; so! Or? ", "a (bracket) here, [two] or {three} ", "a well-known thing on-line, off-line ", "https://www.example.com/one/two and/or ",
                       "don’t say l’avion, it's what they’re ", "she said \"yes\" and \"no\", ", "“one”, «two», ‘three’, „four” words ", "мы — «Слово» — и ещё – да ", "wait… what… ",
                       "¿Qué es? ¡Ah, sí! ", "Việt Nam 2024, thứ 5 ", "καλημέρα, Ώρα 7 ", "שלום, עולם ", "العالم، مرحبا؟ لا؛ ", "one line\nand a second line\n"] {
            let text = plain(String(repeating: phrase, count: 400 / phrase.utf16.count)), units = Array(text.string.utf16)
            let letters = try XCTUnwrap(LetterLineBreaks(text)), typesetter = CTTypesetterCreateWithAttributedString(text)
            for width in stride(from: 130.0, to: 300, by: 3) {
                var start = CTTypesetterSuggestLineBreak(typesetter, 0, width)
                while start < units.count - 60 {
                    let count = CTTypesetterSuggestLineBreak(typesetter, start, width)
                    XCTAssertEqual(letters.count(at: start, width: width, in: typesetter), units[start - 1] == 0x0A ? nil : count, "\(phrase) from \(start) at \(width)")
                    start += count
                }
            }
        }
    }

    func testTheTailOfATextBreaksWhereCoreTextBreaksIt() {
        let text = plain(String(repeating: "The quick brown fox jumps over the lazy dog, ", count: 20)), from = 45 * 7
        let tail = LoomTypesetter.Breaker(tailOf: text, from: from), whole = CTTypesetterCreateWithAttributedString(text)
        for start in from ... text.length {
            XCTAssertEqual(tail.suggestedCount(at: start, width: 200), CTTypesetterSuggestLineBreak(whole, start, 200))
        }
    }

    func testUnusualPlacesAndWidthsStayWithCoreText() {
        let text = plain(String(repeating: "one two three ", count: 12))
        let breaker = LoomTypesetter.Breaker(text), typesetter = CTTypesetterCreateWithAttributedString(text)
        for start in [0, 1, 3, 4, 100, text.length - 1, text.length] {
            for width in [-1, 0, 0.0001, 0.5, 1, 1.5, 7, 100, 1e6, .greatestFiniteMagnitude, .infinity, .nan] as [CGFloat] {
                XCTAssertEqual(breaker.suggestedCount(at: start, width: width), CTTypesetterSuggestLineBreak(typesetter, start, Double(width)), "\(start) \(width)")
            }
        }
        XCTAssertEqual(breaker.suggestedCount(at: text.length, width: 100), 0)
        XCTAssertNil(LetterLineBreaks(plain("one two three")))
    }
}
#endif
