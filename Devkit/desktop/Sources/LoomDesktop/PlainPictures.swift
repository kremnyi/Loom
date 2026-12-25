import CLoomHost
import Foundation
import LoomCore

struct PlainPicture {
    let art: Images.Art?
    let size: CGSize
    var owner: OwnedDerivedImage?
}

extension Painter {
    func drawsPlainPicture(_ e: Element, _ face: ShownContent.Face, _ c: Canvas, _ rect: CGRect, _ radii: Radii) -> Bool {
        guard let plain = images.plainPicture(face.name) else { return false }
        let s = e.style, ink = palette.ink(foreground(e), "accent")
        let tint = face.tint ?? (s.originalColors ? nil : s.linearGray ? Ink(rgba: LoomLinearGray.rgba(ink.packed)) : ink)
        let keepsSize = LoomSymbolStyle.style(from: s.symbol, isSymbol: Images.isSymbol(face.name)).map { $0.size > 0 } ?? false
        let place = LoomSymbolStyle.drawRect(natural: plain.size, in: rect.size, shrinkOnly: keepsSize).offsetBy(dx: rect.minX, dy: rect.minY)
        func paint(_ c: Canvas) {
            switch plain.art.map({ s.linearGray && tint == nil ? images.gray($0, of: face.name) : $0 }) {
            case let .vector(vector, _)?: c.vector(vector, place, current: Ink(0, 0, 0), tint: tint)
            case let .bitmap(id, _)?: _ = c.image(recorded(sampled(id, LoomImageSampling(s.sampling), c, place)), place, picture: place, Radii(), time: time, tint: tint)
            case nil: break
            }
        }
        if !radii.isZero, LoomImagePlacement(s.contentMode)?.clips == true { c.clipping(rect, radii, paint) } else { paint(c) }
        return true
    }
}
