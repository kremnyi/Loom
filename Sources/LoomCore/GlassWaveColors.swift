public struct LoomGlassWaveColors<Color: Equatable, Shown> {
    public private(set) var palette: [Color] = []
    public private(set) var shown: [Shown] = []
    private var fade: (from: [Shown], elapsed: Double)?

    public init() {}

    public var isFading: Bool { fade != nil }
    private var duration: Double { 0.3 }

    @discardableResult
    public mutating func change(to next: [Color], fades: Bool) -> Bool {
        guard next != palette else { return false }
        palette = next
        fade = fades && !shown.isEmpty ? (shown, 0) : nil
        return true
    }

    public mutating func advance(by seconds: Double) {
        guard let (from, elapsed) = fade else { return }
        fade = elapsed + seconds >= duration ? nil : (from, elapsed + seconds)
    }

    public mutating func show(_ target: [Shown], mix: (Shown, Shown, Double) -> Shown) {
        shown = fade.map { from, elapsed in zip(from, target).map { mix($0, $1, elapsed / duration) } } ?? target
    }
}
