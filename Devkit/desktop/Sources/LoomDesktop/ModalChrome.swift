import Foundation
import LoomCore

struct ModalChrome {
    struct Footer {
        let height: CGFloat
        let look: [String: Value]
    }

    struct Size {
        let width: CGFloat
        var isFixed = false
        var height: CGFloat?
        var least: CGFloat?
        var most: CGFloat?
        var reserved: CGFloat?

        func body(_ natural: CGFloat, in window: CGFloat, room: CGFloat) -> CGFloat? {
            if let height { return isFixed ? height : min(room, height) }
            guard least != nil || most != nil || reserved != nil else { return nil }
            return min(max(natural, least ?? 0), most ?? .infinity, max(1, reserved.map { window - $0 } ?? room))
        }
    }

    static let header: CGFloat = 56

    let content: Screen

    private func slot(_ key: String) -> Value? { content.meta(key)?.asString.flatMap { content.runtime.value(of: $0) } }

    private func value(_ key: String) -> Value? {
        if let value = slot(key + "State"), value != .null, value != "" { return value }
        return content.meta(key)
    }

    private func length(_ key: String) -> CGFloat? { value(key)?.asFiniteDouble.flatMap { $0 >= 0 ? CGFloat($0) : nil } }

    var title: String {
        let state = slot("titleState"), text = state?.fields?["text"]?.asString ?? ""
        guard text.isEmpty else { return text }
        return content.localized(state?.asString.flatMap { $0.isEmpty ? nil : $0 } ?? content.document.title)
    }

    var subtitle: String {
        content.meta("subtitleState") == nil ? content.meta("subtitle")?.asString.map(content.localized) ?? "" : slot("subtitleState")?.asString ?? ""
    }

    var closes: Bool { value("closeButton")?.isTruthy == true }

    var hasHeader: Bool {
        value("header")?.isTruthy ?? (closes || !content.document.title.isEmpty || ["titleState", "subtitle", "subtitleState", "rightButton"].contains { content.meta($0) != nil })
    }

    var inset: CGFloat { hasHeader ? length("headerContentInset") ?? 46 : 0 }
    var dims: Bool { content.meta("dim")?.isTruthy != false }

    var closable: Bool {
        guard let closable = content.meta("closable") else { return true }
        return closable.asString.map { content.runtime.value(of: $0)?.isTruthy ?? true } ?? closable.isTruthy
    }

    private var fill: Ink {
        guard let color = value("modalBackground"), color != .null else { return content.type.palette.ink(.token("background"), "background") }
        return content.type.palette.ink(ColorRef(color)) ?? .clear
    }

    var surface: Ink { content.meta("background")?.asString == "clear" ? fill : content.background }

    private var row: Value {
        let flows = content.meta("contentFlowsBehind")?.isTruthy != false, fill = fill
        guard fill.a > 0, !flows || content.meta("buttonShadow")?.isTruthy != true && content.meta("footerFade")?.isTruthy != false else { return .null }
        let colors = [flows ? surface : fill, fill].map(Card.hex)
        return colors.allSatisfy { $0 == Card.hex(surface) } ? .null : .list(colors)
    }

    var isBordered: Bool { value("border")?.isTruthy == true && surface.a > 0 }

    var right: Value {
        guard let button = slot("rightButton")?.fields, button["hidden"]?.isTruthy != true else { return .null }
        let title = button["title"]?.asString ?? "", image = title.isEmpty ? button["image"]?.asString ?? "" : ""
        guard !title.isEmpty || !image.isEmpty else { return .null }
        return .record(["title": .string(title), "image": .string(image), "label": .string(button["label"]?.asString.map(content.localized) ?? title)])
    }

    var size: Size {
        let isFixed = content.meta("size")?.asString == "fixed"
        let width = slot("modalWidthState")?.asFiniteDouble.flatMap { $0 > 0 ? CGFloat($0) : nil } ?? length("width").flatMap { $0 > 0 ? $0 : nil } ?? 340
        guard !isFixed else { return Size(width: width, isFixed: true, height: length("height") ?? 300) }
        return Size(width: max(280, width), height: length("fixedHeight"), least: length("minHeight"), most: length("maxHeight"), reserved: length("windowHeightInset"))
    }

    private var cancel: String {
        let key: String?
        switch slot("cancelButtonState") {
        case let .string(state)?: key = state
        case let state?: key = state.isTruthy ? content.meta("cancelButton")?.asString : nil
        case nil: key = content.meta("cancelButtonState") == nil ? content.meta("cancelButton")?.asString : nil
        }
        return key.map { $0.isEmpty ? "" : content.localized($0) } ?? ""
    }

    var footer: Footer? {
        guard let button = content.meta("button")?.asString else { return nil }
        let state = slot("buttonState")?.fields ?? [:], cancel = cancel, isLoading = state["loading"]?.isTruthy == true
        guard state["collapsed"]?.isTruthy != true else { return nil }
        let style = content.meta("cancelStyle")?.asString, isGlass = content.meta("buttonLayout")?.asString == "glass"
        let height = length("buttonHeight").flatMap { $0 > 0 ? $0 : nil } ?? 60
        return Footer(height: height, look: [
            "button": .string(content.localized(state["title"]?.asString ?? button)), "loading": .bool(isLoading), "hidden": .bool(state["hidden"]?.isTruthy == true),
            "enabled": .bool(!isLoading && (slot("buttonEnabled") ?? state["enabled"])?.isTruthy ?? true),
            "destructive": .bool(state["destructive"]?.isTruthy ?? (content.meta("buttonStyle")?.asString == "destructive")),
            "cancel": .string(cancel), "cancelInk": .string(style == "destructive" ? "red" : "accent"), "filled": .bool(style == "filled"),
            "leading": .bool(content.meta("cancelAlign")?.asString == "leading"), "footer": .double(Double(height)),
            "layout": .string(cancel.isEmpty ? "single" : isGlass ? "glass" : "plain"), "row": row,
        ])
    }
}
