#if os(Linux) || os(Windows)
@testable import LoomDesktop
@testable import LoomRenderer
import LoomCompiler
import LoomCore
import XCTest

final class RustHostedPageTests: XCTestCase {
    private let size = CGSize(width: 400, height: 240)

    private func open(_ source: String, _ size: CGSize, _ parts: [String: Screen] = [:]) throws -> Screen {
        let screen = try Screen(document: LoomCompiler.compile(source), title: "", size: size, state: [:])
        screen.embedded = { parts[$0] }
        return screen
    }

    private func compare(_ message: String = "", _ picture: (Bool) throws -> (Data, pages: [Screen], count: Int)) throws {
        let was = RustHostedPage.isOn
        defer { RustHostedPage.isOn = was }
        let shown = try [true, false].map { rust in
            RustHostedPage.isOn = rust
            let (data, pages, count) = try picture(rust)
            for page in pages {
                XCTAssertEqual(page.drawsRustPage, rust, message)
                XCTAssertEqual(page.runtime.value(of: "count"), .int(count), message)
            }
            return data
        }
        XCTAssertEqual(shown[0], shown[1], message)
    }

    private func counter(_ width: Int) -> String {
        """
        state count = 0
        VStack {
            Text("Pressed \\(count) times")
            Button("Press me").frame(width: \(width), height: 60).onTap { count += 1 }
            if count == 0 { Text("Leaves").transition("fade/3/linear|fade/3/linear") }
        }
        """
    }

    func testTheRustPageDrawsAsSwiftAfterPressesThatChangeItsState() throws {
        let source = """
        state count = 0
        VStack(spacing: 16) {
            Text("Pressed \\(count) times")
            Button("Press me").frame(width: 400, height: 100).onTap { count += 1 }
        }
        """
        try compare { _ in
            let screen = try open(source, size)
            return (try pictureData(screen, steps: [.click(200, 150), .wait(1), .click(200, 150), .wait(1)]), [screen], 2)
        }
    }

    func testARustPageInAPartOfAnotherPageDrawsAsSwiftAndTakesPresses() throws {
        try compare { _ in
            let part = try open(counter(200), CGSize(width: 240, height: 160))
            let whole = try open("VStack { Text(\"Above\"); Media(\"screen:child\").frame(width: 240, height: 160) }", size, ["screen:child": part])
            return (try pictureData(whole, steps: [.click(200, 160), .wait(1)]), [part], 1)
        }
    }

    func testARustPageThatIsTurnedScaledFadedOrBlendedDrawsAsSwiftAndTakesPresses() throws {
        let looks = [(".rotation(90)", 180, 190), (".scale(1.4)", 280, 145), (".scale(x: 1.3, y: 0.7)", 285, 135), (".opacity(0.6)", 200, 140), (".blend(\"multiply\")", 200, 140),
                     (".offset(x: 13.3, y: 7.7).scale(0.83).rotation(20).opacity(0.7).blend(\"multiply\")", 200, 140), (".opacity(on ? 1 : 0.2).scale(on ? 1 : 0.6).animation(duration: 4, curve: \"linear\").onAppear { on = true }", 200, 135)]
        for (look, x, y) in looks {
            try compare(look) { _ in
                let part = try open(counter(180), CGSize(width: 200, height: 120))
                let whole = try open("state on = false\nZStack { Rect().fill(\"#80C0A0\").frame(width: 120, height: 240); Media(\"screen:child\").frame(width: 200, height: 120)\(look) }", size, ["screen:child": part])
                return (try pictureData(whole, steps: [.click(Double(x), Double(y)), .wait(1)]), [part], 1)
            }
        }
    }

    func testTwoRustPagesInOnePageEachKeepTheirPlaceUnderSwiftGlass() throws {
        let source = """
        ZStack {
            HStack(spacing: 0) {
                Media("screen:a").frame(width: 200, height: 160)
                Media("screen:b").frame(width: 200, height: 160)
            }
            VStack { Text("Glass").frame(width: 160, height: 30).glass(); Spacer() }.padding(44)
        }
        """
        try compare { _ in
            let parts = try ["screen:a", "screen:b"].map { ($0, try open(counter(180), CGSize(width: 200, height: 160))) }
            let whole = try open(source, size, Dictionary(uniqueKeysWithValues: parts))
            return (try pictureData(whole, steps: [.click(100, 130), .wait(1), .click(300, 130), .wait(1)]), parts.map(\.1), 1)
        }
    }

