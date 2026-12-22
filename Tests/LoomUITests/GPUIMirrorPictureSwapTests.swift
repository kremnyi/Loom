#if DEBUG && os(macOS)
import AppKit
import XCTest
@testable import LoomUI

private final class PlacementCountingLayer: CALayer {
    var placementReads = 0

    override var contentsGravity: CALayerContentsGravity {
        get { placementReads += 1; return super.contentsGravity }
        set { super.contentsGravity = newValue }
    }

    override var contentsRect: CGRect {
        get { placementReads += 1; return super.contentsRect }
        set { super.contentsRect = newValue }
    }

    override var contentsCenter: CGRect {
        get { placementReads += 1; return super.contentsCenter }
        set { super.contentsCenter = newValue }
    }

    override var contentsScale: CGFloat {
        get { placementReads += 1; return super.contentsScale }
        set { super.contentsScale = newValue }
    }
}

final class GPUIMirrorPictureSwapTests: XCTestCase {
    private var root = CALayer()
    private var mirror = GPUIMirror()
    private var sink = GPUIRecordingSink()

    override func setUp() {
        root = CALayer()
        root.isGeometryFlipped = true
        root.frame = CGRect(x: 0, y: 0, width: 200, height: 100)
        mirror = GPUIMirror()
        mirror.hook = nil
        sink = GPUIRecordingSink()
    }

    private func image(_ width: Int, _ height: Int) throws -> CGImage {
        let context = try XCTUnwrap(CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                                              space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.setFillColor(CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: width, height: height))
        return try XCTUnwrap(context.makeImage())
    }

    private func record() {
        sink = GPUIRecordingSink()
        _ = mirror.frame(root: root, size: root.bounds.size, scale: 2, time: 1, sink: sink)
    }

    private func cell() throws -> PlacementCountingLayer {
        for _ in 0 ..< 40 { root.addSublayer(CALayer()) }
        let layer = PlacementCountingLayer()
        layer.delegate = LoomActionlessDelegate.shared
        layer.frame = CGRect(x: 50, y: 20, width: 40, height: 40)
        layer.contents = try image(80, 40)
        layer.contentsScale = 1
        layer.contentsGravity = .center
        root.addSublayer(layer)
        return layer
    }

    func testSwappingAPictureOfTheSameSizeKeepsItsPlacement() throws {
        let layer = try cell()
        record()
        XCTAssertEqual(sink.images.map(\.rect), [CGRect(x: 30, y: 20, width: 80, height: 40)])

        layer.placementReads = 0
        layer.contents = try image(80, 40)
        record()
        XCTAssertEqual(sink.images.map(\.rect), [CGRect(x: 30, y: 20, width: 80, height: 40)])
        XCTAssertEqual(layer.placementReads, 0)
        XCTAssertEqual(mirror.statistics.overflowMisses, 0)

        layer.contents = try image(60, 20)
        record()
        XCTAssertEqual(sink.images.map(\.rect), [CGRect(x: 40, y: 30, width: 60, height: 20)])
        XCTAssertEqual(layer.placementReads, 0)
        XCTAssertEqual(mirror.statistics.overflowMisses, 1)

        layer.contentsGravity = .topLeft
        record()
        XCTAssertEqual(sink.images.map(\.rect), [CGRect(x: 50, y: 20, width: 60, height: 20)])
        XCTAssertEqual(mirror.statistics.overflowMisses, 1)
    }
}
#endif
