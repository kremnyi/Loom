import Foundation
import LoomCore

extension Document {
    func paths(to selected: [Bool]) -> [Bool] {
        var found = selected, grows = true
        while grows {
            grows = false
            for index in found.indices.reversed() where !found[index] && nodes[index].children.contains(where: { found[Int($0)] }) {
                (found[index], grows) = (true, true)
            }
        }
        return found
    }
}

final class Transitions {
    struct Pose {
        var opacity: Double
        var scale: Double
        var offset: CGPoint
    }

    private struct Held {
        var scroll: Element?
        var start = CGPoint.zero
        var place = CGPoint.zero
    }

    private struct Moving {
        let link: ElementLink
        var opacity = Track(1.0), scale = Track(1.0)
        var shifts: [Track<CGPoint>] = []
        var exit: Pace?
        var held = Held()

        mutating func shift(from start: CGPoint, to end: CGPoint, _ pace: Pace, at time: Double) {
            var track = Track(start)
            _ = track.aim(end, pace: pace, at: time)
            shifts.append(track)
        }

        func moves(at time: Double) -> Bool {
            if let exit { return !exit.isOver(at: time) }
            return opacity.moves(at: time) || scale.moves(at: time) || shifts.contains { $0.moves(at: time) }
        }

        func pose(at time: Double) -> Pose {
            var offset = held.place
            for shift in shifts {
                let value = shift.value(at: time)
                offset = CGPoint(x: offset.x + value.x, y: offset.y + value.y)
            }
            return Pose(opacity: max(0, min(1, opacity.value(at: time))), scale: max(0, scale.value(at: time)), offset: offset)
        }
    }

    private struct Leaving {
        let element: Element
        let host: Element
        let hostLink: ElementLink
        let followers: ArraySlice<Element>
    }

    private let isUsed: Bool
    private let swaps: [Bool]
    private var root: ElementLink?
    private var moving: [ObjectIdentifier: Moving] = [:]
    private var leaving: [Leaving] = []
    private var before: [ObjectIdentifier: [Element]] = [:]
    private var last: [ObjectIdentifier: [Element]] = [:]
    private var hosts: Set<ObjectIdentifier> = []
    private var arrived: [Element] = []
    private var former: [ObjectIdentifier: (parent: Element, children: [Element])] = [:]
    private var realized: [Element] = []
    private var seen: [ObjectIdentifier: Held] = [:]
    private var carried: [ObjectIdentifier: CGPoint] = [:]
    private var animation = 0.0
    var quiet = false
    private var time = 0.0
    private var screen: (size: CGSize, scale: CGFloat)?

    init(_ document: Document) {
        isUsed = document.uses(.transition)
        swaps = document.containerTransitionNodes
    }

    var isEmpty: Bool { moving.isEmpty }

    func flushed(_ result: UpdateResult, animation: Double) {
        realized += result.realizedRows
        self.animation = max(self.animation, animation)
        guard isUsed || self.animation > 0 else { return }
        arrived += result.changed.filter { $0.dirty.contains(.created) }
        for left in result.formerChildren {
            if former[ObjectIdentifier(left.parent)] == nil { former[ObjectIdentifier(left.parent)] = left }
            let scroll = Self.scroll(around: left.parent), start = way(of: scroll), held = Held(scroll: scroll, start: start, place: CGPoint(x: -start.x, y: -start.y))
            for e in left.children where e.parent == nil && (!left.parent.isLazy || left.parent.showsRow(e)) { seen[ObjectIdentifier(e)] = held }
        }
    }

    func carry(_ scroll: Element, by distance: CGPoint) {
        let way = way(of: scroll)
        carried[ObjectIdentifier(scroll)] = CGPoint(x: way.x + distance.x, y: way.y + distance.y)
    }

    func carried(before e: Element) -> CGPoint { moving[ObjectIdentifier(e)]?.held.start ?? .zero }

    private func way(of scroll: Element?) -> CGPoint { scroll.flatMap { carried[ObjectIdentifier($0)] } ?? .zero }

    private static func scroll(around parent: Element) -> Element? {
        let host = parent.kind.isTransparent ? parent.layoutParent : parent
        let outer = host.flatMap { sequence(first: $0, next: \.parent).first { $0.isLazy || $0.kind.isScroll } }
        return outer?.isLazy == true ? nil : outer
    }

