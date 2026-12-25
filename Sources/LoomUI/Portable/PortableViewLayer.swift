#if LOOM_PORTABLE
import Foundation
import LoomCore
import LoomCoreAnimation
import LoomGeometry
import LoomNavigation

public final class LoomViewLayer: SimpleLayer {
    private unowned let view: LoomHostView

    fileprivate init(_ view: LoomHostView) {
        self.view = view
        super.init()
        keeper = view
        view.pose = { [weak self] in
            guard let self, self.runs != nil || self.keyframes != nil || self.press != nil || self.isConcealed || !self.placedTransform.isIdentity else { return nil }
            let transforms = self.runs?.pose.shows("transform") == true
            let own = self.restingFrame, moved = self.transformedFrame(around: transforms ? self.anchorPoint : .zero), played = self.keyframes?.pose, pressed = self.press?.pose ?? LoomLayerKeyframes.Pose()
            let grown = transforms ? self.shownScale : played?.scale ?? CGSize(width: 1, height: 1), opacity = self.isConcealed ? 0 : self.playedOpacity
            let offset = CGPoint(x: moved.midX - own.midX + (played?.offset.x ?? 0) + pressed.offset.x, y: moved.midY - own.midY + (played?.offset.y ?? 0) + pressed.offset.y)
            let scale = CGSize(width: grown.width * pressed.scale.width, height: grown.height * pressed.scale.height)
            guard let followed = self.runs?.pose.followed?.transform else { return (opacity, offset, scale) }
            let center = LoomPoint(x: own.midX + offset.x, y: own.midY + offset.y).applying(followed)
            return (opacity, CGPoint(x: center.x - own.midX, y: center.y - own.midY), CGSize(width: scale.width * abs(followed.a), height: scale.height * abs(followed.d)))
        }
        view.windowChanged = { [weak self] in self?.syncHost() }
        syncHost()
    }

    fileprivate private(set) var press: LoomLayerKeyframes?

    fileprivate func play(_ change: LoomPressScale, backingScale: CGFloat) {
        press?.cut()
        let ends = change.transforms(size: bounds.size, anchor: CGPoint(x: 0.5, y: 0.5), backingScale: backingScale), duration = LoomPressFeedback.springDuration
        let player = LoomLayerKeyframes(for: duration, holds: change.to != 1, { elapsed in
            let rest = elapsed < duration ? CGFloat(LoomPressFeedback.springCurve.remaining(at: elapsed)) : 0
            func shown(_ part: (LoomTransform3D) -> CGFloat) -> CGFloat { part(ends.to) + (part(ends.from) - part(ends.to)) * rest }
            return LoomLayerKeyframes.Pose(offset: CGPoint(x: shown(\.m41), y: shown(\.m42)), scale: CGSize(width: shown(\.m11), height: shown(\.m22)))
        }, completion: nil, changed: { [weak self] in self?.redraw() }, ended: { [weak self] in
            self?.press = nil
            self?.redraw()
        })
        press = player
        LoomHostMotion.play(player)
    }

    private func syncHost() { shownIn = view.window == nil ? nil : view }

    public override var opacity: Float { get { Float(view.alphaValue) } set { view.alphaValue = CGFloat(newValue) } }
    public override var masksToBounds: Bool { get { view.masksToBounds } set { view.masksToBounds = newValue } }
    public override var cornerRadius: CGFloat { get { view.cornerRadius } set { view.cornerRadius = newValue } }
    public override var maskedCorners: CACornerMask { get { view.maskedCorners } set { view.maskedCorners = newValue } }
    public override var isHidden: Bool { get { view.isHidden } set { view.isHidden = newValue } }
    public override var backgroundColor: LoomColor? { get { view.backgroundColor } set { view.backgroundColor = newValue ?? .clear } }
    public override var bounds: CGRect { get { view.bounds } set { view.setFrameSize(newValue.size) } }

    public override var position: CGPoint {
        get { CGPoint(x: view.frame.minX + anchorPoint.x * view.frame.width, y: view.frame.minY + anchorPoint.y * view.frame.height) }
        set { view.setFrameOrigin(CGPoint(x: newValue.x - anchorPoint.x * view.frame.width, y: newValue.y - anchorPoint.y * view.frame.height)) }
    }

    override var slid: CGPoint? { view.slid }
    override var restingFrame: CGRect { CGRect(origin: view.frame.origin, size: loomMutant == 4 ? view.frame.size : view.playedFrame.size) }
    override var faded: Double? { view.isFading ? view.shownOpacity : nil }

    public override func animateAlpha(from: CGFloat, to: CGFloat, duration: Double, timingFunction: LoomStageCurve = .easeOut, removeOnCompletion: Bool = true, completion: ((Bool) -> Void)? = nil) {
        runs?.remove("opacity")
        view.showFade(from: Double(from), to: Double(to), LoomAnimationTiming(kind: timingFunction.kind, duration: duration, delay: 0)) { [weak self] finished in
            if finished, !removeOnCompletion { self?.opacity = Float(to) }
            completion?(finished)
        }
    }