    private typealias Act = (Screen) -> Void
    private let rest: Act = { _ in }

    private func wheel(_ dy: Double, _ precise: Bool = true) -> Act { { _ = $0.scroll(CGPoint(x: 150, y: 260), dx: 0, dy: dy, precise: precise) } }

    private func glide(_ dy: Double) -> Act { { _ = $0.glide(CGPoint(x: 150, y: 260), dx: 0, dy: dy) } }

    private func press(_ y: Double) -> Act { { $0.down(CGPoint(x: 150, y: y), button: 0, clicks: 1, modifiers: 0) } }

    private func release(_ y: Double) -> Act { { $0.up(CGPoint(x: 150, y: y), button: 0, clicks: 1, modifiers: 0) } }

    private func compareScrolling(_ rows: String, _ acts: [Act], pictures: [Int], held least: Int, special: String = "", line: UInt = #line) throws {
        hold(RustHostedPage.isOn, true) { RustHostedPage.isOn = $0 }
        hold(Screen.rustWheel, true) { Screen.rustWheel = $0 }
        hold(Screen.rustWheelRolls, false) { Screen.rustWheelRolls = $0 }
        let size = CGSize(width: 300, height: 400)
        let row = ##"Text("Row \(i) \(last == i ? "on" : "")").padding(6).frame(width: 280, height: 24 + (i % 5) * 7).background(last == i ? "#ff8800" : "#dde4ff").onTap { last = i; log = log + "\(i)," }"##
        let source = """
        import scroll
        state rows = []
        state last = -1
        state log = ""
        VStack(spacing: 0) {
            Text("Last \\(log)").frame(width: 300, height: 40)
            ScrollView { \(rows) { for i in rows key i { \(special)\(row)\(special.isEmpty ? "" : " }") } } }.frame(width: 300, height: 360)
        }
        """
        func run(rust: Bool, steps: Int) throws -> (picture: Data, offsets: [Double], log: Value?) {
            RustHostedPage.isOn = rust
            let screen = try Screen(document: LoomCompiler.compile(source), title: "", size: size, state: ["rows": .list((100..<300).map(Value.int))])
            var offsets: [Double] = [], held = 0
            let picture = try film(screen, size, 1, steps: steps) { step in
                var list: Element?
                screen.runtime.root.forEachDescendant { if list == nil, $0.kind == .scroll { list = $0 } }
                offsets.append(Double(screen.hostedPage?.scrollOffset?.y ?? list?.scrollOffset.y ?? -1))
                held += screen.drawsRustPage ? 1 : 0
                acts[step](screen)
            }
            if rust { XCTAssertGreaterThanOrEqual(held, steps == acts.count ? least : 1, rows, line: line) } else { XCTAssertEqual(held, 0, line: line) }
            return (picture, offsets, screen.runtime.value(of: "log"))
        }
        for steps in pictures + [acts.count] {
            let rust = try run(rust: true, steps: steps), swift = try run(rust: false, steps: steps)
            XCTAssertEqual(rust.log, swift.log, "\(rows) \(steps)", line: line)
            for (step, pair) in zip(rust.offsets, swift.offsets).enumerated() { XCTAssertEqual(pair.0, pair.1, accuracy: 0.01, "\(rows) \(steps) step \(step)", line: line) }
            XCTAssertTrue(rust.picture == swift.picture, "\(rows) \(steps)", line: line)
        }
    }

