import XCTest
@testable import LoomCompiler
@testable import LoomCore

final class RowLocalsTests: XCTestCase {
    func record(_ id: Int, _ name: String, _ on: Bool = true, _ tags: [String] = []) -> Value {
        .record(["id": .int(id), "name": .string(name), "on": .bool(on), "tags": .list(tags.map { .string($0) })])
    }

    private func unmountedLocals(_ runtime: LoomRustSession, _ list: Element, _ rows: Range<Int>) throws -> [[Value]] {
        try rows.clamped(to: 0..<list.rowCount).filter { !list.isLazyRowRealized($0) }.map { index in
            let row = try XCTUnwrap(runtime.realize(list, row: index))
            defer { runtime.unrealize(list, row: index) }
            return Array(row.locals)
        }
    }

    func testRowTextSourcesUseDisplayPositionsAndSkipRealizedRows() throws {
        let doc = try LoomCompiler.compile("""
        state items = []
        ScrollView { List { for item, i in items key item { Text(str(item)) } } }
        """)
        for items in [Value.int(5), .list((0..<5).map(Value.int))] {
            let rt = LoomRustSession(document: doc, initialState: ["items": items])
            let list = try XCTUnwrap(rt.lazyForEaches.first)
            XCTAssertTrue(rt.moveRow(list, from: 1, to: 3))
            _ = try XCTUnwrap(rt.realize(list, row: 2))
            let slots = rt.slots
            let source = try unmountedLocals(rt, list, 1..<4)
            XCTAssertEqual(source, [[.int(2), .int(1)], [.int(1), .int(3)]])
            XCTAssertEqual(slots, rt.slots)
            XCTAssertEqual(try unmountedLocals(rt, list, 4..<9), [[.int(4), .int(4)]])
            XCTAssertTrue(rt.moveRow(list, from: 3, to: 1))
            XCTAssertEqual(try unmountedLocals(rt, list, -2..<2), [[.int(0), .int(0)], [.int(1), .int(1)]])
        }
    }

    func testRowTextSourcesStayWithinBothListSizesDuringAnInsert() throws {
        let rt = try loomRuntime("""
        state items = [10, 20, 30]
        ScrollView { List { for item in items key item { Text(str(item)) } } }
        """)
        let list = try XCTUnwrap(rt.lazyForEaches.first)
        XCTAssertTrue(rt.applyListOps("items", [.insert(at: 1, record: .int(15))]))
        XCTAssertEqual(rt.listCount(of: "items"), 4)
        XCTAssertEqual(list.rowCount, 3)
        XCTAssertEqual(try unmountedLocals(rt, list, 2..<4), [[.int(20), .int(2)]])
        _ = rt.flush()
        XCTAssertEqual(try unmountedLocals(rt, list, 2..<4), [[.int(20), .int(2)], [.int(30), .int(3)]])
    }

    func testLazyMoveStopsAfterTheLastReusableRowIncludingDuplicateKeys() throws {
        let doc = try LoomCompiler.compile("""
        state items = []
        ScrollView { List { for item in items key item.id { Text(item.name) } } }
        """)
        func move(tailCount: Int) throws -> Int {
            let items = [record(7, "A"), record(5, "B"), record(5, "C"), record(9, "D")]
                + Array(repeating: record(5, "E"), count: tailCount)
            let rt = LoomRustSession(document: doc, initialState: ["items": .list(items)])
            let list = try XCTUnwrap(rt.lazyForEaches.first)
            let rows = try (0..<4).map { try XCTUnwrap(rt.realize(list, row: $0)) }
            _ = rt.flush()
            let before = rt.stats.evaluations
            XCTAssertTrue(rt.moveRow(list, from: 0, to: 2))
            let evaluations = rt.stats.evaluations - before

            XCTAssertEqual(list.children.compactMap { $0.locals.last?.asInt }, Array(0...3))
            XCTAssertEqual(list.children.count, 4)
            let updated = try XCTUnwrap(list.lazyRows)
            for (index, previous) in [1, 2, 0, 3].enumerated() {
                XCTAssertTrue(updated[index] === rows[previous])
                XCTAssertEqual(updated[index]?.locals.last, .int(index))
            }
            XCTAssertNil(updated[4])
            XCTAssertEqual(rt.realize(list, row: 4)?.locals.dropLast().last, items[4])
            return evaluations
        }
        let short = try move(tailCount: 1)
        XCTAssertEqual(try move(tailCount: 1000), short)
    }

    func testLazyRowsKeepDuplicateOrderAcrossFullAndPartialChanges() throws {
        let doc = try LoomCompiler.compile("""
        state items = []
        ScrollView { List { for item in items key item { Text(str(item)) } } }
        """)
        let old = [0, 1, 2, 5, 7, 5, 7, 5, 5, 9, 10, 11]
        let new = [0, 1, 2, 7, 5, 7, 5, 7, 7, 9, 10, 11]
        let expected: [Int?] = [0, 1, 2, 4, 3, 6, 5, nil, nil, 9, 10, 11]
        for laidOut in [false, true] {
            let rt = LoomRustSession(document: doc, initialState: ["items": .list(old.map(Value.int))])
            let list = try XCTUnwrap(rt.lazyForEaches.first)
            let rows = try old.indices.map { try XCTUnwrap(rt.realize(list, row: $0)) }
            _ = rt.flush()
            if laidOut {
                LoomHostLayout(measurer: FixedMeasurer()).placePage(rt, in: CGSize(width: 320, height: 480))
            }
            XCTAssertEqual(list.offsetsValid, laidOut)
            rt.set("items", .list(new.map(Value.int)))
            _ = rt.flush()
            XCTAssertEqual(list.offsetsValid, laidOut)
            let updated = try XCTUnwrap(list.lazyRows)
            XCTAssertEqual(updated.count, expected.count)
            for (index, previous) in expected.enumerated() {
                if let previous {
                    XCTAssertTrue(updated[index] === rows[previous])
                    XCTAssertEqual(updated[index]?.locals.last, .int(index))
                } else {
                    XCTAssertNil(updated[index])
                    XCTAssertEqual(rt.realize(list, row: index)?.key, .int(new[index]))
                }
            }
            XCTAssertNil(rows[7].parent)
            XCTAssertNil(rows[8].parent)
        }
    }

    #if canImport(ObjectiveC)
    func testElementInstancesStaySmall() {
        XCTAssertLessThanOrEqual(class_getInstanceSize(Element.self), 600)
    }
    #endif
}