    public override func animatePosition(from: CGPoint, to: CGPoint, duration: Double, timingFunction: LoomStageCurve = .easeOut, completion: ((Bool) -> Void)? = nil) {
        runs?.remove("position")
        view.slide(from: CGPoint(x: from.x - to.x, y: from.y - to.y), LoomAnimationTiming(kind: timingFunction.kind, duration: duration, delay: 0), completion: completion)
    }

    override func stopOwnMotion(forKey key: String) {
        switch key {
        case "position": view.stopSliding()
        case "bounds": if loomMutant != 18 { view.stopGrowing() }
        case "opacity": view.stopFading()
        default: break
        }
    }

    override func redraw() { if view.window != nil { LoomHostMotion.requestFrame() } }
}

@_spi(LoomDesktop) public extension LoomView {
    private var pressPose: LoomLayerKeyframes.Pose? { (backing as? LoomViewLayer)?.press?.pose }

    var pressScale: CGFloat { pressPose?.scale.width ?? 1 }

    func press(_ change: LoomPressScale) { (layer as? LoomViewLayer)?.play(change, backingScale: window?.backingScaleFactor ?? 1) }

    func placeBeforePress(_ point: CGPoint) -> CGPoint {
        guard let press = pressPose else { return point }
        let middle = CGPoint(x: bounds.midX, y: bounds.midY)
        return CGPoint(x: middle.x + (point.x - middle.x) * press.scale.width + press.offset.x, y: middle.y + (point.y - middle.y) * press.scale.height + press.offset.y)
    }
}

public extension LoomHostView {
    var layer: SimpleLayer? {
        if let hosted = (self as? LoomLayerView)?.hosted { return hosted }
        if let known = backing as? LoomViewLayer { return known }
        let layer = LoomViewLayer(self)
        backing = layer
        return layer
    }

    var wantsLayer: Bool {
        get { self is LoomView || backing is LoomViewLayer || (self as? LoomLayerView)?.hosted != nil }
        set { if newValue { _ = layer } }
    }

    var paintedSubviews: [LoomHostView] { inPaintOrder(subviews) { ($0.backing as? LoomViewLayer)?.zPosition ?? 0 } }

    var paintedOverlays: [SimpleLayer] { (backing as? LoomViewLayer)?.paintedSublayers ?? [] }

    var paintedPicture: (image: LoomPixelImage, frame: CGRect, tint: LoomColor?)? {
        guard let layer = backing as? LoomViewLayer, layer.picture != nil else { return nil }
        return layer.paintedPicture
    }

    var contentsFade: LoomContentsFade? { (backing as? LoomViewLayer)?.contentsFade }

    var isAnimatingKeyframes: Bool { (backing as? LoomViewLayer)?.keyframes != nil }

    var shownViewport: CGRect? {
        let posed = (backing as? LoomViewLayer)?.runs?.pose.followed?.viewport
        guard posed == nil, clipLag == nil, let slid, let document = superview as? LoomView, let element = document.element(mounting: self) else { return lagging(posed ?? viewport) }
        return document.viewport(of: element, inStrips: self is LoomLayerView || document.slots?.clipsToScrollViewport(element) == true, slid: slid)
    }

    private func lagging(_ viewport: CGRect?) -> CGRect? {
        guard let viewport, let lag = clipLag, let travel, let longest = lag.travel.indices.max(by: { abs(lag.travel[$0]) < abs(lag.travel[$1]) }) else { return viewport }
        let along = travel[longest] / lag.travel[longest], part = along.isFinite ? along : 0
        return CGRect(x: viewport.minX + lag.offset.x * part, y: viewport.minY + lag.offset.y * part,
                      width: max(0, viewport.width + lag.growth.width * part), height: max(0, viewport.height + lag.growth.height * part))
    }
}

extension LoomHostView {
    func stopFollowing() {
        let known: SimpleLayer? = (self as? LoomLayerView)?.hosted ?? (backing as? LoomViewLayer)
        for key in [LoomFollowedKeyframes.key, LoomFollowedKeyframes.fadeKey] { known?.removeAnimation(forKey: key) }
    }

    func glide(_ slides: Bool = true, _ move: () -> Void) {
        let left = lagging(viewport), posed = pose
        pose = nil
        move()
        pose = pose ?? posed
        guard slides, clipLag == nil, let left, let viewport, let travel else { return }
        clipLag = (CGPoint(x: left.minX - viewport.minX, y: left.minY - viewport.minY), CGSize(width: left.width - viewport.width, height: left.height - viewport.height), travel)
    }
}
#endif
