import AppKit
import XCTest
@testable import LoomCompiler
@testable import LoomCore
@testable import LoomUI

final class TabGroupElasticSelectionTests: XCTestCase {
    private var views: [LoomMacPageView] = []
    private var application: NSApplication?
    private var savedReduceMotion = LoomTabGroup.reduceMotion
    private var savedLensEnabled = LoomTabGroup.lensEnabled
    private var savedNow = LoomTabGroup.now
    private var savedEventTime = LoomTabGroup.eventTime
    private var clock: TimeInterval = 1
    private let origin = CGPoint(x: 20, y: 100)
    private let rest: [Double] = [1, 1, 0, 0]

    override func setUp() {
        super.setUp()
        application = NSApp
        if ProcessInfo.processInfo.environment["LOOM_WINDOWLESS_TESTS"] == "1" { XCTAssertNil(application) }
        savedReduceMotion = LoomTabGroup.reduceMotion
        savedLensEnabled = LoomTabGroup.lensEnabled
        savedNow = LoomTabGroup.now
        savedEventTime = LoomTabGroup.eventTime
        LoomTabGroup.reduceMotion = { false }
        LoomTabGroup.lensEnabled = { false }
        LoomTabGroup.now = { 10 }
        LoomTabGroup.eventTime = { 10 }
    }

    override func tearDown() {
        for view in views {
            XCTAssertNil(view.window)
        }
        views.removeAll()
        LoomTabGroup.reduceMotion = savedReduceMotion
        LoomTabGroup.lensEnabled = savedLensEnabled
        LoomTabGroup.now = savedNow
        LoomTabGroup.eventTime = savedEventTime
        XCTAssertTrue(NSApp === application)
        super.tearDown()
    }

    private func document(elastic: Bool? = true, reorder: Bool = false, width: CGFloat = 333, count: Int = 4, selected: Int = 1) throws -> Document {
        try Document(data: LoomCompiler.compile("""
        meta tabGroup = "tabs"
        meta tabGroupState = "group"
        meta structuralAnimation = 0
        \(elastic.map { "meta tabGroupElasticSelection = \($0)" } ?? "")
        state group = ["selected": \(selected), "reorder": \(reorder), "hidden": false]
        state tabs = range(\(count))
        state width = \(width)
        state log = ""
        on tabPreview(index, animated) { log = log + "p" + str(index) + ";" }
        on tabSelect(index, dragged) {
            log = log + "s" + str(index) + (dragged ? "d" : "") + ";"
            group = ["selected": index, "reorder": group.reorder, "hidden": group.hidden]
        }
        on tabRepeat(index) { log = log + "r" + str(index) + ";" }
        on tabReorder(from, to) { log = log + "m" + str(from) + str(to) + ";" }
        func left(i) = floor((4 + (width - 8) * i / max(1, count(tabs))) * 2) / 2
        ZStack(alignment: .topLeading) {
            ZStack(alignment: .topLeading) {
                ZStack(alignment: .topLeading) {
                    for i in range(count(tabs)) key tabs[i] {
                        Rect().background(.text).frame(width: left(i + 1) - left(i), height: 40)
                            .margin(leading: left(i), top: 4).id("tabs.item." + str(tabs[i]))
                            .accessibility(str(tabs[i]), role: "radioButton", value: i == group.selected)
                    }
                }.id("tabs.items").frame(width: width, height: 48).background(.surface)
            }.id("tabs").frame(width: width, height: 48).background(.surface)
                .margin(leading: 20, top: 100).accessibility("Tabs", role: "tabGroup")
        }.frame(width: 560, height: 200)
        """).encoded())
    }

    private func makeView(elastic: Bool? = true, reorder: Bool = false, width: CGFloat = 333, count: Int = 4, selected: Int = 1) throws -> LoomMacPageView {
        let view = openPage(document: try document(elastic: elastic, reorder: reorder, width: width, count: count, selected: selected), frame: CGRect(x: 0, y: 0, width: 560, height: 200))
        views.append(view)
        view.updateNow()
        XCTAssertNil(view.window)
        XCTAssertTrue(NSApp === application)
        XCTAssertEqual(view.isLive, true)
        clock = 1
        show(view)
        return view
    }

    private func show(_ view: LoomMacPageView, at time: TimeInterval? = nil) {
        if let time { clock = time }
        view.updateNow()
        var surface = view.surface
        surface[2] = .double(clock)
        XCTAssertTrue(view.session.render(surface, []))
    }

    private func tabs(_ view: LoomMacPageView, _ ids: [Int] = [0, 1, 2, 3]) -> MountedTabs { MountedTabs(view: view, ids: ids.map { "tabs.item.\($0)" }) }