    func testAPageWithAListScrollsInRustAsInSwiftAndTakesPressesOnTheRightRow() throws {
        let rests = Array(repeating: rest, count: 120)
        let acts = [wheel(-13), wheel(-400), wheel(-2000), wheel(-37.5), press(260), release(260), wheel(-90), wheel(150), press(300), release(300), press(120), release(120)]
            + rests + [wheel(-700), { $0.key("home", modifiers: 0) }] + rests + [wheel(-333), press(200), release(200), wheel(-3, false)] + rests + [press(330), release(330), rest]
        for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] { try compareScrolling(rows, acts, pictures: [4, 5, 6, 7, 11, 133], held: 200) }
    }

    func testStripsAndListsInAListScrollInRustAsInSwift() throws {
        let special = """
        if i % 7 == 3 {
            ScrollView(.horizontal, wheel: "horizontal") { HStack(spacing: 4) { for j in range(14) key j { Text("\\(i) \\(j)").frame(width: 60, height: 50).background(last == j ? "#ff8800" : "#cce8cc").onTap { last = j; log = log + "s\\(j)," } } } }.frame(width: 280, height: 50)
        } else if i == 109 {
            ScrollView { VStack(spacing: 2) { for j in range(9) key j { Text("in \\(j)").frame(width: 260, height: 30).background(last == j ? "#ff8800" : "#eeccee").onTap { last = j; log = log + "n\\(j)," } } } }.frame(width: 280, height: 90)
        } else {
        """
        func turn(_ y: Double, _ dx: Double, _ dy: Double) -> Act { { _ = $0.scroll(CGPoint(x: 150, y: y), dx: dx, dy: dy, precise: true) } }
        let lift: Act = { _ = $0.lift() }, rests = Array(repeating: rest, count: 20)
        let acts = [turn(90, -130, 0), turn(90, -40, 0), lift, press(90), release(90), turn(90, 0, -120), lift, turn(340, 0, -60), lift, press(340), release(340), turn(340, 0, -300), lift, rest, turn(260, 0, -700), lift, turn(200, -90, 0), press(200), release(200), rest, { $0.runtime.set("last", .int(2)) }, rest, turn(200, 0, 900), lift, press(340), release(340)] + rests
        for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] { try compareScrolling(rows, acts, pictures: Array(1...26), held: 1, special: special) }
    }

    func testAJumpToARowIsDrawnBySwiftAndTheListGoesOnInRust() throws {
        let special = #"""
        if i % 50 == 3 {
            Text("Jump").frame(width: 280, height: 30).id("row\(i)").onTap { scroll.to("row\((i + 50) % 200 + 100)", "top", i > 200) }
        } else {
        """#
        let rests = Array(repeating: rest, count: 160)
        let acts = [wheel(-30), press(125), release(125), rest, rest, wheel(-5), press(50), release(50), rest, rest] + rests + [wheel(-60), press(260), release(260), rest]
        try compareScrolling("VStack(spacing: 3)", acts, pictures: [2, 3, 4, 5, 6, 8, 12], held: 60, special: special)
    }

    func testAPageThatGoesBackToSwiftKeepsThePulledListAndTheScrollBar() throws {
        let back: Act = { $0.scrollActions.glide($0.runtime.root, to: .offset(0)) }
        for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] {
            try compareScrolling(rows, [wheel(-90), rest, back, rest, rest, wheel(-60), rest], pictures: [3, 4, 5], held: 2)
            try compareScrolling(rows, [wheel(-90), wheel(90), wheel(120), back, rest, rest, rest], pictures: [4, 5], held: 2)
        }
    }

    func testAListGlidesInRustAsInSwiftAndStopsAtAPressAndAtItsEnd() throws {
        let lift: Act = { _ = $0.lift() }, settles = Array(repeating: rest, count: 50)
        let acts = [wheel(-60), wheel(-70), lift, glide(-65), glide(-50), press(200), release(200), rest, wheel(-900), lift, glide(300), glide(400), glide(400), glide(100)] + settles + [press(200), release(200), wheel(-20), lift, glide(-20), rest]
        for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] { try compareScrolling(rows, acts, pictures: [5, 6, 7, 14, 17], held: 60) }
    }

    func testRowsInsertedAboveKeepThePlaceOfAListInRustAsInSwift() throws {
        for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] {
            for count in [1, 20] {
                let insert: Act = { $0.runtime.set("rows", .list((100 - count..<300).map(Value.int))) }
                try compareScrolling(rows, [wheel(-900), rest, insert, rest, press(200), release(200), wheel(-40), press(260), release(260), rest], pictures: [3, 4], held: 8)
                try compareScrolling(rows, [wheel(-200), wheel(200), wheel(60), insert, rest, wheel(-90), press(200), release(200), rest], pictures: [3, 4], held: 8)
                try compareScrolling(rows, [wheel(-900), { _ = $0.lift() }, glide(-60), insert, glide(-50), glide(-40), press(200), release(200), rest], pictures: [4, 5], held: 8)
            }
        }
    }
}
#endif
