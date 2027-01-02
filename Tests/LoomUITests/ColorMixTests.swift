import AppKit
import XCTest
@testable import LoomCompiler
@testable import LoomCore
@testable import LoomUI

final class ColorMixTests: XCTestCase {
    private func eval(_ expression: String) throws -> Value {
        let doc = try LoomCompiler.compile("state out = nil\non run { out = \(expression) }\nText(\"\")")
        let runtime = LoomRules(document: doc, trust: .untrusted)
        _ = runtime.handle("run")
        return runtime.value(of: "out") ?? .null
    }

    private func components(_ color: CGColor) -> [CGFloat] {
        let converted = NSColor(cgColor: color)?.usingColorSpace(.sRGB)
        return [converted?.redComponent ?? -1, converted?.greenComponent ?? -1, converted?.blueComponent ?? -1, converted?.alphaComponent ?? -1]
    }

    private func nsColor(_ color: CGColor) -> NSColor {
        NSColor(cgColor: color) ?? .clear
    }

    func testMixMatchesNSColorBlendedAcrossPalettes() throws {
        let tokens = ["background", "text", "accent", "secondary", "card", "separator", "groupedBackground", "red", "accentText"]
        for theme in [LoomTheme.light, LoomTheme.dark] {
            for from in tokens {
                for to in tokens where from != to {
                    for fraction in [0.0, 0.06, 0.5, 0.85, 1.0] {
                        let value = try eval("mixColors(\"\(from)\", \"\(to)\", \(fraction))")
                        let ref = try XCTUnwrap(ColorRef(value))
                        let resolved = try XCTUnwrap(theme.colorOrNil(ref))
                        let a = nsColor(try XCTUnwrap(theme.colorOrNil(.token(from)))).usingColorSpace(.sRGB)
                        let b = nsColor(try XCTUnwrap(theme.colorOrNil(.token(to)))).usingColorSpace(.sRGB)
                        let expected = try XCTUnwrap(a?.blended(withFraction: CGFloat(fraction), of: b ?? .clear)?.usingColorSpace(.sRGB))
                        let got = components(resolved)
                        let want = [expected.redComponent, expected.greenComponent, expected.blueComponent, expected.alphaComponent]
                        for index in 0 ..< 4 {
                            XCTAssertEqual(got[index], want[index], accuracy: 1.0 / 255, "\(from) \(to) \(fraction) \(index)")
                        }
                    }
                }
            }
        }
    }
}
