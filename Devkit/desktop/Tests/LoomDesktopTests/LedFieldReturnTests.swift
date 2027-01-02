@testable import LoomDesktop
@_spi(PixelProof) @_spi(LoomDesktop) @testable import LoomRenderer
import CLoomHost
import LoomCompiler
@testable import LoomCore
@testable import LoomNavigation
@_spi(LoomTools) @testable import LoomUI
import XCTest

final class LedFieldReturnTests: LayerWindowTestCase {
    private final class Controller {}

    private let frame = CGRect(x: 0, y: 0, width: 200, height: 260)
    private let controller = Controller()
    private var typesAsKeys = false
    private var sent: [String] = []

    private func page(_ source: String, _ slots: [String: LoomHostView] = [:]) throws -> LoomView {
        LoomView(document: try LoomCompiler.compile(source), context: LoomUIContext(theme: .light, localize: { $0 }), frame: frame,
                 media: { element, _ in slots[element.image].map { LoomViewSlot($0) } }, trust: .app)
    }

    private func give(_ page: LoomView, focusesOnOpen: Bool = true) {
        LoomView.windowBridge.setResponder(window, controller, .low) { [weak self, weak page] in
            guard let self, let page else { return nil }
            let current = self.window.focusTarget, view = (current as? LoomViewInput)?.view ?? current as? LoomHostView
            if current !== page, view?.isDescendant(of: page) == true { return current as? LoomPlatformResponder }
            return focusesOnOpen ? page.firstTextInputResponder() : nil
        }
    }

    private func mount(_ source: String, depth: Int) throws -> LoomView {
        let inner = try page(source)
        var top = inner
        for level in 1 ..< depth { top = try page("Media(\"slot\(level)\").frame(width: 200, height: 100)", ["slot\(level)": top]) }
        try openWindow("Loom", with: top)
        stageFrames(size, 4, step: 0.5)
        return inner
    }

    private func press(_ id: String, in view: LoomView) -> () -> Void {
        {
            guard let element = view.element(id: id) else { return XCTFail("no element \(id)") }
            let rect = view.rect(of: element)
            let p = view.convert(CGPoint(x: rect.midX, y: rect.midY), to: nil)
            for kind: UInt32 in 0 ... 2 { loom_host_send_mouse(kind, Float(p.x), Float(p.y), false, 1) }
        }
    }

    private func pressBelowTheInnerPage(_ inner: LoomView) -> () -> Void {
        {
            let p = inner.convert(CGPoint(x: 100, y: 150), to: nil)
            for kind: UInt32 in 0 ... 2 { loom_host_send_mouse(kind, Float(p.x), Float(p.y), false, 1) }
        }
    }

    private func type(_ letter: String) -> () -> Void {
        { [self] in
            if typesAsKeys { _ = loom_host_send_key(letter, true, false) }
            else { loom_host_send_text(0, letter, .max, .max) }
        }
    }

    private func enter() -> () -> Void { { _ = loom_host_send_key("enter", false, false) } }

    private let ordinary = """
        state first = ""
        state second = ""
        state busy = false
        VStack(alignment: .leading, spacing: 0) {
          VStack(spacing: 0) {
            TextField("First", text: $first).disabled(busy).onTap { emit("sent", first) }.frame(width: 200, height: 30).id("first")
            TextField("Second", text: $second).disabled(busy).onTap { emit("sent", second) }.frame(width: 200, height: 30).id("second")
          }
            VStack { VStack { Rect().frame(width: 200, height: 40).id("ground") } }
        }
        """

    private let secret = """
        state busy = false
        VStack(alignment: .leading, spacing: 0) {
          VStack(spacing: 0) {
            TextField("New").secure().secretField("password").disabled(busy).frame(width: 200, height: 30).id("first")
            TextField("Again").secure().secretField("again").disabled(busy).frame(width: 200, height: 30).id("second")
          }
            VStack { VStack { Rect().frame(width: 200, height: 40).id("ground") } }
        }
        """

    private struct Page {
        let view: LoomView
        let texts: () -> [String]
    }

    private func opened(_ secure: Bool, depth: Int) throws -> Page {
        typesAsKeys = typesAsKeys || secure
        let view = try mount(secure ? secret : ordinary, depth: depth)
        guard secure else {
            view.onEmit = { [unowned self] name, value in if name == "sent" { sent.append(value.first?.asString ?? "") } }
            return Page(view: view) { ["first", "second"].map { view.runtime.value(of: $0)?.asString ?? "" } }
        }
        let fields = [LoomSecretField(), LoomSecretField()]
        fields[0].onSubmit = { [unowned self] in sent.append($0) }
        fields[1].onSubmit = { [unowned self] in sent.append($0) }
        view.bindSecretField("password", fields[0])
        view.bindSecretField("again", fields[1])
        return Page(view: view) { fields.map(\.text) }
    }

