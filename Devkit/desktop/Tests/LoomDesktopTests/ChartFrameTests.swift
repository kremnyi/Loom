@testable import LoomDesktop
import LoomCompiler
import LoomCore
import XCTest

final class ChartFrameTests: XCTestCase {
    private let size = CGSize(width: 321, height: 201)

    private func label(_ text: String, _ size: Double, _ weight: String, width: Double = .infinity) throws -> CGSize {
        let type = Typesetter(palette: try Palette(file: nil, name: "Day"), images: try Images(icons: nil, media: nil))
        let block = type.line(text, Face(family: Palette.system, size: size, weight: Palette.weight(weight)), Ink(0, 0, 0), width: width)
        return ChartAxisLabelLayout(textSize: block.size, hasIcon: false).size
    }

    private func pixels(_ source: String, in area: CGRect) throws -> [UInt8] {
        let picture = try XCTUnwrap(TestPNG.decode(PaintStage(source, size).shot()))
        return (Int(area.minY)..<Int(area.maxY)).flatMap { y in
            picture.rgba[(y * picture.width + Int(area.minX)) * 4..<(y * picture.width + Int(area.maxX)) * 4]
        }
    }

    private func assertDrawn(_ options: String, as text: String, at frame: CGRect, file: StaticString = #filePath, line: UInt = #line) throws {
        XCTAssertEqual(frame, frame.integral, file: file, line: line)
        let drawn = try pixels("Chart(type: .line, series: [], x: [], animated: false, \(options)).frame(width: 321, height: 201)", in: frame)
        let expected = try pixels("""
        ZStack(alignment: .topLeading) { \(text).offset(x: \(frame.minX + 0.5), y: \(frame.minY + 0.5)) }.frame(width: 321, height: 201, alignment: .topLeading)
        """, in: frame)
        XCTAssertGreaterThan(Set(expected).count, 8, file: file, line: line)
        XCTAssertEqual(drawn, expected, file: file, line: line)
    }

    func testAnErrorIsDrawnOnWholePointsInTheMiddle() throws {
        let bounds = CGRect(origin: .zero, size: size)
        try assertDrawn("loading: true, error: \"No data\"", as: "Text(\"No data\").font(size: 13).color(\"secondary\")",
                        at: ChartErrorLayout.labelFrame(in: bounds, size: label("No data", 13, "regular")))
        let long = "The numbers of this channel cannot be shown before it has one more subscriber"
        try assertDrawn("error: \"\(long)\"", as: "Text(\"\(long)\").font(size: 13).color(\"secondary\").lineLimit(1).frame(width: 287, alignment: .leading)",
                        at: ChartErrorLayout.labelFrame(in: bounds, size: label(long, 13, "regular", width: 287)))
    }

    func testATitleIsDrawnOnWholePointsInTheMiddle() throws {
        for title in ["Growth", "Growth of the channel"] {
            try assertDrawn("title: \"\(title)\"", as: "Text(\"\(title)\").font(size: 14, weight: .bold)",
                            at: ChartHeaderLayout.titleFrame(width: size.width, size: label(title, 14, "bold")))
        }
    }

    func testTheZoomLabelIsDrawnInsideItsButton() throws {
        let text = ChartHeaderLayout(options: ChartOptions()).zoomLabel, frames = try ChartHeaderLayout.zoomFrames(size: label(text, 12, "semibold"))
        try assertDrawn("title: \" \", style: \"classic\", zoomable: true, zoomed: true", as: "Text(\"\(text)\").font(size: 12, weight: .semibold).color(\"accent\")",
                        at: frames.label.offsetBy(dx: frames.button.minX, dy: frames.button.minY))
        let screen = try Screen(document: LoomCompiler.compile("Chart(type: .line, series: [], x: [], zoomable: true, zoomed: true).height(201).fillWidth()"), title: "", size: size, state: [:])
        screen.frame(size, scale: 1, time: 0)
        XCTAssertEqual(ChartState.of(screen.runtime.root).zoomOut, frames.button)
    }

    func testTheLoadingPictureShinesInItsMiddleWithoutMotion() throws {
        let previous = LoomStandardLibrary.reduceMotionOverride
        defer { LoomStandardLibrary.reduceMotionOverride = previous }
        LoomStandardLibrary.reduceMotionOverride = false
        func picture(_ animated: Bool, _ time: Double) throws -> Data {
            try PaintStage("Chart(type: .line, series: [], x: [], loading: true, skeletonSeries: 2, animated: \(animated)).frame(width: 321, height: 201)", size).shot(time)
        }
        let still = try picture(false, 0.2)
        XCTAssertEqual(still, try picture(true, 0.675))
        XCTAssertNotEqual(still, try picture(true, 0.2))
        XCTAssertNotEqual(still, try picture(true, 1.35))
    }
}
