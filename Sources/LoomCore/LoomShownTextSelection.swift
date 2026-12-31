import CLoomBridge
import LoomBridge
import Foundation

public enum LoomShownTextSelection {
    private static func range(_ text: String, _ offset: Int, paragraph: Bool) -> Range<Int>? {
        let r = loom_shown_range(Array(text.utf8), text.utf8.count, offset, true, paragraph)
        return r.start < 0 ? nil : r.start..<r.end
    }

    private static func copied(_ text: String, _ range: Range<Int>, utf16: Bool) -> String? {
        let answer = loom_shown_copy(Array(text.utf8), text.utf8.count, range.lowerBound, range.upperBound, utf16)
        return (try? answer.bytes()).map { String(decoding: $0, as: UTF8.self) }
    }

    public static func word(in string: NSString, atUTF16 offset: Int) -> NSRange? {
        return range(string as String, offset, paragraph: false).map { NSRange($0) }
    }

    public static func paragraph(in text: String, atUTF16 offset: Int) -> NSRange {
        NSRange(range(text, offset, paragraph: true) ?? 0..<0)
    }

    public static func copy(in string: NSString, utf16 range: NSRange) -> String? {
        guard (0...string.length).contains(range.location), (0...string.length - range.location).contains(range.length) else { return nil }
        return copied(string as String, range.location..<range.location + range.length, utf16: true)
    }

    public static func copy(in text: String, utf8 range: Range<Int>) -> String? {
        return copied(text, range, utf16: false)
    }
}
