import CLoomBridge
import Foundation
import LoomCore

public struct LoomSwipeTracker: Equatable {
    public enum Direction: Equatable { case back, forward }
    public enum Phase: UInt8, Equatable { case began = 1, changed, committed, cancelled }

    private var state: LoomSwipeUpdate
    public var direction: Direction { state.back ? .back : .forward }
    public var distance: CGFloat { state.distance }
    public var velocity: CGFloat { state.velocity }
    public var phase: Phase { Phase(rawValue: state.phase) ?? .cancelled }
    public var moved: Bool { state.moved }

    public static func == (a: Self, b: Self) -> Bool {
        (a.direction, a.phase) == (b.direction, b.phase) && (a.distance, a.velocity, a.state.time) == (b.distance, b.velocity, b.state.time)
    }

    public static func isConsumed<Node: AnyObject>(at point: CGPoint, startingAt hit: Node?, parent: KeyPath<Node, Node?>) -> Bool {
        guard let hit else { return false }
        return sequence(first: hit, next: { $0[keyPath: parent] }).contains {
            ($0 as? LoomHorizontalScrollConsumer)?.consumesHorizontalScroll(atWindowPoint: point) == true
        }
    }

    public init?(_ event: LoomInputEvent, inverted: Bool) {
        guard event.eventKind == .scroll else { return nil }
        state = loom_nav_advance(.init(), UInt64(event.eventPhase.rawValue), event.scrollingDeltaX, event.scrollingDeltaY, event.timestamp, inverted, LoomNavigationStage.rightToLeft, 0, false)
        guard state.starts else { return nil }
    }

    public func advanced(by event: LoomInputEvent?, inverted: Bool, width: CGFloat, flings: Bool) -> Self? {
        let scroll = event?.eventKind == .scroll ? event : nil
        var result = self
        result.state = loom_nav_advance(state, UInt64(scroll?.eventPhase.rawValue ?? .max), Double(scroll?.scrollingDeltaX ?? 0), Double(scroll?.scrollingDeltaY ?? 0), scroll?.timestamp ?? 0, inverted, LoomNavigationStage.rightToLeft, width, flings)
        return result.state.phase == 0 ? nil : result
    }

    package mutating func resume(_ position: CGFloat, velocity: CGFloat, time: TimeInterval) {
        (state.distance, state.velocity, state.time, state.phase, state.moved) = (position, velocity, time, Phase.changed.rawValue, true)
    }

    public mutating func settle(at available: CGFloat) {
        if phase == .began || phase == .changed { state.distance = available }
    }
}
