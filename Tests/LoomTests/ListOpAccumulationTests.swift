import XCTest
@testable import LoomCompiler
@testable import LoomCore

final class ListOpAccumulationTests: XCTestCase {
    func testPatchesToDifferentFieldsFollowTheSameRowAcrossAMove() throws {
        for container in ["VStack", "List"] {
            let document = try LoomCompiler.compile("""
                state rows = [["id": 1, "a": "x", "b": "y"], ["id": 2, "a": "c", "b": "d"]]
                \(container) { for row in rows key row.id { Text(row.a) Text(row.b) } }
                """)
            for move in [false, true] {
                let runtime = LoomRuntime(document: document, trust: .app)
                _ = runtime.flush()
                if let list = runtime.lazyForEaches.first {
                    for i in 0..<2 { runtime.realize(list, row: i) }
                }
                var ops: [LoomListOp] = [.patch(key: .int(1), fields: ["a": "first"])]
                if move { ops.append(.move(key: .int(1), to: 1)) }
                ops.append(.patch(key: .int(1), fields: ["b": "second"]))
                XCTAssertTrue(runtime.applyListOps("rows", ops))
                _ = runtime.flush()
                var texts: [String] = []
                runtime.root.forEachDescendant { if $0.kind == .text { texts.append($0.style.text) } }
                XCTAssertEqual(texts, move ? ["c", "d", "first", "second"] : ["first", "second", "c", "d"], container)
            }
        }
    }

    func testHostUpdatesAndStructuralOperationsShareOneFlush() throws {
        let runtime = try loomRuntime("""
            state rows = [["id": 1, "title": "one"], ["id": 2, "title": "two"], ["id": 3, "title": "three"]]
            VStack { for row in rows key row.id { Text(row.title) } }
            """, trust: .app)
        _ = runtime.flush()
        for i in 0..<384 {
            XCTAssertTrue(runtime.applyListOps("rows", [.patch(key: .int(1), fields: ["title": .string("one \(i)")], at: 0)]))
        }
        XCTAssertTrue(runtime.applyListOps("rows", [.move(key: .int(1), to: 2, from: 0)]))
        XCTAssertTrue(runtime.applyListOps("rows", [.remove(key: .int(2), at: 0)]))
        XCTAssertTrue(runtime.applyListOps("rows", [.insert(at: 0, record: .record(["id": .int(4), "title": .string("four")]))]))
        XCTAssertTrue(runtime.applyListOps("rows", [.patch(key: .int(1), fields: ["title": .string("finished")], at: 2)]))
        _ = runtime.flush()
        var displayed: [String] = []
        runtime.root.forEachDescendant { if $0.kind == .text { displayed.append($0.style.text) } }
        XCTAssertEqual(displayed, ["four", "three", "finished"])
    }

    func testAListSentAgainReachesRustAsItsChangedRows() throws {
        let runtime = LoomRuntime(document: try LoomCompiler.compile("state rows = []\nstate side = 0\nVStack { for row in rows key row.id { Text(row.title) } }"), libraries: .standard)
        runtime.setRustSync(true)
        func row(_ id: Int) -> Value { .record(["id": .int(id), "title": .string("Row \(id)")]) }
        func rows(_ ids: Range<Int>) -> Value { .list(ids.map(row)) }
        func sent(_ value: Value) -> [Value] {
            runtime.set("rows", value)
            runtime.deferFlushForRust()
            return runtime.takeRustEvents()
        }
        _ = sent(rows(0 ..< 1000))
        XCTAssertEqual(sent(rows(-1 ..< 1000)), [.list([.int(7), .int(0), .null, .null, .list([.list([.int(5), .int(0), .int(0), .list([row(-1)])])])])])
        runtime.set("rows", rows(0 ..< 1000))
        XCTAssertEqual(sent(rows(-1 ..< 1001)), [.list([.int(7), .int(0), .null, .null, .list([.list([.int(5), .int(1001), .int(0), .list([row(1000)])])])])])
        func spans(_ changed: [Int], of count: Int) -> [[Int]] {
            _ = sent(rows(0 ..< count))
            let list = Value.list((0 ..< count).map { changed.contains($0) ? .record(["id": .int($0), "title": .string("New")]) : row($0) })
            let splices = sent(list).first?.asList?.last?.asList ?? []
            return splices.compactMap(\.asList).map { [$0[1].asInt ?? -1, $0[2].asInt ?? -1, $0[3].asList?.count ?? -1] }
        }
        XCTAssertEqual(spans([2, 3, 90], of: 100), [[2, 1, 1], [3, 1, 1], [90, 1, 1]])
        XCTAssertEqual(spans(Array(0 ..< 25), of: 100).count, 25)
        XCTAssertEqual(spans(Array(0 ..< 8), of: 8).count, 8)
        for (first, second) in [(0 ..< 100, 100 ..< 200), (0 ..< 100, 100 ..< 201), (0 ..< 100, 74 ..< 174)] {
            _ = sent(rows(first))
            XCTAssertEqual(sent(rows(second)), [.list([.int(0), .int(0), rows(second)])])
        }
        XCTAssertEqual(sent(.string("none")), [.list([.int(0), .int(0), .string("none")])])
        XCTAssertEqual(sent(rows(0 ..< 2)), [.list([.int(0), .int(0), rows(0 ..< 2)])])
    }
}
