import XCTest
import LoomCompiler
@testable import LoomCore
import LoomGeometry

final class LazyRowRecycleTests: XCTestCase {
    private struct Snapshot: Equatable {
        var kind: NodeKind
        var key: Value
        var text: String
        var id: String
        var hidden: Bool
        var background: String
        var binding: Int32?
        var children: [Snapshot]
    }

    private func snapshot(_ e: Element) -> Snapshot {
        Snapshot(kind: e.kind, key: e.key, text: e.style.text, id: e.style.id, hidden: e.style.hidden,
                 background: String(describing: e.style.background), binding: e.style.binding, children: e.children.map(snapshot))
    }

    private func frames(_ e: Element) -> [CGRect] {
        var out = [e.frame]
        for child in e.children { out.append(contentsOf: frames(child)) }
        return out
    }

    private struct Transient: Equatable {
        var kind: NodeKind
        var scrollOffset: CGPoint
        var contentSize: CGSize
        var fitsChoice: Int
        var pagerOffset: CGFloat
        var pagerKeep: Int
        var revealed: String
        var sticksToBottom: Bool
        var awaitsLayout: Bool
        var rendered: Bool
        var children: [Transient]
    }

    private func transient(_ e: Element) -> Transient {
        Transient(kind: e.kind, scrollOffset: e.scrollOffset, contentSize: e.contentSize, fitsChoice: e.fitsChoice,
                  pagerOffset: e.pagerOffset, pagerKeep: e.pagerKeep, revealed: e.revealed ?? "",
                  sticksToBottom: e.sticksToBottom, awaitsLayout: e.awaitsLayout, rendered: e.rendered,
                  children: e.children.map(transient))
    }

    private func first(_ kind: NodeKind, _ root: Element) -> Element? {
        if root.kind == kind { return root }
        for child in root.children {
            if let found = first(kind, child) { return found }
        }
        return nil
    }

    private func paint(_ e: Element) {
        e.rendered = true
        e.renderObject = NSObject()
        e.textLayout = NSObject()
        for child in e.children { paint(child) }
    }

    private func runtime(_ source: String, state: [String: Value] = [:], trust: LoomTrust = .app) throws -> LoomRustSession {
        LoomRustSession(document: try LoomCompiler.compile(source), initialState: state, trust: trust)
    }

    private func realizeWindow(_ rt: LoomRustSession, _ list: Element, _ range: Range<Int>) {
        for i in range { _ = rt.realize(list, row: i) }
        _ = rt.flush()
    }

    private func layout(_ rt: LoomRustSession) {
        let engine = LoomHostLayout(measurer: FixedMeasurer())
        engine.placePage(rt, in: CGSize(width: 320, height: 480), realizedRowsOnly: true)
    }

    private func freshRow(_ source: String, state: [String: Value], row: Int) throws -> (Element, LoomRustSession) {
        let rt = try runtime(source, state: state)
        let list = try list(rt)
        let realized = try XCTUnwrap(rt.realize(list, row: row))
        _ = rt.flush()
        layout(rt)
        return (realized, rt)
    }

    func testReboundRowDoesNotReplayPendingListMove() throws {
        let rt = try runtime("""
        state nested = []
        List {
            for i in range(24) {
                VStack {
                    for item in nested key item.id { Text(item.id) }
                }
            }
        }
        """, state: ["nested": .list(["a", "b", "c"].map { .record(["id": .string($0)]) })])
        let rows = try list(rt)
        _ = try XCTUnwrap(rt.realize(rows, row: 0))
        _ = rt.flush()
        XCTAssertTrue(rt.applyListOps("nested", [.move(key: .string("a"), to: 2, from: 0)]))
        rt.unrealize(rows, row: 0)
        let rebound = try XCTUnwrap(rt.realize(rows, row: 1))
        let nested = first(.forEach, rebound)
        let expected = ["b", "c", "a"]
        XCTAssertEqual(nested?.children.compactMap { self.first(.text, $0)?.style.text }, expected)
        _ = rt.flush()
        XCTAssertEqual(nested?.children.compactMap { self.first(.text, $0)?.style.text }, expected)
    }

