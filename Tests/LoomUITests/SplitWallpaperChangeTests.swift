import AppKit
import LoomCore
import XCTest
@testable import LoomUI

final class SplitWallpaperChangeTests: XCTestCase {
    override class func setUp() { setenv("TG_RUST_UI", "1", 1) }

    private func spin(_ time: Double = 0.1) { RunLoop.main.run(until: Date(timeIntervalSinceNow: time)) }

    private func tree(_ layer: CALayer, _ depth: Int = 0) -> String {
        let color = layer.backgroundColor.flatMap { $0.components?.map { String(format: "%.2f", $0) }.joined(separator: ",") } ?? "-"
        let line = String(repeating: " ", count: depth) + "\(type(of: layer)) \(layer.frame) bg \(color) op \(layer.opacity) hid \(layer.isHidden) con \(layer.contents != nil)\n"
        return line + (depth < 6 ? (layer.sublayers ?? []).map { tree($0, depth + 1) }.joined() : "")
    }

    private func pixel(_ view: NSView) -> [Int] {
        var bytes = [UInt8](repeating: 0, count: 4)
        let context = CGContext(data: &bytes, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.translateBy(x: -700, y: -300)
        view.layer!.render(in: context)
        return bytes.map(Int.init)
    }

    func testTheWallpaperFollowsEveryChange() {
        XCTAssertTrue(LoomRustPage.isOn)
        let white = CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1), dark = CGColor(srgbRed: 14 / 255, green: 22 / 255, blue: 33 / 255, alpha: 1), green = CGColor(srgbRed: 0, green: 1, blue: 0, alpha: 1)
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1000, height: 600), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView!.wantsLayer = true
        let split = LoomSplit(frame: NSRect(x: 0, y: 0, width: 1000, height: 600)), list = SplitTestPane(width: 300), main = SplitTestPane(width: 700)
        split.state = .dual
        split.add(pane: list, proportion: LoomSplitProportion(min: 300, max: 300))
        split.add(pane: main, proportion: LoomSplitProportion(min: 300, max: .greatestFiniteMagnitude))
        window.contentView!.addSubview(split.view)
        window.orderFrontRegardless()
        split.layout()
        func set(_ mode: LoomWallpaperMode, _ isDark: Bool) { split.wallpaperInverted = isDark; split.wallpaperPhase = 0; split.wallpaper = mode }
        func check(_ name: String, _ expected: [Int], line: UInt = #line) {
            spin()
            let found = pixel(split.view)
            print("WALL", name, found, "live", split.view.rustPage?.isLive as Any, "failed", split.view.rustPage?.hasFailed as Any)
            XCTAssertEqual([split.view.rustPage?.isLive, split.view.rustPage?.hasFailed], [true, false], "\(name): no Rust page", line: line)
            if zip(found, expected).contains(where: { abs($0 - $1) > 3 }) { print("WALLTREE", name, "\n" + tree(split.view.layer!)) }
            XCTAssertEqual(found.enumerated().filter { abs($0.element - expected[$0.offset]) > 3 }.count, 0, "\(name) \(found)", line: line)
        }
        let picture = CGContext(data: nil, width: 40, height: 40, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!.makeImage()!
        let gradient = LoomWallpaperMode.gradient([green, white, green, dark], rotation: 0)
        let pattern = LoomWallpaperMode.pattern(picture, size: CGSize(width: 40, height: 40), colors: [green, white, green, dark], intensity: 50, rotation: 0)
        let night = LoomWallpaperMode.pattern(picture, size: CGSize(width: 40, height: 40), colors: [dark], intensity: 50, rotation: 0)
        set(.color(white), false); check("start white", [255, 255, 255, 255])
        set(.color(dark), true); check("dark", [14, 22, 33, 255])
        set(.color(white), false); check("white again", [255, 255, 255, 255])
        LoomAppearance.change { set(.color(dark), true) }; check("dark in a change", [14, 22, 33, 255])
        LoomAppearance.change { set(.color(white), false) }; check("white in a change", [255, 255, 255, 255])
        LoomAppearance.change { set(.color(white), true); set(.color(dark), true) }; check("twice in a change", [14, 22, 33, 255])
        set(.color(white), true); check("only the color", [255, 255, 255, 255])
        set(gradient, false); spin(); set(.color(dark), true); check("gradient to dark", [14, 22, 33, 255])
        set(pattern, false); spin(); set(.color(dark), true); check("pattern to dark", [14, 22, 33, 255])
        set(.color(white), false); spin(); LoomAppearance.change { set(night, true) }; spin(); print("WALL night pattern", pixel(split.view)); set(.color(dark), true); check("night pattern to dark", [14, 22, 33, 255])
        set(.color(white), false); spin(); split.view.isHidden = true; set(.color(dark), true); spin(); split.view.isHidden = false; check("hidden", [14, 22, 33, 255])
        set(.color(white), false); spin(); split.view.removeFromSuperview(); set(.color(dark), true); spin(); window.contentView!.addSubview(split.view); check("out of the window", [14, 22, 33, 255])
        set(.color(white), false); spin(); LoomAppearance.change { set(.color(dark), true); split.setFrame(990, split) ; split.layout() }; check("with a layout", [14, 22, 33, 255])
        for (name, inChange) in [("appearance before", true), ("appearance after", false)] {
            window.appearance = NSAppearance(named: .aqua); set(.color(white), false); check("day appearance", [255, 255, 255, 255])
            LoomAppearance.change {
                if inChange { window.appearance = NSAppearance(named: .darkAqua) }
                set(.color(dark), true)
                if !inChange { window.appearance = NSAppearance(named: .darkAqua) }
            }
            check(name, [14, 22, 33, 255])
        }
        window.close()
    }
}

private extension LoomSplit {
    func setFrame(_ width: CGFloat, _ split: LoomSplit) { frame = CGRect(x: 0, y: 0, width: width, height: 600) }
}