    func begin(_ root: Element, size: CGSize, scale: CGFloat, at time: Double, rests: Bool, order: (Element) -> [Element]) {
        let still = rests || self.root !== root.link || screen.map { $0.size != size || $0.scale != scale } ?? true
        (self.root, self.time) = (root.link, time)
        screen = (size, scale)
        if !still, !arrived.isEmpty || !former.isEmpty { change(root) }
        for row in realized { row.dirty = [] }
        (arrived, former, realized, seen, animation, quiet) = ([], [:], [], [:], 0, false)
        if !moving.isEmpty { moving = moving.filter { $0.value.moves(at: time) } }
        leaving.removeAll { moving[ObjectIdentifier($0.element)] == nil || $0.hostLink !== $0.host.link }
        for e in leaving.map(\.element) {
            guard var held = moving[ObjectIdentifier(e)]?.held else { continue }
            let way = way(of: held.scroll)
            held.place = CGPoint(x: held.place.x + way.x, y: held.place.y + way.y)
            moving[ObjectIdentifier(e)]?.held = held
        }
        carried = [:]
        if !leaving.isEmpty || !hosts.isEmpty { arrange(order) }
    }

    func pose(_ e: Element) -> Pose? {
        guard !moving.isEmpty, let motion = moving[ObjectIdentifier(e)], motion.link === e.link else { return nil }
        return motion.pose(at: time)
    }

    func changes(_ e: Element) -> Bool { !isEmpty && (pose(e) != nil || hosts.contains(ObjectIdentifier(e))) }

    func drop(_ e: Element) { moving[ObjectIdentifier(e)] = nil }

    func leaving(before e: Element) -> [Element] { before.isEmpty ? [] : before[ObjectIdentifier(e)] ?? [] }

    func leaving(lastIn host: Element) -> [Element] { last.isEmpty ? [] : last[ObjectIdentifier(host)] ?? [] }

    private func arrange(_ order: (Element) -> [Element]) {
        var shown: [ObjectIdentifier: Set<ObjectIdentifier>] = [:], next: [ObjectIdentifier: ObjectIdentifier] = [:]
        let ghosts = leaving.sorted { $0.followers.startIndex < $1.followers.startIndex }
        for ghost in ghosts.reversed() {
            let host = ObjectIdentifier(ghost.host), present = shown[host] ?? Set(Self.drawn(in: ghost.host, order).map(ObjectIdentifier.init))
            shown[host] = present
            let follower = ghost.followers.lazy.map(ObjectIdentifier.init).first { present.contains($0) || next[$0] != nil }
            next[ObjectIdentifier(ghost.element)] = follower.map { next[$0] ?? $0 } ?? host
        }
        (before, last, hosts) = ([:], [:], Set(shown.keys))
        for ghost in ghosts {
            let host = ObjectIdentifier(ghost.host), view = next[ObjectIdentifier(ghost.element)] ?? host
            if view == host { last[host, default: []].append(ghost.element) } else { before[view, default: []].append(ghost.element) }
        }
    }

    private static func drawn(in host: Element, _ order: (Element) -> [Element]) -> [Element] {
        order(host).flatMap { $0.kind.isTransparent ? drawn(in: $0, order) : [$0] }
    }

    private static func plays(_ side: LoomTransition.Side) -> Bool {
        side.name != "none" && side.blurRadius == nil && !side.sinksBelowSiblings
    }

    private func change(_ root: Element) {
        var known = [ObjectIdentifier(root): !root.style.hidden]
        func isShown(_ e: Element) -> Bool {
            if let shown = known[ObjectIdentifier(e)] { return shown }
            let shown = !e.style.hidden && e.parent.map { $0.hostsChosenAlternative(e) && (!$0.isLazy || $0.showsRow(e)) && isShown($0) } == true
            known[ObjectIdentifier(e)] = shown
            return shown
        }
        if quiet { animation = 0 }
        var left: Set<ObjectIdentifier> = []
        for (parent, _) in former.values {
            let host = (parent.kind.isTransparent ? parent.layoutParent : parent) ?? root
            if !swaps.contains(host.node), left.insert(ObjectIdentifier(host)).inserted, isShown(host) { leave(host) }
        }
        guard !quiet else { return }
        for e in arrived where (animation > 0 || !e.style.transition.isEmpty) && e.needsLayer && !e.isRealizedRow && isShown(e) { enter(e) }
    }

