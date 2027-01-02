import AppKit
import XCTest
@testable import LoomCompiler
@testable import LoomCore
@testable import LoomUI

final class ColorPickerTests: XCTestCase {
    func make(_ color: String = "#2481cc", keep: Bool = true, width: CGFloat = 350, height: CGFloat = 122) throws -> (NSWindow, LoomMacPageView) {
        let source = try Self.fixture("color-picker-gesture")
            .replacingOccurrences(of: "__color__", with: color)
            .replacingOccurrences(of: "__width__", with: String(Int(width)))
            .replacingOccurrences(of: "__height__", with: String(Int(height)))
            .replacingOccurrences(of: "__keep__", with: keep ? "color = newValue; " : "")
        let doc = try LoomCompiler.compile(source)
        let view = openPage(document: doc, context: LoomUIContext(theme: .light, localize: { $0 }), frame: NSRect(x: 0, y: 0, width: width, height: height), trust: .app)
        let window = RetinaTestWindow(view)
        view.updateNow()
        return (window, view)
    }

    func mouse(_ type: NSEvent.EventType, _ view: NSView, _ p: CGPoint) -> NSEvent { event(view, type, p, at: 0) }

    func gesture(_ view: NSView, _ points: [CGPoint], release: Bool = true) {
        view.mouseDown(with: mouse(.leftMouseDown, view, points[0]))
        for p in points.dropFirst() { view.mouseDragged(with: mouse(.leftMouseDragged, view, p)) }
        if release { view.mouseUp(with: mouse(.leftMouseUp, view, points.last!)) }
    }

    func seen(_ view: LoomMacPageView) -> [String] {
        view.runtime.value(of: "seen")?.asList?.compactMap(\.asString) ?? []
    }

    private func layers(_ view: LoomMacPageView, id: String = "p") throws -> [CALayer] {
        func descendants(_ layer: CALayer) -> [CALayer] {
            [layer] + (layer.sublayers ?? []).flatMap(descendants)
        }
        let layers = view.attachmentLayers(id: id).flatMap(descendants)
        XCTAssertFalse(layers.isEmpty)
        return layers
    }

    private func knob(_ view: LoomMacPageView, id: String = "p") throws -> CALayer {
        try XCTUnwrap(layers(view, id: id).first { $0.bounds.size == CGSize(width: 40, height: 40) })
    }

    private func pointer(_ view: LoomMacPageView) throws -> CGRect {
        try XCTUnwrap(layers(view).first { $0.bounds.size == CGSize(width: 12, height: 42) }).frame
    }

    private let initialColor = LoomHSBColor(red: 36.0 / 255, green: 129.0 / 255, blue: 204.0 / 255)

    private func hex(hue: Double, saturation: Double, brightness: Double) -> String {
        let rgb = LoomHSBColor(hue: hue, saturation: saturation, brightness: brightness).rgb
        return String(format: "#%02x%02x%02x", Int((rgb.red * 255).rounded()), Int((rgb.green * 255).rounded()), Int((rgb.blue * 255).rounded()))
    }

    func testIsALayerWithTheLegacyLayout() throws {
        let (w, view) = try make()
        defer { w.close() }
        XCTAssertEqual(view.element(id: "p")?.kind, .colorPicker)
        XCTAssertNil(view.nativeView(id: "p"))
        XCTAssertTrue(view.subviews.isEmpty)
        XCTAssertEqual(view.pageRect(id: "p", skipHidden: true), CGRect(x: 0, y: 0, width: 350, height: 122))
        let parts = try layers(view)
        XCTAssertTrue(parts.allSatisfy { $0.superlayer != nil })
        XCTAssertTrue(parts.contains { $0.frame == CGRect(x: 0, y: 0, width: 350, height: 82) })
        XCTAssertTrue(parts.contains { $0.frame == CGRect(x: 42, y: 82, width: 266, height: 29) })
        let gradients = parts.compactMap { $0 as? CAGradientLayer }
        XCTAssertEqual(gradients.filter { $0.colors?.count == 7 }.count, 1)
        XCTAssertGreaterThanOrEqual(gradients.filter { ($0.colors?.count ?? 0) >= 2 }.count, 3)
        let disc = try knob(view)
        let knobX = 350 * CGFloat(initialColor.hue) - 22.5
        XCTAssertEqual(disc.frame.minX - 3, (knobX * 2).rounded(.down) / 2, accuracy: 0.001)
        XCTAssertEqual(disc.frame.width + 6, 46)
        XCTAssertNotNil(disc.contents)
        let marker = try pointer(view)
        XCTAssertEqual(marker.minX, 42 - 6 + 266 * (1 - CGFloat(initialColor.brightness)), accuracy: 0.001)
        XCTAssertEqual(marker.minY, 122 - 46)
        XCTAssertEqual(marker.size, CGSize(width: 12, height: 42))
        XCTAssertEqual(parts.filter { $0.bounds.size == marker.size && $0.contents != nil }.count, 2)
    }

