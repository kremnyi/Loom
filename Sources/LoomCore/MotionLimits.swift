public struct LoomMotionLimits: Equatable {
    public let duration: Double
    public let repeats: Float

    public init(duration: Double, repeats: Float) {
        self.duration = duration
        self.repeats = repeats
    }

    public static let untrusted = LoomMotionLimits(duration: 10, repeats: 100)
    public static let trusted = LoomMotionLimits(duration: 600, repeats: .infinity)

    public static func of(_ trust: LoomTrust) -> LoomMotionLimits { trust == .untrusted ? untrusted : trusted }

    public func seconds(_ seconds: Double) -> Double { min(seconds, duration) }

    public func begin(_ seconds: Double) -> Double { min(max(0, seconds), duration) }

    public func limited(_ frames: LoomKeyframes) -> LoomKeyframes {
        var limited = frames
        limited.duration = min(frames.duration, duration)
        limited.delay = min(frames.delay, duration)
        limited.settle = min(frames.settle, duration)
        limited.repeatCount = min(frames.repeatCount, repeats)
        return limited
    }

    public func limited(_ curve: LoomCurve) -> LoomCurve {
        guard case let .spring(mass, stiffness, damping, 0) = curve.kind, curve.playingDuration > duration, curve.playingDuration < Double(Float.greatestFiniteMagnitude) else { return curve }
        var cut = curve
        cut.kind = .spring(mass: mass, stiffness: stiffness, damping: damping, springDuration: duration)
        cut.duration = duration
        return cut
    }
}