    func testFreshNestedLazyListMapsOnlyMovesQueuedAfterRealization() throws {
        let rt = try runtime("""
        state nested = []
        List {
            for i in range(24) {
                ScrollView {
                    List {
                        for item in nested key item.id { Text(item.id) }
                    }
                }
            }
        }
        """, state: ["nested": .list(["a", "b", "c"].map { .record(["id": .string($0)]) })])
        let rows = try list(rt)
        XCTAssertTrue(rt.applyListOps("nested", [.move(key: .string("a"), to: 2, from: 0)]))
        let outer = try XCTUnwrap(rt.realize(rows, row: 0))
        let nested = try XCTUnwrap(first(.forEach, outer))
        XCTAssertTrue(nested.isLazy)
        let firstRow = try XCTUnwrap(rt.realize(nested, row: 0))
        XCTAssertEqual(first(.text, firstRow)?.style.text, "b")

        XCTAssertTrue(rt.applyListOps("nested", [.move(key: .string("c"), to: 0, from: 1)]))
        let secondRow = try XCTUnwrap(rt.realize(nested, row: 1))
        XCTAssertEqual(first(.text, secondRow)?.style.text, "c")
        _ = rt.flush()
        let visibleFirst = try XCTUnwrap(nested.lazyRows?[0] ?? nil)
        let visibleSecond = try XCTUnwrap(nested.lazyRows?[1] ?? nil)
        XCTAssertEqual(first(.text, visibleFirst)?.style.text, "c")
        XCTAssertEqual(first(.text, visibleSecond)?.style.text, "b")
    }

    func testLeaseRequiresTheOriginalTrustedLazyList() throws {
        let source = """
        state rows = []
        ScrollView { List { for row in rows key row.k { Text(row.k).frame(height: row.h) } } }
        """
        let trusted = try runtime(source)
        let owned = try list(trusted)
        let other = try runtime(source)
        let foreign = try list(other)
        let untrusted = try runtime(source, trust: .untrusted)
        var admitted = 0
        let prepare: (LoomLazyRowLifetime, Value) -> Void = { _, _ in admitted += 1 }
        XCTAssertFalse(untrusted.bindLazyRowResources(to: try list(untrusted), prepare: prepare, retire: { _ in }))
        XCTAssertFalse(untrusted.bindLazyRowResources(to: owned, prepare: prepare, retire: { _ in }))
        XCTAssertFalse(trusted.bindLazyRowResources(to: foreign, prepare: prepare, retire: { _ in }))
        XCTAssertTrue(trusted.bindLazyRowResources(to: owned, prepare: prepare, retire: { _ in }))
        XCTAssertFalse(trusted.bindLazyRowResources(to: owned, prepare: prepare, retire: { _ in }))
        trusted.lazyAllowed = false
        trusted.set("rows", .list((0..<6).map { .record(["k": .string("r\($0)"), "h": .int(40), "rev": .int(1)]) }))
        _ = trusted.flush()
        XCTAssertEqual(admitted, 0)
    }

    func testAnImmediateRebindRetiresOnlyTheFormerLease() throws {
        for (count, next) in [(12, 0), (100, 99)] {
            let rt = try runtime("List { for i in range(\(count)) key i { Text(str(i)).frame(height: 40) } }")
            let rows = try list(rt)
            var made: [LoomLazyRowLifetime] = []
            var ended: [LoomLazyRowLifetime] = []
            XCTAssertTrue(rt.bindLazyRowResources(to: rows, prepare: { [weak rt, weak rows] life, _ in
                guard let rt, let rows else { return }
                made.append(life)
                XCTAssertNil(rt.realize(rows, row: 0))
                XCTAssertNil(rt.realize(rows, row: 1))
            }, retire: { ended.append($0) }))
            let original = try XCTUnwrap(rt.realize(rows, row: 0))
            _ = rt.flush()
            let first = try XCTUnwrap(made.first)
            rt.unrealize(rows, row: 0)
            XCTAssertTrue(ended.isEmpty)
            XCTAssertTrue(rt.realize(rows, row: next) === original)
            XCTAssertEqual(made.count, 2)
            XCTAssertNotEqual(first, made.last)
            _ = rt.flush()
            rt.finishLazyRowRemovals()
            XCTAssertEqual(ended, [first])
        }
    }