    private func slots(width: CGFloat = 333, count: Int = 4) -> [CGRect] {
        let edges: [CGFloat]
        switch (width, count) {
        case (280, 3):
            edges = [4, 94.5, 185, 276]
        case (280, 4):
            edges = [4, 72, 140, 208, 276]
        case (333, 3):
            edges = [4, 112, 220.5, 329]
        case (333, 4):
            edges = [4, 85, 166.5, 247.5, 329]
        case (500, 3):
            edges = [4, 168, 332, 496]
        case (500, 4):
            edges = [4, 127, 250, 373, 496]
        default:
            preconditionFailure("Missing expected tab frames for width \(width) and count \(count)")
        }
        return zip(edges, edges.dropFirst()).map { CGRect(x: $0, y: 4, width: $1 - $0, height: 40) }
    }

    private func center(_ index: Int, width: CGFloat = 333, count: Int = 4) -> CGPoint {
        let frame = slots(width: width, count: count)[index]
        return CGPoint(x: frame.midX, y: frame.midY)
    }

    private func send(_ view: LoomMacPageView, _ type: NSEvent.EventType, _ point: CGPoint, at time: TimeInterval) {
        clock = time
        let sent = event(view, type, CGPoint(x: origin.x + point.x, y: origin.y + point.y), at: 0)
        switch type {
        case .leftMouseDown: view.mouseDown(with: sent)
        case .leftMouseDragged: view.mouseDragged(with: sent)
        default: view.mouseUp(with: sent)
        }
        show(view)
    }

    private func cancelAtOnce(_ view: LoomMacPageView) {
        for reduced in [true, false] {
            LoomTabGroup.reduceMotion = { reduced }
            view.updateNow()
            show(view)
        }
    }

    private func chosen(_ view: LoomMacPageView) -> Int? {
        guard case let .record(group)? = view.runtime.value(of: "group"), case let .int(index)? = group["selected"] else { return nil }
        return index
    }

    private func log(_ view: LoomMacPageView) -> String { view.runtime.value(of: "log")?.text ?? "" }

    private func values(_ transform: CATransform3D) -> [Double] { [transform.m11, transform.m22, transform.m41, transform.m42].map { Double($0) } }

    private func assertStretch(_ actual: [Double]?, _ expected: [Double], _ message: String = "", file: StaticString = #filePath, line: UInt = #line) {
        guard let actual, actual.count == 4 else { return XCTFail("no stretch " + message, file: file, line: line) }
        for (shown, wanted) in zip(actual, expected) { XCTAssertEqual(shown, wanted, accuracy: 0.000001, message, file: file, line: line) }
    }

    private func assertSpring(_ shown: MountedTabs, _ spring: LoomGlassPressSpringParameters, _ message: String = "", file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertEqual(shown.spring, [spring.mass, spring.stiffness, spring.damping].map { Double($0) }, message, file: file, line: line)
    }

    private func assertResting(_ view: LoomMacPageView, selected: Int, animated: Bool = false, spring: LoomGlassPressSpringParameters = .liftOff, _ message: String = "", file: StaticString = #filePath, line: UInt = #line) {
        let shown = tabs(view)
        XCTAssertFalse(shown.isHeld, message, file: file, line: line)
        XCTAssertFalse(shown.isPicked, message, file: file, line: line)
        assertStretch(shown.stretchTarget ?? rest, rest, message, file: file, line: line)
        XCTAssertEqual(chosen(view), selected, message, file: file, line: line)
        if animated {
            assertSpring(shown, spring, message, file: file, line: line)
        } else {
            XCTAssertNil(shown.spring, message, file: file, line: line)
            assertStretch(shown.stretch, rest, message, file: file, line: line)
        }
    }

    private func assertSettled(_ view: LoomMacPageView, at index: Int, width: CGFloat = 333, count: Int = 4, _ message: String = "", file: StaticString = #filePath, line: UInt = #line) {
        show(view, at: clock + 3)
        let shown = tabs(view)
        XCTAssertNil(shown.spring, message, file: file, line: line)
        assertStretch(shown.stretch, rest, message, file: file, line: line)
        XCTAssertEqual(shown.marker, slots(width: width, count: count)[index], message, file: file, line: line)
    }

