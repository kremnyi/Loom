import LoomCompiler
import LoomCore
import XCTest

final class LoadMoreGateTests: XCTestCase {
    func testScrollViewModifierPagesAgainForANewTokenWhileThereIsMore() throws {
        let document = try LoomCompiler.compile("""
        state rows = 2
        state more = true
        ScrollView {
            VStack {
                for i in range(rows) key i { Text("Row") }
            }
        }.frame(height: 120).loadMore(id: "items", threshold: 60, hasMore: more, token: rows)
        """)
        let session = LoomLayoutSession(document: document, measurer: FixedMeasurer())
        var gates: [String: LoomLoadMoreGate] = [:]
        func pages() -> [String] {
            LoomLoadMoreGate.fire(below: session.layout(in: CGSize(width: 240, height: 200)), gates: &gates)
        }

        XCTAssertEqual(pages(), ["items"])
        XCTAssertEqual(pages(), [])

        session.runtime.set("rows", .int(3))
        XCTAssertEqual(pages(), ["items"])

        session.runtime.set("more", .bool(false))
        session.runtime.set("rows", .int(4))
        XCTAssertEqual(pages(), [])
    }
}
