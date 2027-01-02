import AppKit
import XCTest
@testable import LoomCompiler
@testable import LoomCore
@testable import LoomUI

final class ListOpsTests: XCTestCase {
    private struct SimpleRNG {
        var state: UInt64
        mutating func next() -> UInt64 {
            state = state &* 6364136223846793005 &+ 1442695040888963407
            return state
        }
        mutating func int(_ bound: Int) -> Int {
            guard bound > 0 else { return 0 }
            return Int(next() % UInt64(bound))
        }
        mutating func bool(_ percent: Int = 50) -> Bool {
            int(100) < percent
        }
    }

    private struct Item: Equatable {
        let id: Int
        var sortKey: Int
        var title: String
        var badge: String
        var height: Double
        var sticky: Bool

        var value: Value {
            .record([
                "id": .string("k\(id)"),
                "title": .string(title),
                "badge": .string(badge),
                "height": .double(height),
                "sticky": .bool(sticky),
                "next": .string(""),
            ])
        }
    }

    private func snapshot(_ e: Element) -> String {
        var out = "\(e.kind):\(e.style.id):\(e.style.text):\(Int(round(e.frame.minX))),\(Int(round(e.frame.minY))),\(Int(round(e.frame.width))),\(Int(round(e.frame.height)))"
        if e.isLazy {
            let ordered = (e.lazyRows ?? []).enumerated().compactMap { i, r in r.map { (i, $0) } }
            out += "[lazy:\(e.rowCount):\(Int(round(e.totalHeight)))|" + ordered.map { "\($0.0)=\(snapshot($0.1))" }.joined(separator: ";") + "]"
        } else if !e.children.isEmpty {
            out += "(" + e.children.map(snapshot).joined(separator: ",") + ")"
        }
        return out
    }

    private func first(_ kind: NodeKind, in root: Element) -> Element? {
        if root.kind == kind { return root }
        for child in root.children {
            if let match = first(kind, in: child) { return match }
        }
        return nil
    }

    private func makeView(_ source: String, initial: [String: Value], width: CGFloat = 400, height: CGFloat = 600, trust: LoomTrust = .untrusted) throws -> LoomMacPageView {
        let doc = try LoomCompiler.compile(source)
        let view = openPage(document: doc, initialState: initial, trust: trust)
        view.frame = NSRect(x: 0, y: 0, width: width, height: height)
        view.updateNow()
        return view
    }

    func testScrollBetweenOpsAndFlushRealizesConsistentRows() throws {
        let src = try Self.fixture("list-ops-realize")
        func rec(_ i: Int) -> Value { .record(["id": .string("r\(i)"), "title": .string("t\(i)")]) }
        var current = (0..<300).map { $0 }
        let opsView = try makeView(src, initial: ["rows": .list(current.map(rec))])
        let fullView = try makeView(src, initial: ["rows": .list(current.map(rec))])
        var rng = SimpleRNG(state: 0x5EED)
        for step in 0..<40 {
            var next = current
            var ops: [LoomListOp] = []
            for _ in 0..<3 {
                let at = rng.int(min(40, next.count))
                ops.append(.remove(key: .string("r\(next.remove(at: at))"), at: at))
            }
            let at = rng.int(20)
            next.insert(1000 + step, at: at)
            ops.append(.insert(at: at, record: rec(1000 + step)))
            let from = rng.int(next.count)
            let moved = next.remove(at: from)
            next.insert(moved, at: 0)
            ops.append(.move(key: .string("r\(moved)"), to: 0, from: from))
            XCTAssertTrue(opsView.runtime.applyListOps("rows", ops))
            fullView.runtime.set("rows", .list(next.map(rec)))
            let fe1 = try XCTUnwrap(first(.forEach, in: opsView.tree))
            let fe2 = try XCTUnwrap(first(.forEach, in: fullView.tree))
            let unrealized = (fe1.lazyRows ?? []).enumerated().filter { $0.element == nil && $0.offset < 80 }.map(\.offset)
            for i in unrealized.prefix(4) {
                let row = opsView.runtime.realize(fe1, row: i)
                _ = fullView.runtime.realize(fe2, row: i)
                if let row { XCTAssertEqual(opsView.runtime.rowKey(of: row), .string("r\(current[i])"), "step \(step) realized \(i) before the flush") }
            }
            let s1 = try XCTUnwrap(first(.scroll, in: opsView.tree))
            let s2 = try XCTUnwrap(first(.scroll, in: fullView.tree))
            let dy = CGFloat(rng.int(900) - 300)
            opsView.scroll(s1, by: dy)
            fullView.scroll(s2, by: dy)
            opsView.updateNow()
            fullView.updateNow()
            let fe = try XCTUnwrap(first(.forEach, in: opsView.tree))
            for (i, row) in (fe.lazyRows ?? []).enumerated() {
                guard let row else { continue }
                XCTAssertEqual(opsView.runtime.rowKey(of: row), .string("r\(next[i])"), "step \(step) row \(i)")
            }
            XCTAssertEqual(snapshot(opsView.tree), snapshot(fullView.tree), "step \(step) tree mismatch")
            current = next
        }
    }