    func testReboundRowReadsStateFlushedByResourceRetirement() throws {
        let rt = try runtime("""
        state draft = "old"
        List {
            for i in range(24) key i {
                TextField("Message", text: $draft)
            }
        }
        """)
        let rows = try list(rt)
        XCTAssertTrue(rt.bindLazyRowResources(to: rows, prepare: { _, _ in }, retire: { [weak rt] _ in
            rt?.set("draft", .string("new"))
            _ = rt?.flush()
        }))
        _ = try XCTUnwrap(rt.realize(rows, row: 0))
        _ = rt.flush()

        rt.unrealize(rows, row: 0)
        let rebound = try XCTUnwrap(rt.realize(rows, row: 1))
        XCTAssertEqual(first(.textField, rebound)?.style.text, "old")
        XCTAssertTrue(rt.hasPendingLazyRowRemovals)
        rt.finishLazyRowRemovals()
        XCTAssertFalse(rt.hasPendingLazyRowRemovals)
        XCTAssertEqual(first(.textField, rebound)?.style.text, "new")
    }

    func testReboundRowSurvivesUnrelatedStateFlushedByResourceRetirement() throws {
        let rt = try runtime("""
        state draft = "old"
        state unrelated = false
        List {
            for i in range(24) key i {
                TextField("Message", text: $draft)
            }
        }
        """)
        let rows = try list(rt)
        XCTAssertTrue(rt.bindLazyRowResources(to: rows, prepare: { _, _ in }, retire: { [weak rt] _ in
            rt?.set("unrelated", .bool(true))
            _ = rt?.flush()
        }))
        let original = try XCTUnwrap(rt.realize(rows, row: 0))
        _ = rt.flush()

        rt.unrealize(rows, row: 0)
        let rebound = try XCTUnwrap(rt.realize(rows, row: 1))
        XCTAssertEqual(rt.value(of: "unrelated"), .bool(false))
        rt.finishLazyRowRemovals()
        XCTAssertEqual(rt.value(of: "unrelated"), .bool(true))
        XCTAssertNil(original.parent)
        XCTAssertEqual(rt.rowKey(of: rebound), .int(1))
        XCTAssertTrue(rows.lazyRows?[1] === rebound)
        XCTAssertEqual(first(.textField, rebound)?.style.text, "old")
    }

    func testFlingKeepsElementCountStableAndLayoutAgrees() throws {
        let source = """
        state items = []
        ScrollView {
            LazyGrid(columns: 4, spacing: 3) {
                for p in items key p.id { Rect().id(str(p.id)).frame(width: "100%").aspect(1) }
            }
        }
        """
        let items = (0..<400).map { Value.record(["id": .int($0)]) }
        let recycled = try runtime(source, state: ["items": .list(items)])
        let recycledList = try list(recycled)
        realizeWindow(recycled, recycledList, 0..<24)
        layout(recycled)
        let created = recycled.stats.elements
        for step in 0..<30 {
            for i in step..<(step + 4) { recycled.unrealize(recycledList, row: i) }
            realizeWindow(recycled, recycledList, (24 + step)..<(28 + step))
            layout(recycled)
        }
        XCTAssertEqual(recycled.stats.elements, created)
        let fresh = try runtime(source, state: ["items": .list(items)])
        let freshList = try list(fresh)
        realizeWindow(fresh, freshList, 34..<54)
        layout(fresh)
        layout(recycled)
        for i in 34..<54 {
            let a = try XCTUnwrap(recycledList.lazyRows?[i] ?? nil)
            let b = try XCTUnwrap(freshList.lazyRows?[i] ?? nil)
            XCTAssertEqual(snapshot(a), snapshot(b), "row \(i)")
            XCTAssertEqual(a.children.first?.frame.size, b.children.first?.frame.size)
            XCTAssertEqual(a.children.first?.style.id, "\(i)")
        }
    }