    private func autofocused(depth: Int, secure: Bool, besideThePage: Bool = false) throws {
        let page = try opened(secure, depth: depth), view = page.view
        give(view)
        XCTAssertTrue(view.focusField(id: "first"))
        var heard: [[String]] = []
        let beside = besideThePage ? pressBelowTheInnerPage(view) : press("ground", in: view)
        ledSteps([type("a"), beside, type("b"), type("c"), enter(), { heard.append(page.texts()) }])
        XCTAssertTrue(heard.last == ["abc", ""], "depth \(depth) keys \(typesAsKeys): \((heard.last ?? []).map(\.count))")
        XCTAssertTrue(sent == ["abc"], "depth \(depth) keys \(typesAsKeys): Return \(sent.map(\.count))")
    }

    func testTheFieldAPageFocusedByItselfKeepsLettersAndReturn() throws { try autofocused(depth: 1, secure: false) }
    func testTheFieldAnInnerPageFocusedByItselfKeepsLettersAndReturn() throws { try autofocused(depth: 2, secure: false) }
    func testTheSecretFieldAPageFocusedByItselfKeepsLettersAndReturn() throws { try autofocused(depth: 1, secure: true) }
    func testTheSecretFieldAnInnerPageFocusedByItselfKeepsLettersAndReturn() throws { try autofocused(depth: 2, secure: true) }
    func testTheFieldOfADeeperPageKeepsLettersAndReturn() throws { try autofocused(depth: 3, secure: false) }
    func testTheSecretFieldOfADeeperPageKeepsLettersAndReturn() throws { try autofocused(depth: 3, secure: true) }
    func testTheFieldAnInnerPageFocusedByItselfKeepsKeys() throws { typesAsKeys = true; try autofocused(depth: 2, secure: false) }

    func testAPressOnTheOuterPageKeepsTheLettersOfTheInnerField() throws { try autofocused(depth: 2, secure: false, besideThePage: true) }
    func testAPressOnTheOuterPageKeepsTheLettersOfTheInnerSecretField() throws { try autofocused(depth: 2, secure: true, besideThePage: true) }

    private func firstKey(_ name: String, secure: Bool) throws {
        typesAsKeys = true
        let page = try opened(secure, depth: 2), view = page.view
        give(view)
        XCTAssertTrue(view.focusField(id: "first"))
        var heard: [[String]] = []
        let key: () -> Void = { _ = loom_host_send_key(name, false, false) }
        ledSteps([type("a"), type("b"), press("ground", in: view), key] + [{ heard.append(page.texts()) }])
        let expected = ["backspace": "a", "enter": "ab"][name] ?? ""
        XCTAssertTrue(heard.last == [expected, ""], "\(name) secure \(secure): \((heard.last ?? []).map(\.count))")
        XCTAssertTrue(sent == (name == "enter" ? ["ab"] : []), "\(name) secure \(secure): Return \(sent.map(\.count))")
    }

    func testBackspaceIsTheFirstKeyAfterThePress() throws { try firstKey("backspace", secure: false) }
    func testBackspaceIsTheFirstKeyAfterThePressOnASecretField() throws { try firstKey("backspace", secure: true) }
    func testReturnIsTheFirstKeyAfterThePress() throws { try firstKey("enter", secure: false) }
    func testReturnIsTheFirstKeyAfterThePressOnASecretField() throws { try firstKey("enter", secure: true) }

    private func firstTab(depth: Int) throws {
        let view = try mount("""
            VStack(spacing: 0) {
              VStack(spacing: 0) {
                Button("One") { emit("sent", "one") }.frame(width: 200, height: 30)
                Button("Two") { emit("sent", "two") }.frame(width: 200, height: 30)
              }
            }
            """, depth: depth)
        view.onEmit = { [unowned self] _, value in sent.append(value.first?.asString ?? "") }
        give(view, focusesOnOpen: false)
        let tab: () -> Void = { _ = loom_host_send_key("tab", false, false) }
        ledSteps([tab, enter(), tab, enter(), {}])
        XCTAssertEqual(sent, ["one", "two"], "depth \(depth)")
    }

    func testTabReachesAPageThatWasNeverPressed() throws { try firstTab(depth: 1) }
    func testTabReachesAnInnerPageThatWasNeverPressed() throws { try firstTab(depth: 2) }

    private func afterThePress(_ secure: Bool, _ steps: (LoomView) -> [() -> Void], focusesOnOpen: Bool = true, expecting: [String]) throws {
        let page = try opened(secure, depth: 2), view = page.view
        give(view, focusesOnOpen: focusesOnOpen)
        XCTAssertTrue(view.focusField(id: "first"))
        var heard: [[String]] = []
        ledSteps([type("a")] + steps(view) + [type("b"), { heard.append(page.texts()) }])
        XCTAssertTrue(heard.last == expecting, "secure \(secure): \((heard.last ?? []).map(\.count))")
    }