    func testDefaultListOpsEnabled() {
        if ProcessInfo.processInfo.environment["TG_LOOM_LIST_OPS"] != "0" {
            XCTAssertTrue(LoomListOps.enabled)
        }
    }

    private func runOffMain(_ queue: DispatchQueue, _ body: @escaping () -> Void) {
        let done = DispatchSemaphore(value: 0)
        var onMain = true
        queue.async {
            onMain = Thread.isMainThread
            body()
            done.signal()
        }
        done.wait()
        XCTAssertFalse(onMain)
    }

    private func drainMain(after queue: DispatchQueue) {
        queue.sync {}
        awaitMain()
    }

    private func deliverSymmetric(on queue: DispatchQueue, ops: @escaping () -> Void, full: @escaping () -> Void) {
        runOffMain(queue) { ops() }
        DispatchQueue.main.async { full() }
        awaitMain()
    }

    private func forceListOps() {
        let saved = LoomListOps.enabled
        addTeardownBlock { LoomListOps.enabled = saved }
        LoomListOps.enabled = true
    }

    func testGenericOffMainPropertyDirectAndAnchoredLists() throws {
        forceListOps()

        let bgQueue = DispatchQueue(label: "loom.test.offmain.direct")
        for (anchor, spacing) in [("", 0), ("", 4), ("bottom", 0)] {
            let anchorMod = anchor.isEmpty ? "" : ".anchor(.bottom)"
            let src = try Self.fixture("list-ops-off-main-anchored").replacingOccurrences(of: "__anchorMod__", with: String(describing: anchorMod)).replacingOccurrences(of: "__spacing__", with: String(describing: spacing))
            let decl = LoomLibrary(name: "testOffMain", summary: "", functions: [
                LoomFunction("items", kind: .source, summary: ""),
            ])
            let doc = try LoomCompiler.compile(src, libraries: LoomLibraries([decl]))

            var opsEmit: ((Value) -> Void)?
            var fullEmit: ((Value) -> Void)?
            let opsLibs = LoomLibraries([decl])
            opsLibs.implementSource("testOffMain.items") { _, _, update in
                opsEmit = update
                return { opsEmit = nil }
            }
            let fullLibs = LoomLibraries([decl])
            fullLibs.implementSource("testOffMain.items") { _, _, update in
                fullEmit = update
                return { fullEmit = nil }
            }

            var opsCtx = LoomUIContext(theme: .light, localize: { $0 })
            opsCtx.libraries = opsLibs
            var fullCtx = LoomUIContext(theme: .light, localize: { $0 })
            fullCtx.libraries = fullLibs
            let opsView = openPage(document: doc, context: opsCtx, frame: NSRect(x: 0, y: 0, width: 400, height: 600), startsSources: true)
            let fullView = openPage(document: doc, context: fullCtx, frame: NSRect(x: 0, y: 0, width: 400, height: 600), startsSources: true)
            opsView.updateNow()
            fullView.updateNow()

            var rng = SimpleRNG(state: 0xBEEF0001 ^ UInt64(spacing * 31 + anchor.count * 7))
            var nextId = 1
            func makeItem() -> Item {
                let id = nextId
                nextId += 1
                return Item(id: id, sortKey: rng.int(1000), title: "R\(id)", badge: rng.bool(40) ? "\(rng.int(30))" : "", height: Double([34, 44, 62, 84][rng.int(4)]), sticky: anchor.isEmpty && rng.bool(10))
            }
            var current = (0..<60).map { _ in makeItem() }
            let seedVal = Value.list(current.map(\.value))
            deliverSymmetric(on: bgQueue, ops: { opsEmit?(seedVal) }, full: { fullEmit?(seedVal) })
            opsView.updateNow()
            fullView.updateNow()

            for step in 0..<140 {
                if rng.bool(35), let s1 = first(.scroll, in: opsView.tree), let s2 = first(.scroll, in: fullView.tree) {
                    let dy = CGFloat(rng.int(500) - 220)
                    opsView.scroll(s1, by: dy)
                    fullView.scroll(s2, by: dy)
                    opsView.updateNow()
                    fullView.updateNow()
                }
                var next = current
                var overrideValue: Value? = nil
                let kind = rng.int(10)
                switch kind {
                case 0:
                    next.insert(makeItem(), at: rng.int(next.count + 1))
                case 1 where !next.isEmpty:
                    next.remove(at: rng.int(next.count))
                case 2 where !next.isEmpty:
                    let i = rng.int(next.count)
                    next[i].badge = rng.bool(50) ? "\(rng.int(99))" : ""
                    if rng.bool(35) { next[i].height = Double([36, 52, 90][rng.int(3)]) }
                    if anchor.isEmpty && rng.bool(25) { next[i].sticky.toggle() }
                case 3 where next.count > 2:
                    let a = rng.int(next.count)
                    let b = rng.int(next.count)
                    var moved = next.remove(at: a)
                    moved.title = "M\(step)"
                    next.insert(moved, at: b)
                case 4:
                    let k = min(4, next.count)
                    for _ in 0..<k where !next.isEmpty { next.remove(at: rng.int(next.count)) }
                    for _ in 0..<3 { next.insert(makeItem(), at: rng.int(next.count + 1)) }
                case 5:
                    break
                case 6 where next.count > 4:
                    next = (0..<max(8, next.count)).map { _ in makeItem() }
                case 7:
                    if next.isEmpty {
                        next = (0..<25).map { _ in makeItem() }
                    } else {
                        next.removeAll()
                    }
                case 8 where !next.isEmpty:
                    var vals = next.map(\.value)
                    let idx = rng.int(vals.count)
                    if case var .record(rec) = vals[idx] {
                        rec["extraShapeField"] = .int(step)
                        vals[idx] = .record(rec)
                    }
                    overrideValue = .list(vals)
                default:
                    if next.count >= 2 {
                        var vals = next.map(\.value)
                        vals[0] = vals[1]
                        overrideValue = .list(vals)
                    }
                }

                let published = overrideValue ?? .list(next.map(\.value))
                deliverSymmetric(on: bgQueue, ops: { opsEmit?(published) }, full: { fullEmit?(published) })
                if rng.bool(20), let s1 = first(.scroll, in: opsView.tree), let s2 = first(.scroll, in: fullView.tree) {
                    let dy = CGFloat(rng.int(400) - 200)
                    opsView.scroll(s1, by: dy)
                    fullView.scroll(s2, by: dy)
                }
                opsView.updateNow()
                fullView.updateNow()
                XCTAssertTrue(adoptPlacedRows(opsView)); XCTAssertTrue(adoptPlacedRows(fullView))
                XCTAssertEqual(opsView.runtime.value(of: "items"), fullView.runtime.value(of: "items"), "anchor=\(anchor) spacing=\(spacing) step=\(step) value mismatch")
                let fe1 = try XCTUnwrap(first(.forEach, in: opsView.tree))
                let fe2 = try XCTUnwrap(first(.forEach, in: fullView.tree))
                let sc1 = try XCTUnwrap(first(.scroll, in: opsView.tree))
                let sc2 = try XCTUnwrap(first(.scroll, in: fullView.tree))
                XCTAssertEqual(fe1.rowCount, fe2.rowCount, "anchor=\(anchor) step=\(step) rowCount")
                XCTAssertEqual(fe1.totalHeight, fe2.totalHeight, accuracy: 0.5, "anchor=\(anchor) step=\(step) totalHeight")
                XCTAssertEqual(sc1.scrollOffset.y, sc2.scrollOffset.y, accuracy: 0.5, "anchor=\(anchor) step=\(step) scrollOffset")
                let expectedSticky = (published.asList ?? []).enumerated().compactMap { i, v -> Int? in
                    if case let .record(r) = v, r["sticky"] == .bool(true) { return i }
                    return nil
                }
                XCTAssertEqual(try opsView.runtime.headers(fe1).sticky ?? [], expectedSticky, "anchor=\(anchor) step=\(step) ops stickyRows")
                XCTAssertEqual(try fullView.runtime.headers(fe2).sticky ?? [], expectedSticky, "anchor=\(anchor) step=\(step) full stickyRows")
                XCTAssertEqual(fe1.sectionRows ?? [], fe2.sectionRows ?? [], "anchor=\(anchor) step=\(step) sectionRows")
                XCTAssertEqual(snapshot(opsView.tree), snapshot(fullView.tree), "anchor=\(anchor) step=\(step) tree")

                if overrideValue == nil {
                    current = next
                } else {
                    let reset = (0..<40).map { _ in makeItem() }
                    current = reset
                    let rv = Value.list(reset.map(\.value))
                    deliverSymmetric(on: bgQueue, ops: { opsEmit?(rv) }, full: { fullEmit?(rv) })
                    opsView.updateNow()
                    fullView.updateNow()
                }
            }
        }
    }

