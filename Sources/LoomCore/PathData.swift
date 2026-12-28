import CLoomBridge
import Foundation
import LoomGeometry

public protocol LoomPathSink: AnyObject {
    func pathMove(_ point: CGPoint)
    func pathLine(_ point: CGPoint)
    func pathCurve(_ point: CGPoint, control1: CGPoint, control2: CGPoint)
    func pathQuad(_ point: CGPoint, control: CGPoint)
    func pathClose()
}

public enum LoomPathData {
    public enum ArcSegment {
        case line(Double, Double)
        case cubic(Double, Double, Double, Double, Double, Double, continues: Bool)
    }

    @inlinable public static func parse(_ data: String, into path: some LoomPathSink) -> Bool {
        let count = data.utf8.count
        guard count <= 64 << 10 else { return false }
        if count > 128 { return parseLong(data, into: path) }
        var words = [Double](repeating: 0, count: 1 + 3 * count)
        let state = loom_vector_path(data, count, &words, words.count, nil)
        return emit(words, into: path) && state == LOOM_BRIDGE_DONE
    }

    private final class Batch {
        let path: LoomPathSink
        var words = [Double](repeating: 0, count: 256)
        init(_ path: LoomPathSink) { self.path = path }
    }

    @usableFromInline static func parseLong(_ data: String, into path: LoomPathSink) -> Bool {
        let thread = Thread.current.threadDictionary
        let key = "LoomPathData.sink", previous = thread[key]
        thread[key] = Batch(path)
        defer { thread[key] = previous }
        var words = [Double](repeating: 0, count: 256)
        let state = loom_vector_path(data, data.utf8.count, &words, words.count) { id, length in
            guard let batch = Thread.current.threadDictionary["LoomPathData.sink"] as? Batch,
                  length <= batch.words.count,
                  loom_vector_path_read(id, &batch.words, length) == LOOM_BRIDGE_DONE else { return false }
            return LoomPathData.emit(batch.words, into: batch.path)
        }
        return emit(words, into: path) && state == LOOM_BRIDGE_DONE
    }

    @inlinable static func emit(_ words: [Double], into path: some LoomPathSink) -> Bool {
        let end = Int(words[0])
        var i = 1
        while i < end {
            switch words[i] {
            case 0:
                path.pathMove(CGPoint(x: words[i + 1], y: words[i + 2]))
                i += 3
            case 1:
                path.pathLine(CGPoint(x: words[i + 1], y: words[i + 2]))
                i += 3
            case 2:
                path.pathQuad(CGPoint(x: words[i + 3], y: words[i + 4]), control: CGPoint(x: words[i + 1], y: words[i + 2]))
                i += 5
            case 3:
                path.pathCurve(CGPoint(x: words[i + 5], y: words[i + 6]), control1: CGPoint(x: words[i + 1], y: words[i + 2]), control2: CGPoint(x: words[i + 3], y: words[i + 4]))
                i += 7
            case 4:
                path.pathClose()
                i += 1
            default:
                return false
            }
        }
        return true
    }

    public static func emitArc(from start: (x: Double, y: Double), radii: (x: Double, y: Double), rotation: Double, large: Bool, sweep: Bool, to end: (x: Double, y: Double), emit: (ArcSegment) -> Void) {
        guard start.x != end.x || start.y != end.y else { return }
        var rx = abs(radii.x), ry = abs(radii.y)
        guard rx > 0, ry > 0 else {
            emit(.line(end.x, end.y))
            return
        }
        let phi = rotation * .pi / 180
        let cosPhi = cos(phi), sinPhi = sin(phi)
        let dx = (start.x - end.x) / 2, dy = (start.y - end.y) / 2
        let x1 = cosPhi * dx + sinPhi * dy
        let y1 = -sinPhi * dx + cosPhi * dy
        let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry)
        if lambda > 1 {
            let k = lambda.squareRoot()
            rx *= k
            ry *= k
        }
        let numerator = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1
        let denominator = rx * rx * y1 * y1 + ry * ry * x1 * x1
        var coefficient = denominator > 0 ? max(0, numerator / denominator).squareRoot() : 0
        if large == sweep { coefficient = -coefficient }
        let cx1 = coefficient * rx * y1 / ry
        let cy1 = -coefficient * ry * x1 / rx
        let cx = cosPhi * cx1 - sinPhi * cy1 + (start.x + end.x) / 2
        let cy = sinPhi * cx1 + cosPhi * cy1 + (start.y + end.y) / 2
        func angle(_ ux: Double, _ uy: Double, _ vx: Double, _ vy: Double) -> Double {
            atan2(ux * vy - uy * vx, ux * vx + uy * vy)
        }
        let ux = (x1 - cx1) / rx, uy = (y1 - cy1) / ry
        let vx = (-x1 - cx1) / rx, vy = (-y1 - cy1) / ry
        let theta = angle(1, 0, ux, uy)
        var delta = angle(ux, uy, vx, vy)
        if !sweep, delta > 0 { delta -= 2 * .pi }
        if sweep, delta < 0 { delta += 2 * .pi }
        guard delta.isFinite else {
            emit(.line(end.x, end.y))
            return
        }
        let segments = max(1, Int((abs(delta) / (.pi / 2)).rounded(.up)))
        let step = delta / Double(segments)
        let t = 4.0 / 3 * tan(step / 4)
        func map(_ px: Double, _ py: Double) -> (Double, Double) {
            (cx + rx * cosPhi * px - ry * sinPhi * py, cy + rx * sinPhi * px + ry * cosPhi * py)
        }
        var a = theta
        var (ca, sa) = (cos(a), sin(a))
        for index in 0..<segments {
            let b = a + step
            let (cb, sb) = (cos(b), sin(b))
            let c1 = map(ca - t * sa, sa + t * ca)
            let c2 = map(cb + t * sb, sb - t * cb)
            let continues = index + 1 < segments
            let target = continues ? map(cb, sb) : end
            emit(.cubic(c1.0, c1.1, c2.0, c2.1, target.0, target.1, continues: continues))
            a = b
            (ca, sa) = (cb, sb)
        }
    }
}

public enum LoomPathPlacement {
    public static func fit(_ box: CGRect, in size: CGSize) -> CGAffineTransform {
        guard box.width > 0 || box.height > 0, size.width > 0, size.height > 0 else { return .identity }
        let k = min(box.width > 0 ? size.width / box.width : .infinity, box.height > 0 ? size.height / box.height : .infinity)
        return CGAffineTransform(translationX: (size.width - box.width * k) / 2, y: (size.height - box.height * k) / 2)
            .scaledBy(x: k, y: k)
            .translatedBy(x: -box.minX, y: -box.minY)
    }

    public static func transform(boundingBox: CGRect, in size: CGSize, contentMode: String) -> CGAffineTransform {
        contentMode == "original" ? .identity : fit(boundingBox, in: size)
    }
}
