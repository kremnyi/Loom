#if LOOM_PORTABLE
@testable import LoomDesktop
import CLoomHost
import Foundation
import LoomCompiler
import LoomCore
import LoomNavigation
@testable import LoomUI
import XCTest

final class SheetPictureTests: SheetPictureBase {
    func testPictureAndCost() throws { try measure("after") }
}

final class SheetPictureSoftTests: SheetPictureBase {
    override class func setUp() {
        super.setUp()
        setenv("LOOM_HOST_EFFECTS", "0", 1)
    }
    func testPictureAndCost() throws { try measure("NAME-software") }
}

class SheetPictureBase: XCTestCase {
    nonisolated(unsafe) private static var step: ((UInt32) -> Bool)?
    private var window: LoomViewWindow!
    private var stage: DesktopStage!
    private let size = CGSize(width: 440, height: 480)
    private var now = LoomHostClock.now

    override func setUp() {
        super.setUp()
        prepareDesktopText()
        now = LoomHostClock.now
        DesktopStage.install()
        LoomHostMotion.now = { [unowned self] in self.now }
        Desktop.drawsFrames = true
    }

    override func tearDown() {
        (Desktop.layers, Desktop.screen, Desktop.back, Desktop.stage) = ([], nil, nil, nil)
        LoomView.makeSurface = nil
        LoomHostMotion.onNeedsFrame = nil
        LoomHostMotion.now = { LoomHostClock.now }
        Desktop.drawsFrames = false
        super.tearDown()
    }

    private final class Sheet: LoomDocumentModalContent {
        let document: LoomView
        let chrome: Document
        var view: LoomPlatformView { document }
        var modalFrame = CGRect(x: 0, y: 0, width: 320, height: 400)
        var modalSize = CGSize(width: 320, height: 400)
        let modalTraits = LoomDocumentModal.Traits(), modalCornerRadius: CGFloat = 14, modalBackgroundColor: LoomColor? = nil

        init(_ document: LoomView, _ chrome: Document) {
            (self.document, self.chrome) = (document, chrome)
            document.frame = modalFrame
        }
        func modalChrome(bounds: CGSize) -> LoomDocumentModal.Chrome {
            .init(document: chrome, state: ["requested": LoomDocumentModal.requested(modalSize), "bw": .double(bounds.width), "bh": .double(bounds.height)], context: document.context)
        }
        func modalAttach(_ modal: LoomDocumentModal?, window: LoomHostWindow) {}
        func modalLoad() {}
        func modalWhenReady(_ ready: @escaping () -> Void) -> () -> Void { ready(); return {} }
        func modalWillAppear() {}
        func modalDidAppear(_ animated: Bool) {}
        func modalWillDisappear() {}
        func modalDidDisappear() {}
        func modalMeasure(_ size: CGSize) {}
        func modalLayout(_ frame: CGRect, duration: Double?, curve: String) { document.frame = frame }
        func modalDidResize(_ size: CGSize, animated: Bool) {}
        func modalPerform(_ action: String, _ arguments: [Value], in modal: LoomDocumentModal) -> LoomDocumentModal.KeyResult? { nil }
        func modalFirstResponder() -> LoomFocusTarget? { document }
    }

    private static let chrome = """
    state requested = nil
    state bw = 0
    state bh = 0
    state masked = true
    state moves = nil
    on present(steps, layer) { moves = ["done": "chrome", "chrome": ["duration": 0.2, "opacity": [0, 1]]] }
    on dismiss(kind, layer) { moves = ["done": "chrome", "chrome": ["duration": 0.2, "opacity": [1, 0]]] }
    ZStack {
        Rect().fill("#00000050").fillWidth().fillHeight().id("dim")
        ZStack(alignment: .topLeading) {
            Rect().fill("#ffffff").cornerRadius(14).frame(width: requested[0], height: requested[1]).id("modal.page")
            Media("modal:content").frame(width: requested[0], height: requested[1]).cornerRadius(14).mask(masked ? ["verticalFade": [50 / requested[1], 1 - 66 / requested[1]]] : nil).id("modal.content")
            ZStack { Text("Add Members").fontSize(15).fontWeight("semibold").color("#000000") }.frame(width: requested[0], height: 50).aboveNatives()
            ZStack { Text("Add").fontSize(14).fontWeight("semibold").color("#ffffff") }.frame(width: requested[0] - 32, height: 40).background("#3390ec").cornerRadius(10).margin(leading: 16, top: requested[1] - 53).aboveNatives()
        }.frame(width: requested[0], height: requested[1]).id("modal.container")
    }.frame(width: bw, height: bh)
    """

    private static let rows = """
    meta background = "clear"
    state shift = 27
    VStack(spacing: 0) {
        for i in range(0, 10) {
            HStack(spacing: 10) {
                Circle().fill(["#e17076", "#7bc862", "#65aadd", "#a695e7", "#ee7aae"][i % 5]).frame(width: 36, height: 36)
                VStack(alignment: .leading, spacing: 2) {
                    Text(["Anna Bright", "Boris Hill", "Clara Stone", "David Lake", "Emma Woods"][i % 5]).fontSize(14).fontWeight("semibold").color("#000000")
                    Text("last seen recently").fontSize(12).color("#808080")
                }
                Spacer()
            }.padding(leading: 16).frame(width: 320, height: 48)
        }
    }.offset(y: -shift).frame(width: 320, height: 400, alignment: .topLeading).clip()
    """

