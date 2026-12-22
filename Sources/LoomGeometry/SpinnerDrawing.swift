import Foundation

public enum SpinnerDrawing {
    public static let finCount = 12
    public static let stepInterval: TimeInterval = 0.04
    public static let stoppedAlpha: CGFloat = 0.15

    public static func alpha(at position: Int, phase: Int) -> CGFloat {
        pow(0.85, CGFloat((position + phase) % finCount))
    }

    public struct Fin: Equatable {
        public let start: CGPoint
        public let end: CGPoint
        public let lineWidth: CGFloat
        public let stepAngle: CGFloat
    }

    public static func fin(for size: CGSize) -> Fin {
        let length = min(size.width, size.height)
        return Fin(start: CGPoint(x: 0, y: 0.234375 * length), end: CGPoint(x: 0, y: 0.421875 * length), lineWidth: 0.0859375 * length, stepAngle: 2 * .pi / CGFloat(finCount))
    }
}
