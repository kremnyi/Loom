#if os(Linux) || os(Windows)
@testable import LoomDesktop
@testable import LoomRenderer
import LoomCompiler
import LoomCore
import XCTest

final class RustHostedPageTests: XCTestCase {
    private let size = CGSize(width: 400, height: 240)

    private func open(_ source: String, _ size: CGSize, _ parts: [String: Screen] = [:], libraries: LoomLibraries = .standard) throws -> Screen {
        let screen = try Screen(document: LoomCompiler.compile(source, libraries: libraries), title: "", size: size, state: [:], libraries: libraries)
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

    func testARustPageThatIsTurnedScaledFadedBlendedOrRoundedDrawsAsSwiftAndTakesPresses() throws {
        let looks = [(".rotation(90)", 180, 190), (".scale(1.4)", 280, 145), (".scale(x: 1.3, y: 0.7)", 285, 135), (".opacity(0.6)", 200, 140), (".blend(\"multiply\")", 200, 140), (".cornerRadius(topLeading: 40, bottomTrailing: 20).scale(1.2).opacity(0.7)", 200, 140),
                     (".offset(x: 13.3, y: 7.7).scale(0.83).rotation(20).opacity(0.7).blend(\"multiply\")", 200, 140), (".cornerRadius(20).frame(width: 210, height: 126).background(.white).cornerRadius(60).clip().offset(x: on ? 0 : 30).animation(duration: 4, curve: \"linear\").onAppear { on = true }", 200, 140), (".opacity(on ? 1 : 0.2).scale(on ? 1 : 0.6).animation(duration: 4, curve: \"linear\").onAppear { on = true }", 200, 135)]
        for (look, x, y) in looks {
            try compare(look) { _ in
                let part = try open(counter(180), CGSize(width: 200, height: 120))
                let whole = try open("state on = false\nZStack { Rect().fill(\"#80C0A0\").frame(width: 120, height: 240); Media(\"screen:child\").frame(width: 200, height: 120)\(look) }", size, ["screen:child": part])
                return (try pictureData(whole, steps: [.click(Double(x), Double(y)), .wait(1)]), [part], 1)
            }
        }
    }

    func testAScreenReaderHearsAndUsesARustPageAsASwiftPage() throws {
        let source = """
        state count = 0
        state log = ""
        state on = false
        state rows = ["One", "Two"]
        state level = 2.0
        VStack(spacing: 4) {
            HStack { Text("Night") Toggle(isOn: $on).padding(5).rotation(30) }.rotation(30)
            Text(log).onTap { log = log + "t" }.accessibility("Log", value: log)
            for row in rows key row { Text(row).accessibilityAction("Open") { log = log + row } }.onMove { rows = ["Two", "One"] }
            Slider(value: $level, min: 0, max: 10).frame(width: 120, height: 20).accessibility("Level")
        }
        """
        let steps: [(String, Access.Action, Double)] = [("Log", .press, 0), ("Night", .press, 0), ("", .press, 0), ("Two", .named, 1), ("One", .named, 0), ("Level", .increment, 0), ("Level", .edit, 7)]
        try compare { rust in
            let screen = try open(source, size)
            var heard: [String] = []
            for (label, action, value) in [("", .focus, 0)] + steps {
                screen.accessNodes().first { $0.label == label }.map { screen.perform($0, action, value: value, text: "") }
                _ = try pictureData(screen, steps: [.wait(1)])
                XCTAssertEqual(screen.accessNodes().allSatisfy { $0.owner is RustHostedPage }, rust)
                heard += screen.accessNodes().map { "\($0.role) \($0.label) \($0.value) \($0.flags) \($0.names) \($0.frame.applying(.init(scaleX: 100, y: 100)).integral)" }
            }
            return (Data(heard.joined(separator: "\n").utf8), [screen], 0)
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

    func testAChangeWithATimeMovesOnTheRustPageAsInSwift() throws {
        var room = 0
        let libraries = LoomLibraries([LoomLibrary(name: "app", summary: "", functions: [LoomFunction("room", [], access: .app, summary: "")])]).merged(with: .standard)
        libraries.implement("app.room") { _ in .int(room) }
        let source = """
        import app
        state count = 0
        state on = false
        state far = 0
        on timed() { withAnimation(0.4) { on = !on } }
        on plain() { on = !on }
        on slide() { withAnimation(0.4) { far = far == 0 ? 60 : 0 } }
        on two() { withAnimation(0.2) { on = !on }; withAnimation(0.6) { far = 60 } }
        ZStack(alignment: .topLeading) {
            Rect().fill("#ff0000").frame(width: 60, height: 40).offset(x: on ? 200 : 20, y: 20).opacity(on ? 1 : 0.3)
            Rect().fill("#0000ff").frame(width: 60, height: 40).offset(x: 20 + far + app.room(), y: 90)
            if on { Rect().fill("#00ff00").frame(width: 60, height: 40).offset(x: 20, y: 160).transition("|fade") }
        }.frame(width: 400, height: 240)
        """
        for steps in [[1: "timed"], [1: "plain"], [1: "spring"], [1: "two"], [1: "slide", 4: "slide"], [1: "plain", 4: "timed"], [1: "refresh"], [1: "timed refresh"]] {
            for last in 0 ..< 13 {
                try compare("\(steps) \(last)") { _ in
                    room = 0
                    let screen = try open(source, size, libraries: libraries)
                    var frame = 0
                    return (try captureData(size, frame: { scale in
                        let runtime = screen.runtime, step = steps[frame] ?? ""
                        if step == "spring" { runtime.animateNextFlush(0.5, curve: .spring(response: 0.5, bounce: 0.3)) }
                        _ = runtime.handle(step == "spring" ? "plain" : step == "timed refresh" ? "timed" : step)
                        if step.hasSuffix("refresh") { room = 60; runtime.animateNextFlush(0.4); runtime.refreshEnvironment() }
                        screen.frame(self.size, scale: scale, time: 1 + Double(frame) * 0.06)
                    }, step: { _ in frame += 1; return frame <= last }), [screen], 0)
                }
            }
        }
    }

    private typealias Act = (Screen) -> Void
    private let rest: Act = { _ in }

    private func wheel(_ dy: Double, _ precise: Bool = true) -> Act { { _ = $0.scroll(CGPoint(x: 150, y: 260), dx: 0, dy: dy, precise: precise) } }

    private func glide(_ dy: Double) -> Act { { _ = $0.glide(CGPoint(x: 150, y: 260), dx: 0, dy: dy) } }

    private func press(_ y: Double) -> Act { { $0.down(CGPoint(x: 150, y: y), button: 0, clicks: 1, modifiers: 0) } }

    private func release(_ y: Double) -> Act { { $0.up(CGPoint(x: 150, y: y), button: 0, clicks: 1, modifiers: 0) } }

    private func beside(_ picture: Data) throws -> [UInt8] {
        let shown = try XCTUnwrap(TestPNG.decode(picture))
        return (0 ..< shown.rgba.count).lazy.filter { $0 / 4 % shown.width < 290 }.map { shown.rgba[$0] }
    }

    private func compareScrolling(_ rows: String, _ acts: [Act], pictures: [Int], held least: Int, special: String = "", foot: String = "", width: String = "280", height: String = "24 + (i % 5) * 7", jumps: Bool = false, movesBar: Bool = false, alone: Bool = false, rolls: Bool = false, look: String = "", line: UInt = #line) throws {
        hold(RustHostedPage.isOn, true) { RustHostedPage.isOn = $0 }
        hold(Screen.rustWheel, true) { Screen.rustWheel = $0 }
        hold(Screen.rollsWheel, rolls) { Screen.rollsWheel = $0 }
        let size = CGSize(width: 300, height: 400)
        let row = ##"Text("Row \(i) \(last == i ? "on" : "")").padding(6).frame(width: "## + width + ", height: " + height + ##").background(last == i ? "#ff8800" : "#dde4ff").onTap { last = i; log = log + "\(i)," }"## + look
        let source = """
        import scroll
        state rows = []
        state last = -1
        state draft = "a"
        state log = ""
        state wide = false
        on timed() { withAnimation(0.3) { wide = !wide } }
        \(alone ? "" : #"VStack(spacing: 0) { Text("Last \(log)").frame(width: 300, height: 40)"#)
            ScrollView\(foot.isEmpty ? "" : "(anchor: .bottom)") { \(rows) { for i in rows key i { \(special)\(row)\(special.isEmpty ? "" : " }") } } }.frame(width: 300\(foot.isEmpty ? ", height: \(alone ? 400 : 360)" : ""))
            \(foot)
        \(alone ? "" : "}")
        """
        func run(rust: Bool, steps: Int) throws -> (picture: Data, offsets: [Double], log: Value?) {
            RustHostedPage.isOn = rust
            let screen = try Screen(document: LoomCompiler.compile(source), title: "", size: size, state: ["rows": .list((100..<300).map(Value.int))])
            var offsets: [Double] = [], held = 0
            let picture = try film(screen, size, 1, steps: steps) { step in
                offsets.append(Double(screen.hostedPage?.scrollOffset?.y ?? screen.runtime.root.firstScrollDescendant?.scrollOffset.y ?? -1))
                held += screen.drawsRustPage ? 1 : 0
                acts[step](screen)
                if rolls { screen.rollWheel() }
            }
            if rust { XCTAssertGreaterThanOrEqual(held, steps == acts.count ? least : 1, rows, line: line) } else { XCTAssertEqual(held, 0, line: line) }
            return (picture, offsets, screen.runtime.value(of: "log"))
        }
        for steps in pictures + [acts.count] {
            let rust = try run(rust: true, steps: steps), swift = try run(rust: false, steps: steps)
            XCTAssertEqual(rust.log, swift.log, "\(rows) \(steps)", line: line)
            if !jumps, !movesBar || !rows.hasPrefix("Lazy") { for (step, pair) in zip(rust.offsets, swift.offsets).enumerated() { XCTAssertEqual(pair.0, pair.1, accuracy: 0.01, "\(rows) \(steps) step \(step)", line: line) } }
            if !jumps { XCTAssertTrue(try rust.picture == swift.picture || movesBar && beside(rust.picture) == beside(swift.picture), "\(rows) \(steps)", line: line) }
        }
    }

    func testAPageWithAListScrollsInRustAsInSwiftAndTakesPressesOnTheRightRow() throws {
        let rests = Array(repeating: rest, count: 120)
        let acts = [wheel(-13), wheel(-400), wheel(-2000), wheel(-37.5), press(260), release(260), wheel(-90), wheel(150), press(300), release(300), press(120), release(120)]
            + rests + [wheel(-700), { $0.key("home", modifiers: 0) }] + rests + [wheel(-333), press(200), release(200), wheel(-3, false)] + rests + [press(330), release(330), rest]
        for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] { try compareScrolling(rows, acts, pictures: [4, 5, 6, 7, 11, 133], held: 200) }
    }

    func testKeysMoveAListThatRustScrolledAndGivesBackAsInSwift() throws {
        func key(_ name: String, _ modifiers: UInt32 = 0) -> Act { { $0.key(name, modifiers: modifiers) } }
        let lift: Act = { _ = $0.lift() }, rests = Array(repeating: rest, count: 120)
        let ends = Array(repeating: wheel(-900), count: 12)
        let runs: [[Act]] = [
            [wheel(-333), key("pagedown")] + rests + [wheel(-41), press(200), release(200)] + rests + [key("down"), rest, wheel(-7), key("pageup")] + rests + [wheel(12), press(260), release(260), rest],
            [wheel(-500), key("pagedown"), rest, rest, wheel(-30), wheel(-30)] + rests + [key("end")] + rests + [wheel(55), key("home")] + rests + [wheel(-20), press(200), release(200), rest],
            [wheel(-60), wheel(-70), lift, glide(-65), glide(-50), key("pagedown"), rest, rest] + rests + [wheel(-20), key("up", 32), key("up", 32), rest, press(200), release(200), rest],
            [wheel(9), wheel(20), key("pagedown")] + rests + [wheel(-15), press(200), release(200), rest],
            ends + [wheel(-40), key("pageup")] + rests + [wheel(25), press(200), release(200), rest],
        ]
        for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] {
            for acts in runs { try compareScrolling(rows, acts, pictures: [2, 3, 5, 8, 14, 16, 40, 130].filter { $0 < acts.count }, held: 20, movesBar: true) }
        }
    }

    func testAChangeWithATimeRunsWhileAListScrollsGlidesOrIsPulledInRustAsInSwift() throws {
        let lift: Act = { _ = $0.lift() }, timed: Act = { _ = $0.runtime.handle("timed") }, rests = Array(repeating: rest, count: 24)
        let runs: [[Act]] = [
            [wheel(-300), timed, rest, wheel(-40), rest, wheel(-30), press(200), release(200)] + rests + [wheel(-20), press(200), release(200), rest],
            [wheel(-60), wheel(-70), lift, glide(-65), timed, glide(-50), glide(-40), glide(-30), glide(-20)] + rests + [wheel(-20), press(200), release(200), rest],
            [wheel(9), wheel(20), timed, wheel(5), rest, lift] + rests + [wheel(-20), press(200), release(200), rest],
            [wheel(9), wheel(20), lift, timed, rest, timed] + rests + [wheel(-20), press(200), release(200), rest],
        ]
        for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] {
            for (width, height) in [("wide ? 200 : 280", "24 + (i % 5) * 7"), ("280", "(wide ? 34 : 24) + (i % 5) * 7")] {
                for acts in runs { try compareScrolling(rows, acts, pictures: Array(3...11), held: 20, width: width, height: height) }
            }
        }
    }