    func testStructuralChangesAndProgrammaticSelectionCancelTracking() throws {
        for change in ["resize", "remove", "replace", "reorder", "hidden", "policy", "selected", "motion", "transparency", "viewHidden", "viewDetached"] {
            let view = try makeView(selected: 2)
            let shown = tabs(view)
            send(view, .leftMouseDown, center(0), at: 1)
            send(view, .leftMouseDragged, CGPoint(x: 200, y: -100), at: 10)
            XCTAssertTrue(shown.isHeld, change)
            XCTAssertNotEqual(shown.stretch, rest, change)
            switch change {
            case "resize": view.runtime.set("width", .int(400))
            case "remove": view.runtime.set("tabs", .list([.int(0), .int(1), .int(2)]))
            case "replace": view.runtime.set("tabs", .list([.int(4), .int(1), .int(2), .int(3)]))
            case "reorder": view.runtime.set("tabs", .list([.int(3), .int(2), .int(1), .int(0)]))
            case "hidden": view.runtime.set("group", .record(["selected": .int(2), "hidden": .bool(true)]))
            case "policy": view.runtime.set("group", .record(["selected": .int(2), "reorder": .bool(true)]))
            case "selected": view.runtime.set("group", .record(["selected": .int(3)]))
            case "motion":
                LoomTabGroup.reduceMotion = { true }
                NSWorkspace.shared.notificationCenter.post(name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil)
            case "transparency":
                NSWorkspace.shared.notificationCenter.post(name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil)
            case "viewHidden": view.viewDidHide()
            case "viewDetached": view.viewDidMoveToWindow()
            default: XCTFail(change)
            }
            view.updateNow()
            show(view)
            XCTAssertFalse(shown.isHeld, change)
            assertStretch(shown.stretchTarget ?? rest, rest, change)
            if change.hasPrefix("view") || change == "transparency" {
                assertSpring(shown, .liftOff, change)
                show(view, at: clock + 3)
            }
            assertStretch(shown.stretch ?? rest, rest, change)
            XCTAssertNil(shown.spring, change)
            XCTAssertEqual(chosen(view), change == "selected" ? 3 : 2, change)
            let reported = log(view)
            send(view, .leftMouseUp, center(0), at: clock)
            XCTAssertEqual(log(view), reported, change)
            XCTAssertFalse(reported.contains("s"), change)
            LoomTabGroup.reduceMotion = { false }
        }
    }

    func testCancellationNeverChangesALayerReusedByAnotherElement() throws {
        let view = try makeView(selected: 2)
        let shown = tabs(view)
        send(view, .leftMouseDown, center(0), at: 1)
        send(view, .leftMouseDragged, CGPoint(x: 200, y: -100), at: 10)
        let lifted = shown.layers.filter { !CATransform3DIsIdentity($0.transform) }
        let oldLayer = try XCTUnwrap(lifted.last?.sublayers?.first)
        let held = shown.frame(oldLayer)
        send(view, .leftMouseUp, CGPoint(x: 200, y: -100), at: 10.01); view.runtime.set("tabs", .list([.int(4), .int(5), .int(6), .int(7)]))
        view.updateNow()
        show(view)
        XCTAssertFalse(shown.isHeld)
        XCTAssertTrue(shown.layers.contains { $0 === oldLayer })
        XCTAssertGreaterThan(abs(shown.frame(oldLayer).minX - held.minX), 40)
        XCTAssertFalse(lifted.contains { $0 === oldLayer.superlayer })
        let unrelated = CATransform3DMakeScale(0.7, 0.8, 1)
        oldLayer.transform = unrelated
        defer { oldLayer.transform = CATransform3DIdentity }
        let position = oldLayer.position, bounds = oldLayer.bounds, opacity = oldLayer.opacity, color = oldLayer.backgroundColor, parent = oldLayer.superlayer
        view.dropPress()
        show(view)
        cancelAtOnce(view)
        assertStretch(values(oldLayer.transform), values(unrelated))
        XCTAssertFalse(oldLayer.isHidden)
        XCTAssertEqual(oldLayer.position, position)
        XCTAssertEqual(oldLayer.bounds, bounds)
        XCTAssertEqual(oldLayer.opacity, opacity)
        XCTAssertEqual(oldLayer.backgroundColor, color)
        XCTAssertTrue(oldLayer.superlayer === parent)
    }

    func testDocumentReplacementDetachesTheOldGestureAndLayers() throws {
        let view = try makeView()
        let shown = tabs(view)
        send(view, .leftMouseDown, center(0), at: 1)
        send(view, .leftMouseDragged, CGPoint(x: 200, y: -100), at: 10)
        XCTAssertTrue(shown.isHeld)
        view.update(context: LoomUIContext(theme: .light, localize: { $0 }), document: try document(elastic: false, selected: 3))
        view.updateNow()
        show(view)
        XCTAssertFalse(shown.isHeld)
        XCTAssertNil(shown.spring)
        assertStretch(shown.stretch ?? rest, rest)
        let reported = log(view)
        send(view, .leftMouseUp, center(0), at: 10)
        XCTAssertEqual(log(view), reported)
        assertResting(view, selected: 1)
        assertSettled(view, at: 1)
    }
}