    private func pass(_ seconds: Double) {
        now += seconds
        _ = RunLoop.main.run(mode: .default, before: .distantPast)
        frame(Float(size.width), Float(size.height), 2, now)
    }

    private func capture(_ file: String) {
        XCTAssertTrue(loom_host_capture(file, Float(size.width), Float(size.height), 2, { width, height, scale, time in frame(width, height, scale, time) },
                                        { _, _, _, _, _, _ in }, { _, _, _, _, _ in }, { _, _, _ in }, { _ in false }))
    }

    func measure(_ name: String) throws {
        window = LoomViewWindow(size: size)
        let context = LoomUIContext(theme: .light, localize: { $0 })
        let page = LoomView(document: try LoomCompiler.compile("Rect().gradient(colors: [\"#c9e4b8\", \"#8fc7a0\"], angle: 60).fillWidth().fillHeight()"), context: context, frame: CGRect(origin: .zero, size: size), trust: .app)
        window.root.addSubview(page)
        stage = try DesktopStage(window, title: "Sheet")
        stage.show()
        pass(0.1)
        let rows = LoomView(document: try LoomCompiler.compile(Self.rows), context: context, trust: .app, rendersInitially: false)
        let modal = LoomDocumentModal(content: Sheet(rows, try LoomCompiler.compile(Self.chrome)), window: window)
        modal.show()
        for _ in 0..<12 { pass(0.05) }
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let file = folder.appendingPathComponent("sheet.png").path
        capture(file)
        let text = try Data(contentsOf: URL(fileURLWithPath: file)).base64EncodedString()
        var rest = Substring(text), part = 0
        while !rest.isEmpty {
            print("PICTURE \(name) \(part) \(rest.prefix(3000))")
            (rest, part) = (rest.dropFirst(3000), part + 1)
        }
        func frames(_ count: Int, _ change: @escaping (Int) -> Void) -> [Double] {
            var times: [Double] = [], began: UInt64 = 0
            Self.step = { index in
                let ended = DispatchTime.now().uptimeNanoseconds
                if index > 0 { times.append(Double(ended - began) / 1e6) }
                guard index < count else { return false }
                change(Int(index))
                began = DispatchTime.now().uptimeNanoseconds
                return true
            }
            XCTAssertTrue(loom_host_capture(file, Float(size.width), Float(size.height), 2, { width, height, scale, time in loom_host_cut(0, 0, 1, 1); frame(width, height, scale, time) },
                                            { _, _, _, _, _, _ in }, { _, _, _, _, _ in }, { _, _, _ in }, { SheetPictureBase.step?($0) ?? false }))
            Self.step = nil
            return Array(times.dropFirst(5))
        }
        func spread(_ times: [Double]) -> String {
            let sorted = times.sorted()
            func at(_ part: Double) -> String { String(format: "%.2f", sorted[Int(Double(sorted.count - 1) * part)]) }
            return "\(at(0.5)) ms (\(at(0.25)) to \(at(0.75)), \(times.count) frames)"
        }
        var built: [String: [Double]] = [:], whole: [String: [Double]] = [:]
        for _ in 0..<3 {
            for masked in [false, true] {
                let state = masked ? "with a fade" : "without a fade"
                modal.rootView.set(["masked": .bool(masked)])
                pass(1.0 / 60)
                pass(1.0 / 60)
                built[state + ", scrolling", default: []] += frames(45) { rows.runtime.set("shift", .int($0 % 30)); rows.updateNow() }
                built[state + ", at rest", default: []] += frames(45) { _ in }
                for index in 0..<12 {
                    rows.runtime.set("shift", .int(index))
                    rows.updateNow()
                    let start = DispatchTime.now().uptimeNanoseconds
                    XCTAssertTrue(loom_host_capture(file, Float(size.width), Float(size.height), 2, { width, height, scale, time in loom_host_cut(0, 0, 1, 1); frame(width, height, scale, time) },
                                                    { _, _, _, _, _, _ in }, { _, _, _, _, _ in }, { _, _, _ in }, { _ in false }))
                    if index > 1 { whole[state, default: []].append(Double(DispatchTime.now().uptimeNanoseconds - start) / 1e6) }
                }
            }
        }
        let first = ProcessInfo.processInfo.environment["LOOM_HOST_EFFECTS"] ?? "not set"
        print("PRINT \(name): effects of the renderer \(loom_glass_supported()), LOOM_HOST_EFFECTS \(first), moving \(LoomHostMotion.isRunning)")
        for (state, times) in built.sorted(by: { $0.key < $1.key }) { print("PRINT \(name): one frame built, \(state): \(spread(times))") }
        for (state, times) in whole.sorted(by: { $0.key < $1.key }) { print("PRINT \(name): window opened, drawn and read back, \(state): \(spread(times))") }
    }
}
#endif
