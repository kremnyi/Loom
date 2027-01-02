import AppKit
import CLoomMacDisplay
import XCTest
@testable import LoomCompiler
@testable import LoomCore
@testable import LoomUI

final class TextMorphCommitTests: XCTestCase {
    func testTimeoutFinishesTheMorphInTheNextFrame() throws {
        let view = try rendered("""
        state t = "Alpha beta"
        Text(t).font(size: 13).frame(width: 220).contentTransition("textMorph").id("t")
        """, width: 300, height: 100, encoded: true)
        view.runtime.set("t", .string("Alpha gamma"))
        view.updateNow()
        let layer = try PageText(view)
        let morph = try XCTUnwrap(layer.morph)
        morph.container.speed = 0
        LoomFrameCommit.beginFrames()
        defer { LoomFrameCommit.endFrames() }
        RunLoop.current.run(until: Date().addingTimeInterval(morph.total + 0.35))
        XCTAssertTrue(layer.morph === morph)
        LoomFrameCommit.frame(bracket: true) {}
        XCTAssertNil(layer.morph)
        XCTAssertNil(morph.container.superlayer)
    }

    func testATextThatAnotherViewDrawsLeavesNoOldInkBehind() throws {
        let view = try rendered("""
        state t = "Alpha beta"
        VStack {
            Text("Alpha gamma").font(size: 13).frame(width: 220).contentTransition("textMorph").id("a")
            Text(t).font(size: 13).frame(width: 220).contentTransition("textMorph").id("t")
        }
        """, width: 300, height: 100, encoded: true)
        func texts(_ l: CALayer) -> [CALayer] { (LoomMacKeptMedia(l) is LoomMorphingText ? [l] : []) + (l.sublayers ?? []).flatMap(texts) }
        let layer = try XCTUnwrap(texts(view.content).first { (LoomMacKeptMedia($0) as? LoomMorphingText)?.shown?.side.box.string as String? == "Alpha beta" })
        XCTAssertEqual(layer.sublayers?.filter { $0 is LiveTextLayer }.count, 1)
        view.runtime.set("t", .string("Alpha gamma"))
        view.updateNow()
        XCTAssertNotNil(layer.contents)
        XCTAssertEqual(layer.sublayers?.filter { $0 is LiveTextLayer }.count ?? 0, 0)
    }
}
