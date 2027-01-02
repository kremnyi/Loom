import Foundation
import LoomCore
import LoomCoreAnimation
import LoomGeometry

package struct LoomHostedStamp: Equatable {
    let style: UInt32
    let theme: Int
    let size: CGSize
    var listRow: ObjectIdentifier? = nil
}

struct LoomHostedRefresh {
    let isStale: Bool
    let resizeOnly: Bool

    func updates(place: CGRect?, last: @autoclosure () -> CGRect?) -> Bool {
        if isStale { return true }
        if resizeOnly { return false }
        guard let place else { return true }
        return last() != place
    }
}

enum LoomHostedMove: Equatable {
    case stay
    case place
    case follow(LoomCurve?)
    case transition(Double)
    case ease(Double)

    static func next(moved: Bool, created: Bool, takesCurve: @autoclosure () -> Bool, holdsStill: Bool, animation: Double, flushCurve: LoomCurve?,
                     transitionCurve: @autoclosure () -> LoomCurve?, transitionDuration: @autoclosure () -> Double?) -> LoomHostedMove {
        guard moved else { return .stay }
        if takesCurve() {
            if created || holdsStill { return .follow(nil) }
            if animation > 0 { return .follow(flushCurve ?? LoomCurve(kind: .timing("easeOut"), duration: animation, delay: 0)) }
            return .follow(transitionCurve())
        }
        if created { return .place }
        if animation > 0 { return flushCurve.map { .follow($0) } ?? .ease(animation) }
        if animation == 0, let duration = transitionDuration() { return .transition(duration) }
        return .place
    }

    var followPause: Double? {
        switch self {
        case .stay, .place: return nil
        case let .follow(curve): return curve.map { $0.duration + $0.delay }
        case let .transition(duration), let .ease(duration): return duration
        }
    }
}

struct LoomHostedEntrance {
    let isCommitted: Bool
    let isSuppressed: Bool
    let isQuiet: Bool
    let holdsStill: Bool

    func plays(created: Bool, wasAdopted: @autoclosure () -> Bool, isShown: @autoclosure () -> Bool, wasLive: @autoclosure () -> Bool, isShared: @autoclosure () -> Bool) -> Bool {
        guard created, isCommitted, !isSuppressed, !isQuiet, !holdsStill else { return false }
        return !wasAdopted() && isShown() && !wasLive() && !isShared()
    }

    func leaves(isShown: @autoclosure () -> Bool) -> Bool { isCommitted && !isQuiet && !holdsStill && isShown() }
}