    func testReleaseTileFlingRealizationCost() throws {
        let source = """
        state items = []
        state picked = []
        ScrollView {
            LazyGrid(columns: 10, spacing: 2) {
                for it in items key it.id {
                    if it.header { Text(it.title).font(size: 14, weight: "semibold").padding(h: 12, v: 8).fillWidth() }
                    else {
                        ZStack(alignment: .bottomTrailing) {
                            ZStack {
                                Rect().fill(hsl(it.hue, 34, 76)).fillWidth().fillHeight()
                                Image(it.photo).fillWidth().fillHeight()
                            }
                            if it.video { Text(it.duration).font(size: 11, weight: "medium") }
                            if contains(picked, it.id) { Rect().fill("#00000040").fillWidth().fillHeight() }
                        }.frame(width: "100%").aspect(1)
                    }
                }
            }
        }
        """
        var items: [Value] = []
        for id in 1...4_000 {
            if id % 90 == 1 {
                items.append(.record(["id": .int(1_000_000 + id), "header": .bool(true), "title": .string("Day \(id)"), "photo": .string(""), "hue": .int(0), "video": .bool(false), "duration": .string("")]))
            }
            items.append(.record(["id": .int(id), "header": .bool(false), "title": .string(""), "photo": .string("photo:\(id % 400)"), "hue": .int(id % 360), "video": .bool(id % 4 == 0), "duration": .string("0:\(10 + id % 49)")]))
        }
        let rt = try runtime(source, state: ["items": .list(items), "picked": .list([])])
        let grid = try list(rt)
        realizeWindow(rt, grid, 0..<120)
        layout(rt)
        let created = rt.stats.elements
        var top = 0
        let start = DispatchTime.now()
        for _ in 0..<80 {
            for i in top..<(top + 10) { rt.unrealize(grid, row: i) }
            top += 10
            realizeWindow(rt, grid, (top + 110)..<(top + 120))
            layout(rt)
        }
        let ms = Double(DispatchTime.now().uptimeNanoseconds - start.uptimeNanoseconds) / 1e6
        print(String(format: "tile-fling recycle steps=80 ms=%.2f newElements=%d live=%d", ms, rt.stats.elements - created, rt.liveElements))
        XCTAssertLessThan(rt.stats.elements - created, 400)
        XCTAssertEqual(grid.children.count, 120)
        let sample = try XCTUnwrap(grid.lazyRows?[top + 115] ?? nil)
        XCTAssertEqual(sample.locals.last, .int(top + 115))
    }

    func testReboundRowResetsInnerScrollAndTransientState() throws {
        let source = """
        state items = []
        ScrollView { List { for it in items key it.id {
            VStack { ScrollView(.horizontal) { Rect().frame(width: 900, height: 20) } }
        } } }
        """
        let items = (0..<20).map { Value.record(["id": .int($0)]) }
        let rt = try runtime(source, state: ["items": .list(items)])
        let rows = try list(rt)
        realizeWindow(rt, rows, 0..<4)
        layout(rt)
        let firstRow = try XCTUnwrap(rows.lazyRows?[0] ?? nil)
        let inner = try XCTUnwrap(first(.hscroll, firstRow))
        inner.scrollOffset.x = 300
        inner.fitsChoice = 2
        inner.pagerOffset = 40
        inner.pagerKeep = 1
        inner.revealed = "keep"
        inner.elasticOffsets = true
        paint(firstRow)
        XCTAssertEqual(inner.scrollOffset.x, 300)
        for i in 0..<4 { rt.unrealize(rows, row: i) }
        realizeWindow(rt, rows, 10..<14)
        layout(rt)
        let recycled = try XCTUnwrap(rows.lazyRows?[10] ?? nil)
        let recycledInner = try XCTUnwrap(first(.hscroll, recycled))
        let (fresh, _) = try freshRow(source, state: ["items": .list(items)], row: 10)
        let freshInner = try XCTUnwrap(first(.hscroll, fresh))
        XCTAssertEqual(recycledInner.scrollOffset.x, 0)
        XCTAssertEqual(freshInner.scrollOffset.x, 0)
        XCTAssertEqual(recycledInner.scrollOffset, freshInner.scrollOffset)
        XCTAssertEqual(transient(recycled), transient(fresh))
        XCTAssertEqual(snapshot(recycled), snapshot(fresh))
        XCTAssertNil(recycledInner.textLayout)
        XCTAssertFalse(recycledInner.rendered)
        XCTAssertEqual(recycledInner.fitsChoice, 0)
        XCTAssertEqual(recycledInner.pagerOffset, 0)
        XCTAssertEqual(recycledInner.pagerKeep, -1)
        XCTAssertNil(recycledInner.revealed)
        XCTAssertFalse(recycledInner.elasticOffsets)
    }

