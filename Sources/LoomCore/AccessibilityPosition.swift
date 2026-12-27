public struct LoomAccessibilityPosition: Equatable, Sendable {
    public let index: Int, count: Int

    public init?(_ value: Value) {
        guard let place = value.asList, place.count == 2, case let .int(index) = place[0], case let .int(count) = place[1],
              index > 0, index <= count, count <= Int(Int32.max) else { return nil }
        (self.index, self.count) = (index, count)
    }
}
