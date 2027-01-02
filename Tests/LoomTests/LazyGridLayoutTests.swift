import XCTest
@testable import LoomCore
@testable import LoomCompiler

final class LazyGridLayoutTests: XCTestCase {
    private func forEach(_ rt: LoomRustSession) throws -> Element { try XCTUnwrap(rt.lazyForEaches.first) }

    private func cell(_ id: Int, h: Double = 50, head: Bool = false) -> Value {
        .record(["id": .int(id), "h": .double(h), "head": .bool(head)])
    }

    func testStickyRowsAndHeightHintsTrackSeparatedSnapshotEdits() throws {
        let document = try LoomCompiler.compile("""
        state items = []
        ScrollView {
            List(spacing: 0) {
                for item in items key item.id {
                    Rect().frame(height: item.h).sticky(item.head).section(item.id == 42)
                }
            }
        }
        """)
        let rt = LoomRustSession(document: document, trust: .app)
        rt.rowHeightHint = { _, value in
            guard case let .record(record) = value, let h = record["h"]?.asDouble else { return nil }
            return CGFloat(h)
        }
        let engine = LoomHostLayout(measurer: FixedMeasurer())
        var items = (0..<100).map { cell($0) }
        func update(_ headers: [Int], section: Int) throws {
            rt.set("items", .list(items))
            _ = rt.flush()
            engine.placePage(rt, in: CGSize(width: 320, height: 480), realizedRowsOnly: true)
            let rows = try forEach(rt)
            XCTAssertEqual(rows.sectionRows, (headers + [section]).sorted())
            XCTAssertEqual(rows.rowHeightList, items.indices.map { headers.contains($0) ? 24 : 50 })
        }
        try update([], section: 42)
        items[0] = cell(0, h: 24, head: true)
        items[5] = cell(5, h: 24, head: true)
        try update([0, 5], section: 42)
        items[5] = cell(5)
        items.insert(cell(100, h: 24, head: true), at: 1)
        try update([0, 1], section: 43)
        items[81] = cell(80, h: 24, head: true)
        items.remove(at: 99)
        try update([0, 1, 81], section: 43)
        items[48] = cell(47, h: 24, head: true)
        items[51] = cell(50, h: 24, head: true)
        try update([0, 1, 48, 51, 81], section: 43)
    }
}