    func testReboundRowMatchesFreshNestedPagerFitsAndLazyStrip() throws {
        let source = """
        state items = []
        state page = 1
        ScrollView {
            List {
                for it in items key it.id {
                    VStack {
                        ScrollView(.horizontal) { Rect().frame(width: 900, height: 20) }
                        Pager(selection: $page) {
                            Text("a")
                            Text("b")
                            Text("c")
                        }.frame(height: 20)
                        ViewThatFits {
                            Text(it.name)
                            Text("fallback")
                        }
                        ScrollView(.horizontal) {
                            List(.horizontal, spacing: 0) {
                                for n in range(8) key n { Text("\\(it.id)-\\(n)").frame(width: 40, height: 16) }
                            }
                        }.frame(height: 16)
                    }
                }
            }
        }
        """
        let items = (0..<16).map { Value.record(["id": .int($0), "name": .string("n\($0)")]) }
        let rt = try runtime(source, state: ["items": .list(items), "page": .int(1)])
        let rows = try list(rt)
        realizeWindow(rt, rows, 0..<3)
        layout(rt)
        let row = try XCTUnwrap(rows.lazyRows?[0] ?? nil)
        row.forEachDescendant { element in
            if element.kind.isScroll {
                element.scrollOffset.x = 300
                element.pagerOffset = 24
                element.pagerKeep = 2
            }
            if element.kind == .fits { element.fitsChoice = 1 }
        }
        paint(row)
        for i in 0..<3 { rt.unrealize(rows, row: i) }
        realizeWindow(rt, rows, 8..<11)
        layout(rt)
        for i in 8..<11 {
            let recycled = try XCTUnwrap(rows.lazyRows?[i] ?? nil)
            let (fresh, _) = try freshRow(source, state: ["items": .list(items), "page": .int(1)], row: i)
            XCTAssertEqual(transient(recycled), transient(fresh), "row \(i)")
            XCTAssertEqual(snapshot(recycled), snapshot(fresh), "row \(i)")
            XCTAssertEqual(try XCTUnwrap(first(.hscroll, recycled)).scrollOffset.x, 0, "row \(i)")
        }
    }

    func testParkedPoolHoldsOneRealizedWindowOfRows() throws {
        let source = """
        state items = []
        ScrollView {
            List {
                for it in items key it.id { Text(it.name) }
            }
        }
        """
        let items = (0..<400).map { Value.record(["id": .int($0), "name": .string("n\($0)")]) }
        let rt = try runtime(source, state: ["items": .list(items)])
        let rows = try list(rt)
        realizeWindow(rt, rows, 0..<200)
        layout(rt)
        let created = rt.stats.elements
        for i in 0..<200 { rt.unrealize(rows, row: i) }
        realizeWindow(rt, rows, 200..<400)
        layout(rt)
        XCTAssertEqual(rt.stats.elements, created)
        XCTAssertEqual(rows.children.count, 200)
        let recycled = try XCTUnwrap(rows.lazyRows?[200] ?? nil)
        let (fresh, _) = try freshRow(source, state: ["items": .list(items)], row: 200)
        XCTAssertEqual(snapshot(recycled), snapshot(fresh))
        XCTAssertEqual(transient(recycled), transient(fresh))
    }