    func testOffMainPublishQueuedAcrossRuntimeReplacementReachesNewRuntime() throws {
        forceListOps()
        let src = """
        state rows = []
        ScrollView {
            List(spacing: 0) {
                for row in rows key row.id {
                    Text(row.title).frame(height: 30).fillWidth().id(row.id)
                }
            }
        }.fillHeight()
        """
        func rows(_ tag: String) -> Value {
            .list((0..<40).map { .record(["id": .string("r\($0)"), "title": .string("\(tag)\($0)")]) })
        }
        let view = try makeView(src, initial: [:])
        let bgQueue = DispatchQueue(label: "loom.listops.replacement")
        runOffMain(bgQueue) { view.publish("rows", rows("a")) }
        drainMain(after: bgQueue)
        XCTAssertEqual(view.runtime.value(of: "rows"), rows("a"))

        let retired = view.runtime
        runOffMain(bgQueue) { view.publish("rows", rows("b")) }
        view.update(context: LoomUIContext(theme: .light, localize: { $0 }), document: try LoomCompiler.compile("state extra = 0\n" + src))
        XCTAssertFalse(retired === view.runtime)
        drainMain(after: bgQueue)
        view.updateNow()
        XCTAssertEqual(view.runtime.value(of: "rows"), rows("b"))
        XCTAssertEqual(view.element(id: "r3")?.style.text, "b3")

        runOffMain(bgQueue) { view.publish("rows", rows("c")) }
        drainMain(after: bgQueue)
        view.updateNow()
        XCTAssertEqual(view.runtime.value(of: "rows"), rows("c"))
    }

