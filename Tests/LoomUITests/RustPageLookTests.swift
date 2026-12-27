#if DEBUG && os(macOS)
import AppKit
import LoomCore
@testable import LoomUI
import XCTest

final class RustPageLookTests: RustPageTestCase {
    func testAButtonUnderThePointerLooksTheSameInBothEngines() throws {
        let looks = [
            ("color", ".background(\"#dddddd\").hoverColor(\"#ff8800\").pressColor(\"#ff0000\")"),
            ("no box", ".hoverColor(\"#00ff00\")"),
            ("fading", ".background(\"#dddddd\").cornerRadius(8).hoverColor(\"#ff8800\").animation(duration: 0.15)"),
            ("scale", ".background(\"#444444\").pressScale(0.8)"),
            ("dimmed", ".background(\"#222222\")"),
            ("dimmed by the page", ".background(\"#222222\").pressOpacity(0.2)"),
            ("switched off", ".background(\"#dddddd\").hoverColor(\"#ff8800\").disabled(true)"),
        ]
        for (name, look) in looks {
            let source = """
            state taps = 0
            VStack { HStack { Text("Send") }.frame(width: 120, height: 40)\(look).onTap { taps += 1 }.id("button") }.fillWidth().fillHeight().background("#ffffff")
            """
            var taps: [Int] = []
            let points = [63, 78, 162, 177].flatMap { x in [23, 28, 52, 57].map { CGPoint(x: x, y: $0) } }
            let seen = try playInBothEngines(source, size: CGSize(width: 240, height: 80), at: points) { hand in
                XCTAssertEqual(try hand.frame("button"), CGRect(x: 60, y: 0, width: 120, height: 40).offsetBy(dx: 0, dy: try hand.frame("button").minY))
                let y = try hand.frame("button").midY
                try hand.send(.mouseMoved, 120, y)
                try hand.look("\(name) over")
                try hand.send(.leftMouseDown, 120, y)
                try hand.look("\(name) down")
                try hand.send(.leftMouseDragged, 2, 2)
                try hand.look("\(name) dragged out")
                try hand.send(.leftMouseDragged, 120, y)
                try hand.look("\(name) dragged back")
                try hand.send(.leftMouseUp, 120, y)
                try hand.look("\(name) up")
                try hand.send(.mouseMoved, 2, 2)
                try hand.look("\(name) left")
                taps.append(int(hand.view, "taps"))
            }
            XCTAssertEqual(taps.first, taps.last)
            XCTAssertEqual(seen["\(name) left"], seen["open"])
            if name != "switched off" { XCTAssertGreaterThan(Set(seen.values).count, 1, "\(name) never changed") }
        }
    }

    func testARippleGrowsAndFadesTheSameInBothEngines() throws {
        let rows = [
            ("menu row", ".frame(height: 40).fillWidth().hoverColor(\"#f1f1f1\").ripple(\"#c8c8c8\")", CGPoint(x: 60, y: 20)),
            ("round button", ".frame(width: 200, height: 40).background(\"#3390ec\").cornerRadius(20).ripple(\"#1f6fc0\")", CGPoint(x: 100, y: 12)),
            ("bubble", ".frame(width: 200, height: 40).background(\"#e0ffd0\").cornerRadius(topLeading: 4, topTrailing: 18, bottomTrailing: 10, bottomLeading: 0).ripple(\"#80c060\")", CGPoint(x: 196, y: 37)),
        ]
        let size = CGSize(width: 240, height: 120), moments = [0.03, 0.05, 0.08, 0.14, 0.4]
        let points = stride(from: 2, to: 240, by: 6).flatMap { x in stride(from: 2, to: 120, by: 6).map { CGPoint(x: x, y: $0) } }
        for (name, look, press) in rows {
            let source = """
            state taps = 0
            ScrollView { VStack(alignment: "leading", spacing: 0) {
                Rect().frame(height: 30).fillWidth().background("#ffffff")
                HStack { Rect().frame(width: 24, height: 24).background("#404040").cornerRadius(12); Spacer() }.padding(horizontal: 20)\(look).onTap { taps += 1 }.id("row")
            } }.background("#ffffff")
            """
            let seen = try playInBothEngines(source, size: size, at: points, tolerance: 12, spare: 4) { hand in
                let frame = try hand.frame("row"), x = frame.minX + press.x, y = frame.minY + press.y
                try hand.send(.mouseMoved, x, y)
                try hand.look("\(name) over")
                hand.stopTime()
                try hand.send(.leftMouseDown, x, y)
                for (at, moment) in moments.enumerated() {
                    hand.passTime(moment)
                    try hand.look("\(name) wave \(at)", after: 0.02)
                }
                try hand.send(.leftMouseUp, x, y)
                for at in 0 ..< 3 {
                    hand.passTime(0.06)
                    try hand.look("\(name) fading \(at)", after: 0.02)
                }
                hand.passTime(0.5)
                try hand.look("\(name) gone")
            }
            XCTAssertEqual(Set(moments.indices.map { seen["\(name) wave \($0)"] }).count, moments.count, "\(name): the wave stands still")
            XCTAssertNotEqual(seen["\(name) fading 1"], seen["\(name) fading 0"])
            XCTAssertEqual(seen["\(name) gone"], seen["\(name) over"])
        }
    }

