import Foundation
import LoomCore

extension LoomSearchField {
    func loomClearFrame(in view: LoomView) -> CGRect? {
        guard let element = view.element(id: "search-clear"), !element.style.hidden else { return nil }
        let frame = view.rect(of: element)
        return frame.isEmpty ? nil : frame
    }

    func styleLayers(_ image: LoomPixelImage?) {
        layer.backgroundColor = isBare ? nil : style.background
        layer.cornerRadius = isBare ? 0 : style.cornerRadius
        placeholder.contents = isBare ? nil : image
        placeholder.contentsScale = scale
        icon.contents = isBare ? nil : style.searchImage
        icon.contentsScale = scale
        clear.contents = isBare ? nil : style.clearImage
        clear.contentsScale = scale
        styleInput(ink: style.textColor, title: style.placeholder)
        spinnerRun.stop()
        updateLoading()
        layoutParts(animated: false)
    }

    func updateSpinner() {
        let model = self.model, loading = model.showsSpinner
        spinner.isHidden = !loading
        clear.isHidden = !model.showsClear
        guard loading else {
            spinner.removeAnimation(forKey: "spin")
            spinner.contents = nil
            spinnerRun.stop()
            return
        }
        let color = style.textColor.inSRGB
        let key = LoomSpinnerKey(color: ImageLayer.colorKey(color), width: LoomSearchFieldLayout.spinnerSize.width, height: LoomSearchFieldLayout.spinnerSize.height, scale: scale)
        guard spinnerRun.restarts(key, isRunning: spinner.animation(forKey: "spin") != nil) else { return }
        spinner.contentsScale = scale
        guard let frames = SpinnerLayer.frames(key, color: color) else { return }
        spinner.spin(frames)
    }

    func layoutLayers(animated: Bool) {
        if layer.bounds.size != frame.size { layer.bounds = bounds }
        let layout = self.layout, h = layout.holderFrame
        icon.frame = layout.iconFrame
        placeholder.frame = layout.placeholderFrame
        let moves = holder.frame.minX != h.minX
        let slides = animated && moves
        let previousX = slides ? (holder.presentation()?.frame.minX ?? holder.frame.minX) : h.minX
        holder.frame = h
        clear.frame = layout.clearFrame(scale: scale)
        spinner.frame = layout.spinnerFrame
        placeParts()
        if slides {
            slideHolder(by: previousX - h.minX, editor: state == .focus)
        } else if moves {
            holder.removeAnimation(forKey: "search.slide")
        }
        if moves && (!animated || state == .none) {
            input?.layer?.removeAnimation(forKey: "search.slide")
        }
    }
}

extension LoomView {
    func searchField(at p: CGPoint) -> LoomSearchField? {
        guard searchFieldControls > 0, let e = uncoveredControl(.searchField, at: p) else { return nil }
        return (natives[ObjectIdentifier(e)] as? LoomSearchFieldControl)?.search
    }

    public func searchField(for e: Element) -> LoomSearchField? {
        (natives[ObjectIdentifier(e)] as? LoomSearchFieldControl)?.search
    }

    func searchFieldPoint(_ field: LoomSearchField, _ p: CGPoint) -> CGPoint {
        let host = field.host.map { convert(p, to: $0) } ?? p
        return CGPoint(x: host.x - field.frame.minX, y: host.y - field.frame.minY)
    }

    func searchFieldMouseDown(_ p: CGPoint) -> Bool {
        guard let field = searchField(at: p) else { return false }
        searchFieldTracking = field
        field.mouseDown(at: searchFieldPoint(field, p))
        return true
    }

    func searchFieldMouseUp(_ p: CGPoint) -> Bool {
        guard let field = searchFieldTracking else { return false }
        searchFieldTracking = nil
        field.mouseUp(at: searchFieldPoint(field, p))
        return true
    }
}

final class LoomSearchEditorControl: LoomNativeMotionControl, LoomHostProvider {
    let nativeHost: LoomHost
    private let resize: (CGSize) -> Void

    init(view: LoomHost, resize: @escaping (CGSize) -> Void) {
        nativeHost = view
        self.resize = resize
    }

    func update(_ element: Element, theme: LoomTheme, animated: Bool) {
        resize(element.frame.size)
    }

    func move(to frame: CGRect, curve: LoomCurve?) {
        nativeHost.slideDocument(to: frame, curve: curve)
    }
}