    func testOffMainSourceValueQueuedBeforeCancelIsDropped() throws {
        forceListOps()
        let src = """
        import testCancel
        state items = [] from testCancel.items()
        ScrollView {
            List(spacing: 0) {
                for row in items key row.id {
                    Text(row.title).frame(height: 30).fillWidth().id(row.id)
                }
            }
        }.fillHeight()
        """
        let decl = LoomLibrary(name: "testCancel", summary: "", functions: [LoomFunction("items", kind: .source, summary: "")])
        let doc = try LoomCompiler.compile(src, libraries: LoomLibraries([decl]))
        var emit: ((Value) -> Void)?
        let libraries = LoomLibraries([decl])
        libraries.implementSource("testCancel.items") { _, _, update in
            emit = update
            return { emit = nil }
        }
        var context = LoomUIContext(theme: .light, localize: { $0 })
        context.libraries = libraries
        let view = openPage(document: doc, context: context, frame: NSRect(x: 0, y: 0, width: 400, height: 600), startsSources: true)
        view.updateNow()
        func rows(_ tag: String) -> Value {
            .list((0..<30).map { .record(["id": .string("r\($0)"), "title": .string("\(tag)\($0)")]) })
        }
        let bgQueue = DispatchQueue(label: "loom.listops.cancel")
        let live = try XCTUnwrap(emit)
        runOffMain(bgQueue) { live(rows("a")) }
        drainMain(after: bgQueue)
        XCTAssertEqual(view.runtime.value(of: "items"), rows("a"))

        runOffMain(bgQueue) { live(rows("b")) }
        view.runtime.stopSources()
        drainMain(after: bgQueue)
        view.updateNow()
        XCTAssertEqual(view.runtime.value(of: "items"), rows("a"))
        XCTAssertEqual(view.element(id: "r3")?.style.text, "a3")
    }
}