    func testAViewThatFollowsAListOfAnotherPageMovesWithItWhileRustScrolls() throws {
        hold(RustHostedPage.isOn, true) { RustHostedPage.isOn = $0 }
        hold(Screen.rustWheel, true) { Screen.rustWheel = $0 }
        let size = CGSize(width: 120, height: 200), lift: Act = { _ = $0.lift() }
        func wheel(_ dy: Double) -> Act { { _ = $0.scroll(CGPoint(x: 60, y: 100), dx: 0, dy: dy, precise: true) } }
        func glide(_ dy: Double) -> Act { { _ = $0.glide(CGPoint(x: 60, y: 100), dx: 0, dy: dy) } }
        let acts: [Act] = [rest, wheel(-30), wheel(-25), rest, wheel(-40), lift, glide(-30), glide(-20), glide(-10), rest, wheel(50), rest]
        func film(rust: Bool, steps: Int) throws -> (picture: Data, held: Int) {
            RustHostedPage.isOn = rust
            func open(_ source: String) throws -> Screen {
                let screen = try Screen(document: LoomCompiler.compile(source), title: "", size: size, state: [:])
                screen.clock.uptime = { 0 }
                return screen
            }
            let page = try open("ZStack(alignment: .topLeading) { Media(\"list\").fillWidth().fillHeight(); Media(\"over\").frame(width: 120, height: 200) }.fillWidth().fillHeight()")
            let list = try open("ScrollView { VStack(spacing: 2) { for i in range(90) key i { Rect().fill(i % 2 == 0 ? \"#dde4ff\" : \"#ffeedd\").frame(width: 120, height: 20) } } }.fillWidth().fillHeight()")
            let over = try open("Rect().fill(\"#ff0000\").frame(width: 20, height: 20).scrollPath(offset: 0, at: [0, 200], x: [0, 90], y: [150, 10])")
            page.embedded = { $0 == "list" ? list : over }
            over.scrollPathPage = { [weak list] in list }
            var step = 0, held = 0
            let picture = try captureData(size, frame: { scale in
                if step > 0 { acts[step - 1](list) }
                page.frame(size, scale: scale, time: 1 + Double(step) / 60)
                held += list.drawsRustPage ? 1 : 0
                XCTAssertFalse(over.drawsRustPage)
            }, step: { _ in step += 1; return step <= steps })
            return (picture, held)
        }
        var pictures: Set<Data> = []
        for steps in 1 ... acts.count {
            let rust = try film(rust: true, steps: steps), swift = try film(rust: false, steps: steps)
            XCTAssertEqual(rust.held, steps + 1)
            XCTAssertEqual(swift.held, 0)
            XCTAssertTrue(rust.picture == swift.picture, "\(steps)")
            pictures.insert(swift.picture)
        }
        XCTAssertGreaterThan(pictures.count, 7)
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

    func testAPressOnAStripPulledSidewaysLeavesItWhereItIs() throws {
        let special = """
        if i == 104 {
            ScrollView(.horizontal, wheel: "horizontal") { HStack(spacing: 4) { for j in range(14) key j { Text("\\(j)").frame(width: 60, height: 50).background(last == j ? "#ff8800" : "#cce8cc").onTap { last = j; log = log + "s\\(j)," } } } }.frame(width: 280, height: 50)
        } else {
        """
        func turn(_ dx: Double) -> Act { { _ = $0.scroll(CGPoint(x: 150, y: 230), dx: dx, dy: 0, precise: true) } }
        let lift: Act = { _ = $0.lift() }, tap = [press(230), release(230)]
        for (first, back) in [(20.0, 30.0), (-5000, -30)] {
            let acts = [turn(first), turn(back)] + tap + [turn(back / 3), lift] + Array(repeating: rest, count: 30) + tap + [rest]
            for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] { try compareScrolling(rows, acts, pictures: [2, 3, 4, 5, 6, 38], held: acts.count, special: special) }
        }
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

    func testAPressWhileAListIsPulledLeavesItWhereItIs() throws {
        let lift: Act = { _ = $0.lift() }, rests = Array(repeating: rest, count: 6)
        let tap = [press(200), release(200)]
        let top = [wheel(9), wheel(20)] + tap + [lift, rest] + tap + rests + [wheel(-300)] + tap + [wheel(-20), rest]
        let end = Array(repeating: wheel(-350), count: 22) + [wheel(-137), wheel(-20)] + tap + [lift, rest] + tap + rests + [wheel(300)] + tap + [wheel(20), rest]
        for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] {
            for (acts, start) in [(top, 0), (end, 21)] { try compareScrolling(rows, acts, pictures: [4, 6, 8, 10, 16].map { $0 + start }, held: acts.count) }
        }
    }

