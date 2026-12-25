import Foundation

public struct LoomGlassWaveShapes {
    public private(set) var model: LoomGlassWaveModel?
    public private(set) var disc: LoomGlassDiscModel?
    private var heard: Double?

    public init() {}

    public static func step(_ seconds: Double) -> Double {
        seconds > 0 ? min(0.05, seconds) : 1 / 60
    }

    @discardableResult
    public mutating func configure(_ next: LoomGlassWaveSpec, after previous: LoomGlassWaveSpec) -> Bool {
        let restarts = model == nil || next.seed != previous.seed || next.crests != previous.crests
        if restarts {
            model = LoomGlassWaveModel(crests: next.crests, seed: next.seed)
            heard = nil
        }
        if next.disc == nil {
            disc = nil
        } else if disc == nil || restarts {
            disc = LoomGlassDiscModel(seed: next.seed)
        }
        disc?.setActive(next.animated)
        return restarts
    }

    public mutating func hear(_ level: Double, of spec: LoomGlassWaveSpec) {
        guard level != heard else { return }
        heard = level
        let share = CGFloat(level) / spec.maxLevel
        model?.setLevel(share)
        disc?.setLevel(share)
    }

    public func moves(_ spec: LoomGlassWaveSpec, reducesMotion: @autoclosure () -> Bool, appActive: @autoclosure () -> Bool) -> Bool {
        guard !spec.flat, !reducesMotion() else { return false }
        return disc.map { !$0.settled } ?? (spec.animated && appActive())
    }

    public mutating func advance(by seconds: Double) {
        if disc != nil { disc?.advance(by: CGFloat(seconds)) } else { model?.advance(by: CGFloat(seconds)) }
    }

    public func parameters(width: CGFloat, spec: LoomGlassWaveSpec) -> [Float]? {
        if let disc, let side = spec.disc { return disc.parameters(disc: side, flat: spec.flat) }
        return model?.parameters(width: width, spec: spec)
    }
}
