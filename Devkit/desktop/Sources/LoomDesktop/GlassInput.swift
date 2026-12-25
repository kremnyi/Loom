import CLoomHost
import Foundation
import LoomCore

extension Screen {
    func segmentFrames(of e: Element) -> [CGRect] { painter.segmentFrames(of: e) }

    func pressGlass(_ e: Element, _ p: CGPoint) {
        guard painter.glass.enabled, ![.segments, .chart, .chartLegend].contains(e.kind), case let .glass(target) = LoomGlassTouchPlan.answer(to: e),
              let local = local(p, in: target) else { return }
        let id = ObjectIdentifier(target)
        if let held = painter.swells[id], held.element === target {
            held.press.press(at: local, time: GlassClock.now())
        } else {
            painter.swells[id] = PressGlass(target, at: local)
        }
        pressingGlass = target
        loom_host_redraw()
    }

    func dragGlass(_ p: CGPoint) -> Bool {
        if let e = segmenting, let control = painter.glassControl(e), let at = local(p, in: e) {
            control.drag(at)
            return true
        }
        if let e = pressingGlass, let held = painter.swells[ObjectIdentifier(e)], let at = local(p, in: e) {
            held.press.drag(to: at, time: GlassClock.now())
            loom_host_redraw()
        }
        dragToggle(p)
        return false
    }

    func releaseGlass(_ p: CGPoint, modifiers: UInt32) -> Bool {
        if let e = pressingGlass, let held = painter.swells[ObjectIdentifier(e)] {
            held.press.endPress(at: local(p, in: e) ?? held.press.pointer, time: GlassClock.now())
        }
        pressingGlass = nil
        if let e = segmenting {
            segmenting = nil
            if let index = painter.glassControl(e)?.release(releasePoint(p, on: e)) { pick(e, index) }
            return true
        }
        return releaseToggle(p, modifiers: modifiers)
    }

    func releasePoint(_ p: CGPoint, on e: Element) -> CGPoint? {
        fieldIsVisible(e) && !e.style.disabled && !isBusy(e) ? local(p, in: e) : nil
    }

    func cancelGlass() {
        for child in nested.values { child.cancelGlass() }
        if let e = pressingGlass, let held = painter.swells[ObjectIdentifier(e)] {
            held.press.endPress(at: held.press.pointer, time: GlassClock.now())
        }
        if let e = segmenting { painter.glassControl(e)?.cancel() }
        if painter.toggleDrag?.motion.isDragged == true { painter.pressed = nil }
        var dropped = dropToggle()
        for thumb in painter.stepThumbs.values where thumb.state.lifted && thumb.lens.isInstalled { (thumb.lens, dropped) = (ThumbLens(), true) }
        if pressingGlass != nil || segmenting != nil || dropped { loom_host_redraw() }
        pressingGlass = nil
        segmenting = nil
    }

    func hoverSegments(_ p: CGPoint?, top: Element?) -> Bool {
        guard painter.glass.enabled else { return false }
        var changed = false
        let next = top.flatMap { painter.glassControl($0) == nil ? nil : $0 }
        if let old = hoveredSegments, old !== next, painter.glassControl(old)?.hover(nil) == true { changed = true }
        hoveredSegments = next
        if let next, let p, let at = local(p, in: next), painter.glassControl(next)?.hover(at) == true { changed = true }
        return changed
    }
}
