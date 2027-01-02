import AppKit
import XCTest
@testable import LoomCompiler
@testable import LoomCore
@testable import LoomUI

final class TooltipTests: LoomUITestCase {
    private func makeView(_ source: String, rows: Int = 40) throws -> LoomMacPageView {
        try makeView(document: try Document(data: LoomCompiler.compile(source).encoded()), rows: rows)
    }

    private func makeView(document: Document, rows: Int = 40) throws -> LoomMacPageView {
        let view = openPage(document: document, frame: NSRect(x: 0, y: 0, width: 300, height: 400))
        keepWindow(view, frame: NSRect(x: 0, y: 0, width: 300, height: 400), deferred: true)
        view.runtime.set("rows", .list((1...rows).map { .int($0) }))
        view.updateNow()
        CATransaction.flush()
        return view
    }

    private static var stack: String { get throws { try fixture("tooltip-stack") } }

    private static var list: String { get throws { try fixture("tooltip-list") } }

    private func region(_ view: LoomMacPageView, _ text: String) -> CGRect? {
        (view.tooltips?.regions ?? []).first { $0.text == text }?.rect
    }

    func testDocumentsWithoutTooltipsRegisterNothing() throws {
        let view = try makeView("state rows = []\nVStack { for r in rows key r { Text(\"\\(r)\") } }")
        XCTAssertFalse(view.tooltips != nil)
        XCTAssertTrue((view.tooltips?.regions ?? []).isEmpty)
    }

    func testViewsOfOneDocumentKnowItsTooltips() throws {
        let plain = try LoomCompiler.compile("state rows = []\nVStack { for r in rows key r { Text(\"\\(r)\") } }")
        for _ in 0..<3 {
            let view = openPage(document: plain, frame: NSRect(x: 0, y: 0, width: 300, height: 400))
            XCTAssertFalse(view.tooltips != nil)
        }

        let helped = try LoomCompiler.compile(Self.stack)
        let views = try (0..<2).map { _ in try makeView(document: helped) }
        for view in views {
            XCTAssertTrue(view.tooltips != nil)
            XCTAssertEqual(region(view, "row 3"), CGRect(x: 0, y: 100, width: 300, height: 50))
            XCTAssertEqual((view.tooltips?.regions ?? []).count, 8)
        }
    }

    func testANewOrEditedDocumentFindsItsOwnTooltipNodes() throws {
        let context = LoomUIContext(theme: .light, localize: { $0 })
        let plain = try LoomCompiler.compile("Text(\"plain\")")
        let helped = try LoomCompiler.compile("Text(\"new\").tooltip(\"new help\")")
        let view = try makeView(document: plain)
        XCTAssertFalse(view.tooltips != nil)

        view.update(context: context, document: helped)
        view.updateNow()
        XCTAssertTrue(view.tooltips != nil)
        XCTAssertNotNil(region(view, "new help"))

        view.update(context: context, document: plain)
        view.updateNow()
        XCTAssertFalse(view.tooltips != nil)
        XCTAssertTrue((view.tooltips?.regions ?? []).isEmpty)

        XCTAssertTrue(helped.uses(.tooltip))
        XCTAssertFalse(plain.uses(.tooltip))
    }

    func testReplacingDocumentRefreshesTooltipRegions() throws {
        let view = try makeView(Self.stack)
        let context = LoomUIContext(theme: .light, localize: { $0 })
        XCTAssertNotNil(region(view, "row 1"))

        view.update(context: context, document: try LoomCompiler.compile("Text(\"plain\")"))
        view.updateNow()
        XCTAssertFalse(view.tooltips != nil)
        XCTAssertTrue((view.tooltips?.regions ?? []).isEmpty)

        view.update(context: context, document: try LoomCompiler.compile("Text(\"new\").tooltip(\"new help\")"))
        view.updateNow()
        XCTAssertTrue(view.tooltips != nil)
        XCTAssertNotNil(region(view, "new help"))
    }

    func testOwnerAnswersWithTheRegionText() throws {
        let view = try makeView(Self.stack)
        let tag = try XCTUnwrap(view.tooltips!.tags.first)
        let owner = try XCTUnwrap(view.tooltips!.owners[tag])
        XCTAssertEqual(owner.description, "row 1")
        let tags = view.tooltips!.tags
        view.runtime.set("rows", .list((1...40).map { .int($0 == 1 ? 99 : $0) }))
        view.updateNow()
        XCTAssertEqual(view.tooltips!.tags.count, 8)
        XCTAssertTrue((view.tooltips?.regions ?? []).contains { $0.text == "row 99" })
        XCTAssertEqual(view.tooltips!.tags, tags)
        XCTAssertTrue(view.tooltips!.owners[tag] === owner)
        XCTAssertEqual(owner.description, "row 99")
    }

    func testWheelScrollRegistersTooltipsOnceItSettles() throws {
        let view = try makeView(Self.list)
        let scroll = try XCTUnwrap(view.firstScroll())
        let tags = view.tooltips!.tags
        view.scrollWheel(with: wheel(dy: -20), at: CGPoint(x: 100, y: 100))
        XCTAssertEqual(scroll.scrollOffset.y, 20)
        view.runtime.set("hide", .int(3))
        view.updateNow()
        XCTAssertEqual(view.tooltips!.tags, tags)
        awaitMain(after: 0.4)
        XCTAssertEqual(region(view, "row 2")?.minY, 30)
        XCTAssertNil(region(view, "row 3"))
        XCTAssertEqual(region(view, "row 9")?.minY, 330)
        view.runtime.set("hide", .int(2))
        view.updateNow()
        XCTAssertNil(region(view, "row 2"))
        XCTAssertEqual(region(view, "row 3")?.minY, 30)
    }
}