    func testUnrealizingAnOuterRowAlsoRetiresItsNestedGrid() throws {
        let rt = try runtime("""
        ScrollView {
            List {
                for i in range(2) {
                    LazyGrid(columns: 1, cellHeight: 20) {
                        for j in range(4) { Text(str(j)) }
                    }
                }
            }
        }
        """)
        let outer = try list(rt)
        rt.realize(outer, row: 0)
        let grid = try XCTUnwrap(rt.lazyForEaches.first { $0 !== outer })
        XCTAssertNotNil(rt.realize(grid, row: 0))
        _ = rt.flush()
        rt.unrealize(outer, row: 0)
        let remaining = rt.liveElements
        rt.unrealize(grid, row: 0)
        XCTAssertEqual(rt.liveElements, remaining)
        XCTAssertNil(rt.realize(grid, row: 1))
        let next = try XCTUnwrap(rt.realize(outer, row: 1))
        XCTAssertFalse(rt.lazyForEaches.contains { $0 === grid })
        XCTAssertEqual(grid.children.count, 1)
        let attached = try XCTUnwrap(first(.forEach, next))
        XCTAssertTrue(rt.lazyForEaches.contains { $0 === attached })
        XCTAssertNotNil(rt.realize(attached, row: 0))
        XCTAssertEqual(attached.children.count, 1)
        rt.unrealize(attached, row: 0)
        XCTAssertTrue(attached.children.isEmpty)
        XCTAssertNotNil(rt.realize(attached, row: 1))
    }

    func testSameFrameRecycleKeepsRenderObjectUntilRendererDetaches() throws {
        let source = """
        state items = []
        ScrollView { List { for it in items key it.id { Text(it.name) } } }
        """
        let items = (0..<8).map { Value.record(["id": .int($0), "name": .string("n\($0)")]) }
        let rt = try runtime(source, state: ["items": .list(items)])
        let rows = try list(rt)
        let first = try XCTUnwrap(rt.realize(rows, row: 0))
        _ = rt.flush()
        paint(first)
        let held = try XCTUnwrap(first.renderObject)
        rt.unrealize(rows, row: 0)
        let rebound = try XCTUnwrap(rt.realize(rows, row: 4))
        _ = rt.flush()
        XCTAssertNil(first.parent)
        XCTAssertTrue(first.renderObject === held)
        XCTAssertEqual(rt.rowKey(of: rebound), .int(4))
        XCTAssertNil(rebound.renderObject)
        rt.unrealize(rows, row: 4)
        _ = rt.flush()
        XCTAssertTrue(first.renderObject === held)
        first.renderObject = nil
        first.rendered = false
        let later = try XCTUnwrap(rt.realize(rows, row: 6))
        _ = rt.flush()
        XCTAssertEqual(rt.rowKey(of: later), .int(6))
        XCTAssertNil(later.renderObject)
    }

    func testCachedRowStructureMatchesConditionalBranchesAndPreservesLiveCount() throws {
        let source = """
        state items = []
        ScrollView {
            List {
                for it in items key it.id {
                    if it.header {
                        Text(it.title).section().sticky()
                    } else {
                        HStack {
                            Text(it.title)
                            if it.badge { Text("!") }
                        }
                    }
                }
            }
        }
        """
        let items = (0..<12).map { i in
            Value.record([
                "id": .int(i),
                "header": .bool(i % 4 == 0),
                "badge": .bool(i % 2 == 1),
                "title": .string("row-\(i)"),
            ])
        }
        let rt = try runtime(source, state: ["items": .list(items)])
        let rows = try list(rt)
        let header0 = try XCTUnwrap(rt.realize(rows, row: 0))
        let plain2 = try XCTUnwrap(rt.realize(rows, row: 2))
        let badged1 = try XCTUnwrap(rt.realize(rows, row: 1))
        _ = rt.flush()
        let liveBefore = rt.liveElements
        rt.unrealize(rows, row: 0)
        rt.unrealize(rows, row: 1)
        rt.unrealize(rows, row: 2)
        let header4 = try XCTUnwrap(rt.realize(rows, row: 4))
        let badged5 = try XCTUnwrap(rt.realize(rows, row: 5))
        let plain6 = try XCTUnwrap(rt.realize(rows, row: 6))
        _ = rt.flush()
        func structure(_ element: Element) -> [NodeKind] { [element.kind] + element.children.flatMap(structure) }
        XCTAssertEqual(structure(header4), structure(header0))
        XCTAssertEqual(structure(badged5), structure(badged1))
        XCTAssertEqual(structure(plain6), structure(plain2))
        XCTAssertEqual(texts(header4), ["row-4"])
        XCTAssertEqual(texts(badged5), ["row-5", "!"])
        XCTAssertEqual(texts(plain6), ["row-6"])
        XCTAssertEqual(rt.liveElements, liveBefore)
    }
}