    func testAPressAfterAJumpMeetsTheRowUnderItInRustAsInSwift() throws {
        let tap = [press(200), release(200)]
        for height in ["24 + (i % 5) * 7", "20 + (i * 37 % 11) * 26"] {
            for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] {
                let middle = [wheel(-4000)] + tap + [wheel(-35)] + tap + [rest, wheel(1500)] + tap + [wheel(-70), rest]
                try compareScrolling(rows, middle, pictures: [], held: middle.count, height: height, jumps: true)
                let end = [wheel(-90000), rest] + tap + [wheel(300)] + tap + [wheel(-90)] + tap + [rest]
                try compareScrolling(rows, end, pictures: [], held: end.count, height: height, jumps: true)
            }
        }
    }

    func testAPageWithSwipeActionsOrAVerticalSliderStaysInSwiftWhenRustTakesTheWheel() throws {
        hold(RustHostedPage.isOn, true) { RustHostedPage.isOn = $0 }
        hold(Screen.rustWheel, true) { Screen.rustWheel = $0 }
        let row = "Text(\"Swipe\").frame(width: 200, height: 52)"
        for (source, reason) in [
            (row + ".reveal(trailing: [[\"id\": \"read\", \"title\": \"Read\"]]) { }", "swipe actions"), (row + ".onSwipe { }", "swipe actions"),
            ("state level = 0.5\nSlider(value: $level, vertical: true).frame(width: 40, height: 100)", "vertical slider"),
        ] {
            let screen = try open(source, CGSize(width: 200, height: 100))
            for on in [true, false] {
                Screen.rustWheel = on
                XCTAssertEqual(RustHostedPage.refusal(screen.document, screen.runtime), on ? reason : nil, source)
            }
        }
    }

    func testAPressRightAfterTheHostMovedAListLightsTheRowUnderItInRustAsInSwift() throws {
        let move: Act = { screen in
            screen.wakeForReading()
            screen.runtime.root.forEachDescendant { if $0.kind == .scroll { $0.settleScroll(at: $0.scrollPosition + 70) } }
            self.press(200)(screen)
        }
        for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] {
            try compareScrolling(rows, [wheel(-100), rest, move, rest, rest, release(200), rest, wheel(-20), rest], pictures: [3, 4, 5], held: 9)
        }
    }

    func testANotchOfTheWheelRollsAListInRustAsInSwift() throws {
        func notch(_ count: Double) -> Act { wheel(-120 * count, false) }
        func stopped(_ act: @escaping Act) -> Act { { $0.stopWheel(); act($0) } }
        let rests = Array(repeating: rest, count: 24), few = Array(repeating: rest, count: 5)
        let runs: [[Act]] = [
            [notch(1)] + rests + [press(200), release(200), rest],
            [notch(2), rest, notch(1), rest, notch(1)] + rests + [notch(3), rest, rest, notch(-1)] + rests + [press(260), release(260), rest],
            [notch(-1), rest, notch(100)] + rests + [notch(2)] + rests + [notch(-1)] + rests,
            [notch(3)] + few + [stopped(press(200)), release(200)] + few + [notch(1)] + few + [stopped(wheel(-30)), wheel(-20)] + few,
            [notch(3)] + few + [stopped { $0.key("pagedown", modifiers: 0) }] + rests + rests + rests + rests + rests + [notch(1)] + few + [stopped { $0.cancelScroll() }] + few,
        ]
        for acts in runs { try compareScrolling("VStack(spacing: 3)", acts, pictures: [2, 4, 7, 9].filter { $0 < acts.count }, held: 20, movesBar: true, rolls: true) }
    }

    func testTheRowUnderARestingPointerLightsWhileAListScrollsInRustAsInSwift() throws {
        let over: Act = { $0.move(CGPoint(x: 150, y: 260), held: false) }, lift: Act = { _ = $0.lift() }, rests = Array(repeating: rest, count: 24)
        for look in [##".hoverColor("#00ff00")"##, ##".hoverColor("#00ff00").onHover { if hovering { log = log + "h\(i)," } }"##] {
            for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] {
                try compareScrolling(rows, [over, rest, wheel(-120), rest, wheel(-47), wheel(31), lift, glide(-65), glide(-40), rest, press(260), release(260), rest], pictures: Array(3...11), held: 9, look: look)
            }
            try compareScrolling("VStack(spacing: 3)", [over, rest, wheel(-240, false)] + rests + [rest], pictures: [4, 6, 9, 14, 20], held: 20, movesBar: true, rolls: true, look: look)
        }
    }

    func testAPressOnAPageThatIsOnlyAListKeepsItsPlaceInRustAsInSwift() throws {
        for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] {
            try compareScrolling(rows, [wheel(-333), press(200), release(200), rest, wheel(-41), press(120), release(120), rest], pictures: [2, 3, 5, 6], held: 8, alone: true)
        }
    }

    func testAListKeepsItsEndWhenAFieldBelowItGrows() throws {
        hold(Screen.rustKeys, true) { Screen.rustKeys = $0 }
        let field = """
        for line in range(length(draft)) key line { Rect().fill("#cce8cc").frame(width: 300, height: 20) }
        TextField("Message", text: $draft).frame(width: 300, height: 36)
        """
        let type: Act = { $0.edit(0, session: 0, range: nil, text: "b", selected: nil) }, send: Act = { $0.runtime.set("rows", .list((100..<301).map(Value.int))) }
        let together: Act = { screen in [self.press(385), self.release(385), type].forEach { $0(screen) } }
        for rows in ["LazyVStack(spacing: 3)", "VStack(spacing: 3)"] {
            try compareScrolling(rows, [press(385), release(385), type, rest, type, rest, send, rest, press(200), release(200), press(385), release(385), rest, together, rest, rest], pictures: [], held: 16, foot: field)
        }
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

    private func feed() -> (libraries: LoomLibraries, call: () -> LoomCall?, send: (Value) -> Void) {
        let libraries = LoomLibraries([LoomLibrary(name: "feed", summary: "", functions: [
            LoomFunction("rows", ["folder"], kind: .source, access: .app, summary: "")
        ])])
        var call: LoomCall?, update: ((Value) -> Void)?
        libraries.implementSource("feed.rows") { args, now, send in
            (call, update) = (now, send)
            send(self.rows(0 ..< 4, in: args[0].asInt ?? 0))
            return {}
        }
        return (libraries, { call }, { update?($0) })
    }

    private func row(_ id: Int, _ title: String? = nil, _ kind: String = "row") -> Value {
        .record(["id": .int(id), "title": .string(title ?? "Row \(id)"), "kind": .string(kind)])
    }

    private func rows(_ ids: some Sequence<Int>, in folder: Int = 0) -> Value { .list(ids.map { row($0 + folder * 100) }) }

    func testAPageHeldByRustShowsTheRowsOfItsSourceAfterEveryChange() throws {
        let size = CGSize(width: 300, height: 400)
        for handler in ["", ".onChange(of: count(rows)) { heard += newValue }"] {
            let source = #"""
            import feed
            state folder = 0
            state picked = 0
            state heard = 0
            state rows = [] from feed.rows(folder)
            VStack(spacing: 3) {
                Text("\(count(rows)) in \(folder), \(picked), \(heard)")\#(handler)
                if count(rows) == 0 { Text("Nothing here") }
                for row in rows key row.id {
                    if row.kind == "error" { Text("Failed: " + row.title).frame(width: 260, height: 40).background("#ffcccc") }
                    else if row.kind == "loading" { Rect().frame(width: 260, height: 12).background("#cccccc") }
                    else { Text(row.title).frame(width: 260, height: 24).background(picked == row.id ? "#ffaa00" : "#dde4ff").onTap { picked = row.id }.pressOpacity(1) }
                }
                Button("Next").frame(width: 260, height: 30).onTap { folder += 1 }
            }.frame(width: 300, height: 400)
            """#
            typealias Act = (Screen, (libraries: LoomLibraries, call: () -> LoomCall?, send: (Value) -> Void)) -> Void
            func ops(_ list: [LoomListOp]) -> Act { { _, feed in XCTAssertEqual(feed.call()?.applyListOps(list), true) } }
            func whole(_ value: Value) -> Act { { _, feed in feed.send(value) } }
            func with(_ items: [Value]) -> Value { .list(items) }
            let press: Act = { screen, _ in
                screen.down(CGPoint(x: 150, y: 200), button: 0, clicks: 1, modifiers: 0)
                screen.up(CGPoint(x: 150, y: 200), button: 0, clicks: 1, modifiers: 0)
            }
            let acts: [Act] = [
                ops([.insert(at: 4, record: row(4)), .insert(at: 5, record: row(5))]),
                ops([.insert(at: 0, record: row(-1)), .insert(at: 0, record: row(-2))]),
                ops([.remove(key: .int(1)), .patch(key: .int(3), fields: ["title": .string("Changed")])]),
                ops([.move(key: .int(5), to: 0), .insert(at: 0, record: row(9, nil, "loading"))]),
                whole(rows([7, 0, 1, 2, 3])),
                whole(rows([0, 1, 2, 3, 8])),
                whole(with([row(0), row(1, "No network", "error"), row(8)])),
                whole(with([row(8), row(1, "Again"), row(0), row(90, nil, "loading")])),
                whole(.list([])),
                whole(rows(20 ..< 26)),
                { screen, _ in screen.runtime.set("folder", .int(1)) },
                press, { _, _ in }, ops([.insert(at: 4, record: row(104)), .insert(at: 0, record: row(99))]), press, { _, _ in },
                { _, feed in
                    feed.send(self.rows(0 ..< 3))
                    XCTAssertEqual(feed.call()?.applyListOps([.insert(at: 0, record: self.row(50))]), true)
                    feed.send(self.rows([50, 0, 2]))
                },
                reader("Row 50", .press)
            ]
            func picture(rust: Bool, steps: Int) throws -> (Data, Value?, [String]) {
                hold(RustHostedPage.isOn, rust) { RustHostedPage.isOn = $0 }
                let feed = feed()
                let screen = try Screen(document: LoomCompiler.compile(source, libraries: feed.libraries), title: "", size: size, state: [:], libraries: feed.libraries)
                screen.runtime.activateSources()
                var heard: [String] = []
                let picture = try film(screen, size, 1, steps: steps) { step in
                    let nodes = screen.accessNodes()
                    XCTAssertEqual(nodes.allSatisfy { $0.owner is RustHostedPage }, rust, "\(step)")
                    heard.append(self.told(nodes))
                    XCTAssertEqual(screen.drawsRustPage, rust, "\(step)")
                    if step == 13 || step == 16 { XCTAssertGreaterThan(screen.runtime.value(of: "picked")?.asInt ?? 0, 98, "\(step)") }
                    acts[step](screen, feed)
                }
                XCTAssertEqual(screen.drawsRustPage, rust)
                return (picture, screen.runtime.value(of: "rows"), heard)
            }
            var pictures = Set<Data>()
            for steps in 0 ... acts.count {
                let rust = try picture(rust: true, steps: steps), swift = try picture(rust: false, steps: steps)
                XCTAssertEqual(rust.1, swift.1, "\(steps)")
                XCTAssertEqual(rust.2, swift.2, "\(steps)")
                XCTAssertEqual(rust.0, swift.0, "\(steps)")
                pictures.insert(swift.0)
            }
            XCTAssertGreaterThan(pictures.count, acts.count - 3)
        }
    }

    private typealias FeedAct = (Screen, (libraries: LoomLibraries, call: () -> LoomCall?, send: (Value) -> Void)) -> Void

    private func ops(_ list: [LoomListOp]) -> FeedAct { { _, feed in XCTAssertEqual(feed.call()?.applyListOps(list), true) } }
    private func whole(_ value: Value) -> FeedAct { { _, feed in feed.send(value) } }
    private func added(_ ids: Range<Int>, at index: Int) -> FeedAct { ops(ids.enumerated().map { .insert(at: index + $0, record: row($1)) }) }
    private func screen(_ act: @escaping (Screen) -> Void) -> FeedAct { { screen, _ in act(screen) } }
    private func reader(_ label: String, _ action: Access.Action) -> FeedAct { screen { screen in
        let node = screen.accessNodes().first { $0.label == label }
        XCTAssertNotNil(node, label)
        node.map { screen.perform($0, action, value: 0, text: "") }
    } }
    private func told(_ nodes: [Access.Node]) -> String {
        nodes.filter { !$0.frame.isEmpty }.map { "\($0.role) \($0.label) \($0.value) \($0.names) \($0.frame.applying(.init(scaleX: 100, y: 100)).integral)" }.joined(separator: "\n")
    }

    private func compareAsking(_ acts: [FeedAct?], pictures: [Int]? = nil, line: UInt = #line) throws -> [(asked: String, held: [Bool])] {
        hold(RustHostedPage.isOn, true) { RustHostedPage.isOn = $0 }
        hold(Screen.rustWheel, true) { Screen.rustWheel = $0 }
        let size = CGSize(width: 300, height: 400)
        return try ["LazyVStack", "VStack"].map { list in
            let source = #"""
            import feed
            state asked = ""
            state rows = [] from feed.rows(0)
            VStack(spacing: 0) {
                Text("\(count(rows)) asked \(asked)").frame(width: 300, height: 40)
                ScrollView {
                    \#(list)(spacing: 3) {
                        for row in rows key row.id {
                            if row.kind == "error" { Text("Failed: " + row.title).frame(width: 260, height: 40).background("#ffcccc") }
                            else if row.kind == "loading" { Rect().frame(width: 260, height: 12).background("#cccccc") }
                            else { Text(row.title).frame(width: 260, height: 24).background("#dde4ff") }
                        }
                    }
                }.frame(width: 300, height: 320).loadMore(id: "older", threshold: 60, token: count(rows))
                Button("Again").frame(width: 260, height: 30).onTap { asked = asked + "." }
            }
            on loadMore(id) { asked = asked + " " + id + "\(count(rows))" }
            """#
            func run(rust: Bool, steps: Int) throws -> (picture: Data, asked: [String], offsets: [Double], held: [Bool]) {
                RustHostedPage.isOn = rust
                let feed = feed()
                let screen = try Screen(document: LoomCompiler.compile(source, libraries: feed.libraries), title: "", size: size, state: [:], libraries: feed.libraries)
                screen.runtime.activateSources()
                var asked: [String] = [], offsets: [Double] = [], held: [Bool] = []
                let picture = try film(screen, size, 1, steps: steps) { step in
                    var scroll: Element?
                    screen.runtime.root.forEachDescendant { if $0.kind == .scroll { scroll = $0 } }
                    offsets.append(Double(screen.hostedPage?.scrollOffset?.y ?? scroll?.scrollOffset.y ?? -1))
                    asked.append(screen.runtime.value(of: "asked")?.asString ?? "")
                    held.append(screen.drawsRustPage)
                    acts[step]?(screen, feed)
                }
                return (picture, asked, offsets, held)
            }
            var last: (asked: String, held: [Bool]) = ("", [])
            for steps in pictures ?? Array(1 ... acts.count) {
                let rust = try run(rust: true, steps: steps), swift = try run(rust: false, steps: steps)
                XCTAssertEqual(rust.asked, swift.asked, "\(list) \(steps)", line: line)
                if list == "VStack" { XCTAssertEqual(rust.offsets, swift.offsets, "\(steps)", line: line) }
                if list == "VStack" || acts[steps - 1] == nil { XCTAssertTrue(rust.picture == swift.picture, "\(list) \(steps)", line: line) }
                XCTAssertFalse(swift.held.contains(true), line: line)
                last = (rust.asked.last ?? "", rust.held)
            }
            return last
        }
    }

    func testAScrolledPageHeldByRustAsksForMoreWhenSwiftDoesAndKeepsItsPlace() throws {
        func wheel(_ dy: Double) -> FeedAct { screen(self.wheel(dy)) }
        let rest: FeedAct? = nil
        let acts: [FeedAct?] = [
            rest, rest, added(4 ..< 6, at: 4), rest, added(6 ..< 40, at: 6), rest, wheel(-200), rest, added(-3 ..< 0, at: 0), rest,
            ops([.remove(key: .int(1)), .patch(key: .int(9), fields: ["title": .string("Changed")])]), wheel(-300), wheel(-300), rest, rest,
            ops([.insert(at: 42, record: row(900, nil, "loading"))]), rest,
            ops([.remove(key: .int(900))] + (40 ..< 80).enumerated().map { .insert(at: 42 + $0, record: row($1)) }), rest, wheel(-2000), rest,
            ops([.insert(at: 82, record: row(901, "No network", "error"))]), rest, wheel(-100), rest, wheel(5000), rest,
            whole(rows(20 ..< 70)), rest, wheel(-300), whole(rows((20 ..< 70).reversed())), rest, wheel(-3000), rest, whole(.list([])), rest, rest, whole(rows(0 ..< 3)), rest, whole(rows(0 ..< 30)), wheel(-900), rest
        ]
        for run in try compareAsking(acts) {
            XCTAssertGreaterThan(run.asked.count, 30)
            XCTAssertEqual(run.held, Array(repeating: true, count: acts.count))
        }
    }

    func testAMenuThatOpensWhileRowsAreOnTheirWayDoesNotAskForThemAgain() throws {
        let rest: FeedAct? = nil
        let open = screen { $0.openMenu = EditMenu(at: CGPoint(x: 150, y: 20), copying: "text", link: false, on: $0) }, close = screen { $0.openMenu = nil }
        let rests = [FeedAct?](repeating: nil, count: 20), fades = [FeedAct?](repeating: nil, count: 120)
        let acts: [FeedAct?] = [rest, rest, open, rest, rest, close] + rests + [added(4 ..< 44, at: 4), rest, screen(wheel(-860)), rest, open, rest, added(44 ..< 45, at: 44), rest, close]
            + fades + [added(45 ..< 46, at: 45), open, rest, close] + fades
        for run in try compareAsking(acts, pictures: [4, 5, 7, 26, 28, 30, 55, 155, acts.count]) {
            XCTAssertEqual(run.asked, " older4 older44 older45 older46")
            XCTAssertEqual(run.held.reduce(into: [Bool]()) { if $0.last != $1 { $0.append($1) } }, [true, false, true, false, true, false, true])
        }
    }

    func testAScreenReaderAndTheHoverFollowTheRowsOfASourceInRustAsInSwift() throws {
        hold(RustHostedPage.isOn, true) { RustHostedPage.isOn = $0 }
        hold(Screen.rustWheel, true) { Screen.rustWheel = $0 }
        let size = CGSize(width: 300, height: 400)
        for list in ["LazyVStack", "VStack"] {
            let source = """
            import feed
            state log = ""
            state rows = [] from feed.rows(0)
            VStack(spacing: 0) {
                Text(log).frame(width: 300, height: 40).accessibility("Log", value: log)
                ScrollView {
                    \(list)(spacing: 3) {
                        for row in rows key row.id { Text(row.title).frame(width: 260, height: 24).hoverColor("#ff8800").onTap { log = log + " " + row.title }.accessibilityAction("Open") { log = log + " open " + row.title } }
                    }
                }.frame(width: 300, height: 320).loadMore(id: "older", threshold: 60, token: count(rows))
            }
            on loadMore(id) { log = log + " more" }
            """
            let point = CGPoint(x: 150, y: 200), rest = screen { _ in }
            let acts: [FeedAct] = [
                whole(rows(0 ..< 60)), rest, screen { $0.move(point, held: false) }, rest, screen(wheel(-40)), rest, screen(wheel(-300)), rest, rest, reader("Row 14", .press), rest, rest, reader("Row 15", .named), rest, rest,
                added(-3 ..< 0, at: 0), rest, rest, reader("Row 14", .press), rest, rest, ops([.remove(key: .int(15)), .patch(key: .int(16), fields: ["title": .string("Changed")])]), rest, rest, reader("Changed", .named), rest, rest
            ]
            func run(rust: Bool, steps: Int) throws -> (picture: Data, heard: [String], held: [Bool]) {
                RustHostedPage.isOn = rust
                let feed = feed()
                let screen = try Screen(document: LoomCompiler.compile(source, libraries: feed.libraries), title: "", size: size, state: [:], libraries: feed.libraries)
                screen.runtime.activateSources()
                var heard: [String] = [], held: [Bool] = []
                let picture = try film(screen, size, 1, steps: steps) { step in
                    held.append(screen.drawsRustPage)
                    let nodes = screen.accessNodes()
                    XCTAssertEqual(screen.drawsRustPage, held[step], "\(list) \(step)")
                    heard.append(self.told(nodes))
                    acts[step](screen, feed)
                }
                return (picture, heard, held)
            }
            for steps in [4, 6, 8, 9, 12, 18, 21, 24, acts.count] {
                let rust = try run(rust: true, steps: steps), swift = try run(rust: false, steps: steps)
                XCTAssertTrue(rust.picture == swift.picture, "\(list) \(steps)")
                XCTAssertFalse(swift.held.contains(true))
                guard steps == acts.count else { continue }
                for (step, pair) in zip(rust.heard, swift.heard).enumerated() { XCTAssertEqual(pair.0, pair.1, "\(list) \(step)") }
                XCTAssertGreaterThan(rust.held.filter { $0 }.count, acts.count - 6, "\(list) \(rust.held)")
                XCTAssertTrue(swift.heard.last?.contains("Row 14 open Row 15 Row 14 open Changed") == true, swift.heard.last ?? "")
            }
        }
    }
}
#endif