    func testAPressedButtonKeepsItsLookWhenTheThemeChanges() throws {
        let source = """
        VStack { HStack { Rect().frame(width: 20, height: 10).background("#101010") }.frame(width: 120, height: 40).background("card").pressColor("#ff0000").onTap { }.id("button") }.fillWidth().fillHeight().background("background")
        """
        let points = [40, 70, 120, 170].map { CGPoint(x: $0, y: 40) } + [CGPoint(x: 70, y: 22), CGPoint(x: 170, y: 58)]
        let seen = try playInBothEngines(source, size: CGSize(width: 240, height: 80), at: points) { hand in
            try hand.send(.mouseMoved, 80, 40)
            try hand.send(.leftMouseDown, 80, 40)
            try hand.look("down")
            hand.view.theme = .dark
            try hand.look("dark")
            try hand.send(.leftMouseUp, 80, 40)
            try hand.look("up")
        }
        XCTAssertNotEqual(seen["dark"], seen["down"])
        XCTAssertNotEqual(seen["up"], seen["dark"])
    }

    func testAPageChangeDoesNotStopTheRipple() throws {
        let source = """
        state count = 0
        VStack(alignment: "leading", spacing: 0) {
            HStack { Rect().frame(width: 24 + count, height: 24).background("#404040"); Spacer() }.frame(height: 60).fillWidth().ripple("#80a0ff").onTap { count += 0 }.id("row")
        }.fillHeight().background("#ffffff")
        """
        let points = stride(from: 3, to: 240, by: 12).flatMap { x in [4, 30, 55].map { CGPoint(x: x, y: $0) } }
        let seen = try playInBothEngines(source, size: CGSize(width: 240, height: 60), at: points, tolerance: 12, spare: 2) { hand in
            hand.stopTime()
            try hand.send(.leftMouseDown, 120, 30)
            hand.passTime(0.05)
            try hand.look("small", after: 0.02)
            set(hand.view, "count", .int(60))
            hand.passTime(0.05)
            try hand.look("changed", after: 0.02)
            hand.passTime(0.6)
            try hand.look("full", after: 0.02)
        }
        XCTAssertNotEqual(seen["changed"], seen["small"])
        XCTAssertNotEqual(seen["full"], seen["changed"])
    }

    func testARowKeepsItsHoverWhileTheListScrollsAndChanges() throws {
        let source = """
        state picked = -1
        state mark = "#ffffff"
        ScrollView { List(spacing: 0) { for i in range(30) key i { HStack { Text("Row \\(i)"); Spacer(); Rect().frame(width: 10, height: 10).background(mark) }.frame(height: 40).fillWidth().hoverColor("#cce0ff").pressColor("#88aaff").onTap { picked = i } } } }.background("#ffffff")
        """
        let points = [20, 60, 100, 140].flatMap { y in [200, 270].map { CGPoint(x: $0, y: y) } }
        let seen = try playInBothEngines(source, size: CGSize(width: 300, height: 200), at: points) { hand in
            try hand.send(.mouseMoved, 100, 60)
            try hand.look("over")
            try hand.send(.leftMouseDown, 100, 60)
            try hand.look("down")
            try hand.send(.leftMouseUp, 100, 60)
            try hand.look("up")
            set(hand.view, "mark", .string("#ff0000"))
            try hand.look("changed")
            hand.view.scrollWheel(with: wheel(dy: -80, phase: 1), at: CGPoint(x: 100, y: 60))
            try hand.look("scrolled")
            try hand.send(.mouseMoved, 100, 140)
            try hand.look("next row")
            XCTAssertEqual(int(hand.view, "picked"), 1)
        }
        XCTAssertNotEqual(seen["over"], seen["open"])
        XCTAssertNotEqual(seen["down"], seen["over"])
        XCTAssertNotEqual(seen["changed"], seen["up"])
    }
}
#endif