    private func enter(_ e: Element) {
        guard let side = LoomTransition.entering(e, holdsLayer: \.needsLayer), Self.plays(side) else { return }
        let own = e.style.animationCurve, sideMotion = LoomSideMotion(side, animation: e.style.animation, curve: own)
        var motion = Moving(link: e.link)
        for track in LoomEntranceTrack.tracks(side, duration: sideMotion.duration, curve: own, animation: animation,
                                              outside: LoomEntranceTrack.outside(e.frame, containerWidth: e.layoutParent?.frame.width, mirrored: e.mirroredInParent)) {
            let pace = Pace(track.motion.curve(side: sideMotion.timing), from: time)
            switch track.property {
            case .opacity:
                motion.opacity = Track(Double(track.from))
                _ = motion.opacity.aim(1, pace: pace, at: time)
            case .scale:
                motion.scale = Track(Double(track.from))
                _ = motion.scale.aim(1, pace: pace, at: time)
            case .x: motion.shift(from: CGPoint(x: track.from, y: 0), to: .zero, pace, at: time)
            case .y: motion.shift(from: CGPoint(x: 0, y: track.from), to: .zero, pace, at: time)
            }
        }
        for shift in LoomSideShift.entering(side, size: e.frame.size, duration: sideMotion.duration, curve: own) {
            motion.shift(from: shift.offset, to: .zero, Pace(shift.motion.curve(side: sideMotion.timing), from: time), at: time)
        }
        if motion.moves(at: time) { moving[ObjectIdentifier(e)] = motion }
    }

    private func siblings(in parent: Element) -> [Element] {
        var views: [Element] = []
        func gather(_ parent: Element) {
            for e in former[ObjectIdentifier(parent)]?.children ?? parent.children where !e.style.hidden && (e.parent != nil || !parent.isLazy || seen[ObjectIdentifier(e)] != nil) {
                if e.kind.isTransparent, e.style.zIndex == 0 { gather(e) } else { views.append(e) }
            }
        }
        gather(parent)
        return views
    }

    private static func removedRoot(of e: Element, in host: Element) -> Element? {
        var root = e
        while let parent = root.parent {
            guard parent !== host else { return nil }
            root = parent
        }
        return root
    }

    private func leave(_ host: Element) {
        let views = Self.drawn(in: host) { Element.stackedByDepth(siblings(in: $0)) }
        for (index, e) in views.enumerated() where e.renderObject != nil && (e.renderObject as? Look)?.skipped != true && (host.kind != .fits || e.frame.size != .zero) {
            let id = ObjectIdentifier(e)
            guard let root = Self.removedRoot(of: e, in: host), var motion = departure(e, from: moving[id].flatMap { $0.link === e.link ? $0 : nil } ?? Moving(link: e.link), root: root) else { continue }
            motion.held = seen[ObjectIdentifier(root)] ?? Held()
            moving[id] = motion
            leaving.append(Leaving(element: e, host: host, hostLink: host.link, followers: views[(index + 1)...]))
        }
    }

    private func departure(_ e: Element, from shown: Moving, root: Element) -> Moving? {
        var motion = shown
        func fade(_ curve: LoomCurve) {
            let pace = Pace(curve, from: time)
            _ = motion.opacity.aim(0, pace: pace, at: time)
            motion.exit = pace
        }
        switch LoomExit(e, root: root, ownFade: root.style.ownFade, animation: animation) {
        case let .transition(side, owner)?:
            guard Self.plays(side) else { return nil }
            let sideMotion = LoomSideMotion(side, animation: owner.style.animation, curve: owner.style.animationCurve)
            if let shift = LoomSideShift.leaving(side, size: e.frame.size, duration: sideMotion.duration) {
                let pace = Pace(shift.motion.curve(side: sideMotion.timing), from: time)
                motion.shift(from: .zero, to: shift.offset, pace, at: time)
                motion.exit = pace
            }
            for track in LoomEntranceTrack.leaving(side, duration: sideMotion.duration) {
                let curve = track.motion.curve(side: sideMotion.timing)
                if track.property == .scale, let scale = track.to { _ = motion.scale.aim(Double(scale), curve, at: time) } else { fade(curve) }
            }
        case let .own(curve)?: fade(curve)
        case let .timed(duration)?: fade(LoomCurve(kind: .timing("linear"), duration: duration, delay: 0))
        case nil: return nil
        }
        return motion
    }
}

private extension [Bool] {
    func contains(_ node: Int32) -> Bool { indices.contains(Int(node)) && self[Int(node)] }
}
