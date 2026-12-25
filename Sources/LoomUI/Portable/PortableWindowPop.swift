#if LOOM_PORTABLE
import Foundation
import LoomCore
import LoomNavigation

public enum LoomWindowPop {
    public static let scale = WindowPopScale.away
    package static let key = "loom.windowPop"
    package static let fadeKey = "loom.windowPop.fade"
    package static let waitKey = "loom.windowPop.wait"
    package static var reducesMotion: () -> Bool = { LoomView.input.reducesMotion }
    private static let motion = WindowPopMotion<LoomPresentedWindow>()

    public static func show(_ window: LoomPresentedWindow, content: LoomHostView?, fade: Double = LoomWindowPopTiming.fade, scaleDuration: Double = LoomWindowPopTiming.scale) {
        motion.show(window, content: content, fade: fade, scale: scaleDuration)
    }

    public static func hide(_ window: LoomPresentedWindow, content: LoomHostView?, duration: Double = LoomWindowPopTiming.hide, completion: (() -> Void)? = nil) {
        motion.hide(window, content: content, duration: duration, completion: completion)
    }
}

private extension SimpleLayer {
    func isPlaying(_ key: String) -> Bool { animationKeys()?.contains(key) == true }
}

private final class WindowPopStart: LoomHostMotionPlayer {
    private(set) weak var movesIn: LoomHostWindow?
    let isWaiting = true
    private let play: () -> Void

    init(in window: LoomPresentedWindow, _ play: @escaping () -> Void) { (movesIn, self.play) = (window, play) }

    func advance(to _: TimeInterval) -> Bool {
        guard let window = movesIn as? LoomPresentedWindow, window.root.layer?.isPlaying(LoomWindowPop.waitKey) == true else { return false }
        guard window.system?.isOpen(window) != false else { return true }
        play()
        return false
    }
}

extension LoomPresentedWindow: WindowPopHost {
    package func startPop(_ content: LoomHostView?) {
        guard let layer = root.layer, !layer.isPlaying(LoomWindowPop.fadeKey), content?.layer?.isPlaying(LoomWindowPop.key) != true else { return }
        layer.apply(.timed(.named("linear"), duration: 0, delay: 0), keyPath: "opacity", from: 0, to: 0, key: LoomWindowPop.waitKey, removeOnCompletion: false)
    }

    package func whenOpen(_ play: @escaping () -> Void) {
        guard system?.isOpen(self) == false else { return play() }
        LoomHostMotion.play(WindowPopStart(in: self, play))
    }

    package func scalePop(_ content: LoomHostView, hiding: Bool, _ curve: LoomCurve) {
        guard let layer = content.layer,
              let pop = WindowPopScale(hiding: hiding, reducesMotion: LoomWindowPop.reducesMotion(), size: content.frame.size, anchor: layer.anchorPoint, scale: backingScaleFactor) else { return }
        layer.apply(curve, keyPath: "transform", from: layer.isPlaying(LoomWindowPop.key) ? nil : pop.from, to: pop.to, key: LoomWindowPop.key, removeOnCompletion: !pop.holds)
    }

    package func fadePop(to opacity: CGFloat, _ timing: LoomTiming, duration: Double, completion: @escaping () -> Void) {
        root.layer?.apply(.timed(timing, duration: duration, delay: 0), keyPath: "opacity", to: opacity, key: LoomWindowPop.fadeKey, removeOnCompletion: opacity == 1) { _ in LoomHostMotion.later(0, completion) }
        root.layer?.removeAnimation(forKey: LoomWindowPop.waitKey)
    }

    package func endPop(_ content: LoomHostView?) {
        root.layer?.removeAnimation(forKey: LoomWindowPop.fadeKey)
        content?.layer?.removeAnimation(forKey: LoomWindowPop.key)
    }
}
#endif
