import Foundation
import LoomCore
import LoomGeometry

extension CGRect {
    func inset(by p: Insets) -> CGRect {
        CGRect(x: minX + p.leading, y: minY + p.top, width: max(0, width - p.horizontal), height: max(0, height - p.vertical))
    }
}

protocol LoomHitPoseHost {
    static func localPose(_ e: Element) -> LoomTransform3D?
}

extension LoomHitPoseHost {
    static func poseCenter(_ e: Element) -> CGPoint {
        let box = e.insetsLayer && !e.style.flipsForRightToLeft ? e.frame.inset(by: e.style.padding) : e.frame
        let anchor = e.style.transformAnchor
        return CGPoint(x: box.minX + box.width * anchor.x, y: box.minY + box.height * anchor.y)
    }

    @inline(__always) static func isTranslation(_ t: LoomTransform3D) -> Bool {
        t.m11 == 1 && t.m12 == 0 && t.m21 == 0 && t.m22 == 1 && t.m14 == 0 && t.m24 == 0 && t.m44 == 1
    }

    static func pose(_ e: Element) -> CGAffineTransform? {
        guard let t = localPose(e) else { return nil }
        return affine(t, about: poseCenter(e))
    }

    static func affine(_ t: LoomTransform3D, about c: CGPoint) -> CGAffineTransform {
        if isTranslation(t) { return CGAffineTransform(translationX: t.m41, y: t.m42) }
        let m = CGAffineTransform(a: t.m11, b: t.m12, c: t.m21, d: t.m22, tx: t.m41, ty: t.m42)
        return CGAffineTransform(translationX: -c.x, y: -c.y).concatenating(m).concatenating(CGAffineTransform(translationX: c.x, y: c.y))
    }
}
