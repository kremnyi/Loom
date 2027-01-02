import AppKit
import XCTest
@testable import LoomCompiler
@testable import LoomCore
@testable import LoomUI
@testable import LoomTools

final class ThemeColourTests: XCTestCase {
    func rgba(_ c: CGColor) -> [Int] {
        let s = c.converted(to: CGColorSpace(name: CGColorSpace.sRGB)!, intent: .defaultIntent, options: nil) ?? c
        return (s.components ?? []).map { Int(($0 * 255).rounded()) }
    }

    func testDerivedColourStringsParseAndFollowTheTheme() {
        XCTAssertEqual(ColorRef(.string("accent*0.8")), .shade(.token("accent"), 0.8))
        XCTAssertEqual(ColorRef(.string("accent*0.8@0.5")), .alpha(.shade(.token("accent"), 0.8), 0.5))
        XCTAssertEqual(ColorRef(.string("#ff8000*0.5")), .rgba(0x804000ff))
        XCTAssertEqual(ColorRef(.string("accent+white~0.3")), .mix(.token("accent"), .token("white"), 0.3))
        XCTAssertEqual(ColorRef(.string("#000000+#ffffff~0.5")), .rgba(0x808080ff))
        XCTAssertNil(ColorRef(.string("accent+white")))
        XCTAssertNil(ColorRef(.string("accent*x")))
        XCTAssertNil(ColorRef(.string("accent+white+red~0.5")))
        for s in ["accent*0.8", "accent*0.8@0.5", "accent+white~0.3", "accent@0.5+#ffffffff~0.25", "accent+white~0.5|black*1.2"] {
            XCTAssertEqual(ColorRef(.string(s))?.string, s)
        }
        var theme = LoomTheme.light
        theme.colors["accent"] = CGColor(srgbRed: 1, green: 0.5, blue: 0, alpha: 1)
        XCTAssertEqual(rgba(theme.color(ColorRef(.string("red*0.85")), default: "clear")), rgba(theme.color(.token("red.darker"), default: "clear")))
        XCTAssertEqual(rgba(theme.color(ColorRef(.string("accent+white~0.5")), default: "clear")), [255, 191, 128, 255])
        XCTAssertEqual(rgba(theme.color(ColorRef(.string("accent+clear~0.5")), default: "clear"))[3], 128)
        XCTAssertEqual(rgba(theme.color(ColorRef(.string("accent@0.5+white@0.5~0.5")), default: "clear")), [255, 191, 128, 128])
        var dark = theme
        dark.isDark = true
        dark.colors["accent"] = CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 1)
        XCTAssertEqual(rgba(dark.color(ColorRef(.string("accent+black~0.5")), default: "clear")), [0, 0, 128, 255])
    }

    func testDynamicColourEvaluates() throws {
        let rt = LoomTestPage(document: try LoomCompiler.compile("state on = true\nVStack { Text(\"a\").color(on ? .accent : .muted, opacity: 0.4) }"))
        var text: Element?
        rt.root.forEachDescendant { if $0.kind == .text { text = $0 } }
        XCTAssertEqual(text?.style.foreground, .alpha(.token("accent"), 0.4))
        rt.set("on", .bool(false))
        rt.flush()
        XCTAssertEqual(text?.style.foreground, .alpha(.token("muted"), 0.4))
    }

    func testThemeResolvesOpacityAndPairs() {
        let light = LoomTheme.light, dark = LoomTheme.dark
        XCTAssertEqual(rgba(light.color(.alpha(.token("accent"), 0.5), default: "text")), [0x24, 0x81, 0xcc, 128])
        XCTAssertEqual(rgba(dark.color(.alpha(.token("accent"), 0.5), default: "text")), [0x3e, 0x88, 0xf7, 128])
        let pair = ColorRef(.string("#ffffff|#1c1c1e@0.5"))
        XCTAssertEqual(rgba(light.color(pair, default: "text")), [255, 255, 255, 255])
        XCTAssertEqual(rgba(dark.color(pair, default: "text")), [0x1c, 0x1c, 0x1e, 128])
        XCTAssertEqual(rgba(light.color(.token("muted"), default: "text")), [0x6e, 0x6e, 0x73, 255])
        XCTAssertEqual(rgba(dark.color(.token("muted"), default: "text")), [0x98, 0x98, 0x9d, 255])
        XCTAssertEqual(rgba(light.color(.alpha(.token("nope"), 0.5), default: "red")), [0xff, 0x3b, 0x30, 255])
    }

    func testAColourIsMadeOnceAndEqualsAFreshOne() throws {
        XCTAssertTrue(LoomTheme.rgb(0x123456) === LoomTheme.rgb(0x123456))
        for theme in [LoomTheme.light, LoomTheme.dark] {
            for text in ["accent@0.5", "accent@=0.3", "#12345678", "#ffffff|#1c1c1e@0.4", "#102030@0.5|text@=0.2"] {
                let ref = try XCTUnwrap(ColorRef(string: text)), color = try XCTUnwrap(theme.resolve(ref))
                XCTAssertTrue(theme.resolve(ref) === color, text)
            }
        }
        let space = try XCTUnwrap(CGColorSpace(name: CGColorSpace.displayP3))
        DispatchQueue.concurrentPerform(iterations: 6) { _ in
            for _ in 0..<400 {
                let hex = UInt32.random(in: 0...0xffffff), alpha = Bool.random() ? 1 : CGFloat.random(in: 0...1), part = CGFloat.random(in: 0...1)
                let fresh = CGColor(srgbRed: CGFloat(hex >> 16) / 255, green: CGFloat(hex >> 8 & 0xff) / 255, blue: CGFloat(hex & 0xff) / 255, alpha: alpha)
                XCTAssertEqual(LoomTheme.rgb(hex, alpha), fresh)
                var theme = LoomTheme.light
                theme.colors["a"] = Bool.random() ? fresh : CGColor(colorSpace: space, components: [part, 1 - part, 0.5, alpha])
                theme.colors["b"] = CGColor(gray: part, alpha: alpha)
                for name in ["a", "b"] {
                    XCTAssertEqual(theme.resolve(.alpha(.token(name), Double(part))), theme.colors[name]?.copy(alpha: alpha * part))
                    XCTAssertEqual(theme.resolve(.fixed(.token(name), Double(part))), theme.colors[name]?.copy(alpha: part))
                }
            }
        }
    }

    func testRememberedColoursAreLetGoWhenThereAreMany() {
        let color = LoomTheme.rgb(0x314159, 0.265), faded = LoomTheme.faded(color, to: 0.1)
        for step in 0..<UInt32(1024) { _ = LoomTheme.faded(LoomTheme.rgb(step, 0.123), to: 0.2) }
        XCTAssertFalse(LoomTheme.rgb(0x314159, 0.265) === color)
        XCTAssertFalse(LoomTheme.faded(color, to: 0.1) === faded)
        XCTAssertEqual(LoomTheme.rgb(0x314159, 0.265), color)
    }

    func testThemeSwitchPicksTheOtherSide() throws {
        let view = try openPage("VStack { Text(\"Hello\").color(light: \"#000000\", dark: \"#ffffff\"); Rect().frame(width: 20, height: 20).background(.accent, opacity: 0.25).id(\"r\") }", width: 200, height: 100, encoded: true)
        let window = makeWindow(view, style: [.titled])
        view.updateNow()
        func fill() throws -> CGColor { try XCTUnwrap(view.attachmentLayers(id: "r").compactMap(\.backgroundColor).first) }
        XCTAssertEqual(rgba(try fill()), [0x24, 0x81, 0xcc, 64])
        view.replaceTheme(.dark)
        view.updateNow()
        XCTAssertEqual(rgba(try fill()), [0x3e, 0x88, 0xf7, 64])
        _ = window
    }

    func testThemesCarryTheSystemColoursOfTheirAppearance() {
        for (theme, dark) in [(LoomTheme.light, false), (LoomTheme.dark, true)] {
            for name in ["systemBlue", "systemTeal", "systemOrange", "systemYellow"] {
                XCTAssertNotNil(theme.colors[name], name)
                XCTAssertEqual(theme.colors[name], LoomTheme.systemColors(dark: dark)[name])
            }
        }
        if #available(macOS 10.14, *) {
            XCTAssertNotEqual(LoomTheme.light.colors["systemBlue"], LoomTheme.dark.colors["systemBlue"])
        }
    }

    func testExportedThemesWithoutSystemColoursGetThemFromTheirAppearance() throws {
        let dark = try XCTUnwrap(LoomTheme(exported: ["colors": ["text": "#ffffff"], "isDark": true]))
        XCTAssertEqual(dark.colors["systemBlue"], LoomTheme.systemColors(dark: true)["systemBlue"])
        let kept = try XCTUnwrap(LoomTheme(exported: ["colors": ["systemTeal": "#112233"]]))
        XCTAssertEqual(kept.colors["systemTeal"], LoomTheme.rgb(0x112233))
        XCTAssertEqual(kept.colors["systemOrange"], LoomTheme.systemColors(dark: false)["systemOrange"])
    }
}