    func testAPressKeepsFocusAndSkipsTheFirstMouse() throws {
        let (w, view) = try make("#2481cc")
        let other = NSView(frame: .zero)
        let field = NSTextField(frame: .zero)
        other.addSubview(field)
        w.contentView = other
        other.addSubview(view)
        XCTAssertTrue(w.makeFirstResponder(field))
        let responder = w.firstResponder
        let down = mouse(.leftMouseDown, view, CGPoint(x: 60, y: 20))
        XCTAssertFalse(view.acceptsFirstMouse(for: down))
        XCTAssertTrue(view.acceptsFirstMouse(for: mouse(.leftMouseDown, view, CGPoint(x: 60, y: 200))))
        view.mouseDown(with: down)
        view.mouseUp(with: mouse(.leftMouseUp, view, CGPoint(x: 60, y: 20)))
        XCTAssertTrue(w.firstResponder === responder)
        XCTAssertEqual(seen(view).count, 2)
        w.close()
    }

    func testHexMatchesNSColor() {
        for h in stride(from: 0.0, through: 1.0, by: 0.07) {
            for s in stride(from: 0.0, through: 1.0, by: 0.13) {
                for v in stride(from: 0.0, through: 1.0, by: 0.11) {
                    let c = NSColor(hue: h, saturation: s, brightness: v, alpha: 1).usingColorSpace(.deviceRGB)!
                    let expected = String(format: "#%02x%02x%02x", Int((c.redComponent * 255).rounded()), Int((c.greenComponent * 255).rounded()), Int((c.blueComponent * 255).rounded()))
                    XCTAssertEqual(hex(hue: h, saturation: s, brightness: v), expected)
                }
            }
        }
    }

    func testNoAnimationsAndNothingRedrawsAtRest() throws {
        let (w, view) = try make("#2481cc")
        defer { w.close() }
        gesture(view, [CGPoint(x: 60, y: 20), CGPoint(x: 200, y: 50)])
        view.updateNow()
        let before = try layers(view)
        for layer in before { XCTAssertNil(layer.animationKeys()) }
        let contents = before.map { $0.contents.map { $0 as AnyObject } }
        view.updateNow()
        let after = try layers(view)
        XCTAssertEqual(before.map(ObjectIdentifier.init), after.map(ObjectIdentifier.init))
        for (old, layer) in zip(contents, after) {
            XCTAssertTrue(old === layer.contents.map { $0 as AnyObject })
            XCTAssertNil(layer.animationKeys())
        }
    }

    func testColorPickerIsFreed() throws {
        weak var weakView: LoomMacPageView?
        weak var weakPicker: CALayer?
        try autoreleasepool {
            let (w, view) = try make()
            let p = try knob(view)
            gesture(view, [CGPoint(x: 60, y: 20), CGPoint(x: 200, y: 50)])
            weakView = view
            weakPicker = p
            w.contentView = nil
            w.close()
        }
        let deadline = Date().addingTimeInterval(1.5)
        while (weakView != nil || weakPicker != nil) && Date() < deadline { RunLoop.current.run(until: Date().addingTimeInterval(0.05)) }
        XCTAssertNil(weakView, "LoomMacPageView leaked")
        XCTAssertNil(weakPicker, "Color picker knob leaked")
    }
}
