@testable import LoomDesktop
@_spi(PixelProof) @_spi(LoomDesktop) @testable import LoomRenderer
import CLoomHost
import LoomCompiler
@testable import LoomCore
@testable import LoomNavigation
@_spi(LoomTools) @testable import LoomUI
import XCTest

final class LedBarPressTests: LayerWindowTestCase {
    private final class Page: LoomScreenHost {
        let document: LoomView
        var heard: [String] = []
        var typesInOpen = true

        init(_ source: String) throws {
            document = LoomView(document: try LoomCompiler.compile(source), context: LoomUIContext(theme: .light, localize: { $0 }), trust: .app, rendersInitially: false)
            super.init()
            barTitle = "Passcode"
            didSetReady = true
        }

        override func defaultInitializer() -> LoomPlatformView {
            document.frame = _frameRect
            return document
        }

        override var navigationBarActions: [Value]? { [.string("done")] }
        override func performNavigationBarAction(_ id: String) { heard.append(id) }
        override func becomeFirstResponder() -> Bool? { typesInOpen }
        override func firstResponder() -> LoomFocusTarget? { typesInOpen ? document.firstTextInputResponder() : nil }
    }

    private static let bar = """
        meta acceptsFocus = false
        state bar = nil
        state center = 0
        state trailing = 0
        state trailingWidth = 0
        state blurEnabled = false
        state barLeading = 0
        ZStack(alignment: .topLeading) {
            HStack(spacing: 0) {
                Spacer()
                Rect().fill(.accent).frame(width: 60, height: 40).onTap { emit("navigationAction", "done") }.id("done")
            }.frame(width: 400, height: 50)
        }.frame(width: 400, height: 50).hitThrough()
        """

    private var navigation: LoomNavigationHost!

    override func tearDown() {
        navigation = nil
        NavigationBarStyle.skinned = nil
        super.tearDown()
    }

    private func settle() { stageFrames(size, 4, step: 0.5) }

    private func start(_ page: Page) throws {
        let bar = try LoomCompiler.compile(Self.bar)
        NavigationBarStyle.skinned = { _, _ in bar }
        window = LoomViewWindow(size: size)
        navigation = LoomNavigationHost(page, window)
        navigation._frameRect = window.root.bounds
        navigation.view.autoresizingMask = [.width, .height]
        window.root.addSubview(navigation.view)
        navigation.viewDidAppear(false)
        try openWindow("Stage", in: window)
        settle()
    }

    private func point(_ id: String, in view: LoomView) throws -> CGPoint {
        let rect = view.rect(of: try XCTUnwrap(view.element(id: id), id))
        return view.convert(CGPoint(x: rect.midX, y: rect.midY), to: nil)
    }

    private func pressBar(_ page: Page, apart: Bool) throws {
        let p = try point("done", in: try XCTUnwrap(page.navigationBarSurface))
        let events: [() -> Void] = (0 ... 2).map { kind in { loom_host_send_mouse(UInt32(kind), Float(p.x), Float(p.y), false, 1) } }
        if apart { ledSteps(events.flatMap { [$0, {}] }) } else { sendLed { events.forEach { $0() } } }
        settle()
    }

    private func presses(_ source: String, typed: Bool) throws {
        for apart in [false, true] {
            let page = try Page(source)
            page.typesInOpen = typed
            try start(page)
            if typed {
                sendLed { loom_host_send_text(0, "a", .max, .max) }
                settle()
            }
            try pressBar(page, apart: apart)
            XCTAssertEqual(page.heard, ["done"], "apart \(apart), focused \(window.focusTarget.map { String(describing: Swift.type(of: $0)) } ?? "none")")
            try pressBar(page, apart: apart)
            XCTAssertEqual(page.heard, ["done", "done"], "the second press, apart \(apart)")
            if typed {
                sendLed { loom_host_send_text(0, "b", .max, .max) }
                settle()
                if source == Self.secret {
                    let secret = LoomSecretField()
                    var submitted: [String] = []
                    secret.onSubmit = { submitted.append($0) }
                    page.document.bindSecretField("password", secret)
                    secret.submit()
                    XCTAssertTrue(submitted == ["ab"], "apart \(apart) \(submitted.map(\.count))")
                } else {
                    XCTAssertEqual(page.document.runtime.value(of: "name")?.asString, "ab", "apart \(apart)")
                }
            }
        }
    }

    private static let secret = """
        VStack { TextField("New").secure().secretField("password").frame(width: 200, height: 30)
            TextField("Again").secure().secretField("again").frame(width: 200, height: 30) }
        """

    func testABarButtonHearsAPressOverAPageWithAFocusedSecretField() throws { try presses(Self.secret, typed: true) }
    func testABarButtonHearsAPressOverAPageWithAFocusedField() throws { try presses("state name = \"\"\nTextField(\"Name\", text: $name).frame(width: 200, height: 30)", typed: true) }
    func testABarButtonHearsAPressOverAPageWithNothingFocused() throws { try presses("VStack { Text(\"Nothing\") }", typed: false) }
}