    func testAPressOnAnotherFieldMovesTheLettersThere() throws {
        try afterThePress(false, { [press("ground", in: $0), press("second", in: $0)] }, expecting: ["a", "b"])
    }

    func testAPressOnAnotherSecretFieldMovesTheLettersThere() throws {
        try afterThePress(true, { [press("ground", in: $0), press("second", in: $0)] }, expecting: ["a", "b"])
    }

    func testABusyPageGetsNothingAfterAPressOnFreeGround() throws {
        for secure in [false, true] {
            try afterThePress(secure, { view in [{ view.runtime.set("busy", .bool(true)) }, press("ground", in: view)] }, expecting: ["a", ""])
        }
    }

    func testAPageThatDoesNotFocusOnOpenGetsNothingAfterAPressOnFreeGround() throws {
        for secure in [false, true] {
            try afterThePress(secure, { [press("ground", in: $0)] }, focusesOnOpen: false, expecting: ["a", ""])
        }
    }

    func testTheSameSecretFieldOfAnotherInnerPageTakesNoLetterOfTheOneThatWasLeft() throws {
        typesAsKeys = true
        let one = try page(secret), other = try page(secret)
        let top = try page("VStack(spacing: 0) { Media(\"one\").frame(width: 200, height: 100)\nMedia(\"other\").frame(width: 200, height: 100) }", ["one": one, "other": other])
        try openWindow("Loom", with: top)
        stageFrames(size, 4, step: 0.5)
        let fields = [one, other].map { page in
            let field = LoomSecretField()
            page.bindSecretField("password", field)
            return field
        }
        give(other)
        XCTAssertTrue(one.focusField(id: "first"))
        var heard: [[String]] = []
        ledSteps([type("a"), press("ground", in: one), type("b"), { heard.append(fields.map(\.text)) }])
        XCTAssertTrue(heard.last == ["a", ""], "\((heard.last ?? []).map(\.count))")
    }

    func testTheFieldOfAnotherInnerPageGetsNothing() throws {
        for secure in [false, true] {
            typesAsKeys = secure
            let source = secure ? secret : ordinary
            let one = try page(source), other = try page(source)
            let top = try page("VStack(spacing: 0) { Media(\"one\").frame(width: 200, height: 130)\nMedia(\"other\").frame(width: 200, height: 130) }", ["one": one, "other": other])
            try openWindow("Loom", with: top)
            stageFrames(size, 4, step: 0.5)
            let fields = [one, other].map { page in
                let field = LoomSecretField()
                page.bindSecretField("password", field)
                return field
            }
            give(one)
            XCTAssertTrue(one.focusField(id: "first"))
            var heard: [[String]] = []
            ledSteps([type("a"), press("ground", in: one), type("b"), {
                heard.append(secure ? fields.map(\.text) : [one, other].map { $0.runtime.value(of: "first")?.asString ?? "" })
            }])
            XCTAssertTrue(heard.last == ["ab", ""], "secure \(secure): \((heard.last ?? []).map(\.count))")
            stage = nil
            window = nil
        }
    }

    private func mixed(secretFirst: Bool) throws {
        typesAsKeys = secretFirst
        let view = try mount("""
            state plain = ""
            VStack(alignment: .leading, spacing: 0) {
              VStack(spacing: 0) {
                \(secretFirst ? "TextField(\"New\").secure().secretField(\"password\")" : "TextField(\"Name\", text: $plain)").frame(width: 200, height: 30).id("first")
                \(secretFirst ? "TextField(\"Name\", text: $plain)" : "TextField(\"New\").secure().secretField(\"password\")").frame(width: 200, height: 30).id("second")
              }
                VStack { VStack { Rect().frame(width: 200, height: 40).id("ground") } }
            }
            """, depth: 2)
        let field = LoomSecretField()
        view.bindSecretField("password", field)
        give(view)
        XCTAssertTrue(view.focusField(id: "first"))
        var heard: [[String]] = []
        ledSteps([type("a"), press("ground", in: view), type("b"), { heard.append([field.text, view.runtime.value(of: "plain")?.asString ?? ""]) }])
        XCTAssertTrue(heard.last == (secretFirst ? ["ab", ""] : ["", "ab"]), "secret first \(secretFirst): \((heard.last ?? []).map(\.count))")
    }

    func testLettersOfASecretFieldNeverReachAnOrdinaryOne() throws { try mixed(secretFirst: true) }
    func testLettersOfAnOrdinaryFieldNeverReachASecretOne() throws { try mixed(secretFirst: false) }
}
