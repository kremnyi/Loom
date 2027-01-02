import AppKit
import XCTest
@testable import LoomCompiler
@testable import LoomCore
@testable import LoomUI

final class DocumentTokensStateTests: XCTestCase {
    private let source = """
    meta tokens = ["listGray": "secondary", "surface": "accent"]
    meta tokensState = "palette"
    state palette = [:]
    state kind = ""
    func tokensFor(k) = k == "call" ? ["surface": "background", "text": "white", "accentSelect": "mix(accent,black,0.15)"] : [:]
    on change(name) {
        if name == "kind" { palette = tokensFor(kind) }
    }
    on paint(hex) { palette = ["card": hex] }
    VStack(spacing: 0) {
        Rect().frame(width: 20, height: 20).fill(.listGray).id("gray")
        Rect().frame(width: 20, height: 20).fill(.surface).id("surface")
        Rect().frame(width: 20, height: 20).fill(.card).id("card")
        Rect().frame(width: 20, height: 20).fill(.accentSelect).id("select")
    }
    """

    func testLayerHostReadsTheSlot() throws {
        let host = LoomLayerHost(document: try Document(data: LoomCompiler.compile(source).encoded()), theme: .dark, initialState: ["palette": .record(["card": .string("#102030")])],
                                 size: CGSize(width: 100, height: 100))
        host.updateNow()
        XCTAssertEqual((host.element(id: "card")?.renderObject as? CALayer)?.backgroundColor, LoomTheme.dark.colorOrNil(ColorRef(string: "#102030")!))
    }
}
