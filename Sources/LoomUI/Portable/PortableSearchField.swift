import Foundation
import LoomCore
#if LOOM_PORTABLE
import LoomLayoutPlans
import LoomNavigation

typealias LoomSearchEditor = AnyObject
#else
import LoomCoreAnimationCA
#endif

public class LoomSearchField: LoomSearchEditor {
    public typealias State = LoomSearchFieldState
    public typealias Snapshot = LoomSearchFieldSnapshot

    public struct Style {
        public var background: LoomColor
        public var searchImage: LoomPixelImage
        public var clearImage: LoomPixelImage
        public var placeholder: String
        public var textColor: LoomColor
        public var placeholderColor: LoomColor
        public var font: LoomFont
        public var cornerRadius: CGFloat
        public var imageScale: CGFloat

        public init(background: LoomColor, searchImage: LoomPixelImage, clearImage: LoomPixelImage, placeholder: String, textColor: LoomColor, placeholderColor: LoomColor, font: LoomFont = .systemFont(ofSize: 13), cornerRadius: CGFloat = 15, imageScale: CGFloat = 2) {
            (self.background, self.searchImage, self.clearImage, self.placeholder) = (background, searchImage, clearImage, placeholder)
            (self.textColor, self.placeholderColor, self.font, self.cornerRadius, self.imageScale) = (textColor, placeholderColor, font, cornerRadius, imageScale)
        }
    }

    public private(set) var state: State = .none
    public var onState: ((State, String?, Bool) -> Void)?
    public var onText: ((String) -> Void)?
    public var onResponder: ((Bool) -> Void)?
    public var onSnapshot: ((Snapshot) -> Void)?
    public var onEditCommand: ((LoomFieldCommand) -> Bool)?
    public var onCancel: (() -> Void)?
    public var onWindowDeparture: (() -> Void)?
    public private(set) var snapshot = Snapshot(state: .none, query: "", responder: false)

    public var isLoading = false {
        didSet { if isLoading != oldValue { updateLoading() } }
    }

    public private(set) var isResponder = false
    public var isLeftOriented = false {
        didSet { if isLeftOriented != oldValue { layoutParts(animated: false) } }
    }

    public var style: Style {
        didSet { applyStyle() }
    }

    public var isEmpty: Bool { query.isEmpty && !hasTokens }
    public var hasTokens = false

    private weak var loomPresentation: LoomView?
    private var loomImages: LoomSearchImages?
    private var chrome = LoomSearchChromeState()
    private var loomStateChanging = false
    private var loomEditorPolicy: LoomRuntime?

    public var tokensWidth: CGFloat = 0 {
        didSet { if tokensWidth != oldValue { layoutParts(animated: false) } }
    }

    public var isClearHidden = false {
        didSet { if isClearHidden != oldValue { updateLoading() } }
    }

    public var bareInsets: LoomSearchFieldLayout.BareInsets? {
        didSet {
            guard bareInsets != oldValue else { return }
            if (bareInsets == nil) != (oldValue == nil) { applyStyle() } else { layoutParts(animated: false) }
        }
    }

    private var placeholderSize = CGSize.zero
    private var searchImageSize: CGSize { imageSize(style.searchImage) }
    private var clearSize: CGSize { imageSize(style.clearImage) }
    private var lock = false
    private var becoming = false

#if LOOM_PORTABLE
    private final class Editor: LoomNativeControl {
        let view: LoomView
        var mountHost: LoomHost { view }
        init(_ view: LoomView) { self.view = view }
        func update(_ element: Element, theme: LoomTheme, animated: Bool) { view.theme = theme }
    }

    public var onScroll: ((LoomInputEvent) -> Void)?
    public var clearAccessibilityLabel: String?
    public var isEnabled = true {
        didSet { if !isEnabled, isResponder { window?.makeFirstResponder(nil) } }
    }
    public private(set) var query = ""
    public var window: LoomViewWindow? { loomPresentation?.window }
    public var textInput: LoomFocusTarget? { editor.view.firstTextInputResponder() }
    private lazy var editor = makeEditor()
    private var focusObservation: NSObjectProtocol?
    private let frame: CGRect

    private let editorOnly = true
    private var bounds: CGRect { loomPresentation?.bounds ?? frame }
    private var spinnerColor: LoomColor { style.textColor }
    public init(frame: CGRect, style: Style, editorOnly: Bool = true) {
        (self.style, self.frame) = (style, frame)
    }

    init(unstyled style: Style) { (self.style, frame) = (style, .zero) }

    private func makeEditor() -> Editor {
        let context = LoomUIContext(theme: .light, localize: { [weak self] in self?.loomPresentation?.context.localize($0) ?? $0 }, nativeControls: [.textField])
        let view = LoomView(document: LoomPlans.search, context: context, trust: .app, rendersInitially: false)
        view.backgroundToken = "clear"
        view.textFieldInset = 3
        view.onUpdate = { [weak self] _ in self?.textChanged() }
        view.onHostFieldCommand = { [weak self] in self?.takes($0) ?? false }
        return Editor(view)
    }

    deinit { focusObservation.map(NotificationCenter.default.removeObserver) }

    private func follow(_ window: LoomViewWindow?) {
        focusObservation.map(NotificationCenter.default.removeObserver)
        focusObservation = nil
        guard let window else { return }
        focusObservation = NotificationCenter.default.observe(LoomViewWindow.didChangeFocusNotification, of: window) { [weak self, weak window] in
            guard let self else { return }
            let focused = (window?.focusTarget as? LoomViewInput)?.view === editor.view
            focusChanged(focused)
        }
    }
    private var scale: CGFloat { window?.backingScaleFactor ?? 2 }
    private func focusInput() { textInput.map { _ = window?.makeFirstResponder($0) } }

    private func takes(_ command: LoomFieldCommand) -> Bool {
        if onEditCommand?(command) == true { return true }
        guard command == .cancel else { return false }
        setString("")
        focus()
        return true
    }

    private func textChanged() {
        let text = editor.view.runtime.value(of: "query")?.asString ?? ""
        guard text != query else { return }
        if query.isEmpty, !accepts(LoomSearchFieldReplacement(text, range: NSRange(location: 0, length: 0), fieldIsEmpty: true)) {
            fillInput("")
            return
        }
        query = text
        reportText()
        layoutParts(animated: false)
    }

    private func fillInput(_ string: String) {
        query = string
        editor.view.runtime.set("query", .string(string))
        editor.view.updateNow()
    }

    public func setString(_ string: String) {
        if string.isEmpty, query.isEmpty, loomPresentation == nil { return }
        fillInput(LoomSearchFieldText.singleLine(string))
        reportText()
        layoutParts(animated: false)
    }

    public func requestCancel() { handleCancel() }
#else
    public var query: String { text }
    private var loomEditor: LoomSearchEditorControl?
    public override func frameChanged(from old: CGRect) {
        if frame.size != old.size { layoutParts(animated: false) } else { placeParts() }
    }

    public convenience init(frame: CGRect, style: Style) {
        self.init(frame: frame, style: style, editorOnly: false)
    }

    public init(frame: CGRect, style: Style, editorOnly: Bool) {
        self.style = style
        super.init(frame: frame, editorOnly: editorOnly)
        setup = { [unowned self] in
            Setup(frame: editorOnly ? .zero : hostRect(inputFrame), font: self.style.font, ink: self.style.textColor, title: self.style.placeholder,
                  hidden: !editorOnly && state != .focus)
        }
        bidi = { storage, range in
            TextKitLayout.bidiLine(storage, range: range, full: range).map { line in
                (line.rightToLeftBase, { line.neighbor(of: $0, right: $1, text: storage.string as NSString) })
            }
        }
        if !editorOnly { applyStyle() }
    }

    public override func backingPropertiesChanged() { applyStyle() }

    var scale: CGFloat { window?.loomRasterScale ?? LoomMenuScreen.main?.scale ?? 2 }

    var spinnerRun = LoomSpinnerRun()

    var spinnerFrame: CGRect { layout.spinnerFrame }

    func clearFrame(scale: CGFloat) -> CGRect { layout.clearFrame(scale: scale) }
    public override var inputFrame: CGRect { layout.inputFrame }

    private var spinnerColor: LoomColor { style.textColor.inSRGB }
    public override func editorFocused(_ focused: Bool) { focusChanged(focused) }
    public func setString(_ string: String) {
        if string.isEmpty, input == nil { return }
        fillInput(LoomSearchFieldText.singleLine(string))
    }

    public override func requestCancel() { handleCancel() }

    public override func editorAccepts(_ string: String?, in range: NSRange, isEmpty: Bool) -> Bool {
        accepts(LoomSearchFieldReplacement(string, range: range, fieldIsEmpty: isEmpty))
    }

    public override func editorChanged() {
        guard let input else { return }
        if !input.hasMarkedText(), let storage = input.textStorage {
            LoomWritingDirection.alignParagraphs(storage, around: NSRange(location: 0, length: storage.length))
        }
        let trimmed = LoomSearchChromeState.trimmed(input.string)
        if trimmed != input.string {
            setString(trimmed)
            return
        }
        reportText()
        showTypedText()
    }

    private func showTypedText() {
        guard input != nil else { return }
        switch LoomSearchChromeState.typedText(model, editorOnly: editorOnly, changing: loomStateChanging) {
        case let .editor(publish):
            layoutInput()
            if publish { publishLoomChrome(animated: false) }
        case let .focused(hidden):
            if placeholder.isHidden != hidden { placeholder.isHidden = hidden }
            layoutInput()
        case let .unfocused(hidden, shown):
            if placeholder.isHidden != hidden { placeholder.isHidden = hidden }
            if scroll?.isHidden != !shown { scroll?.isHidden = !shown }
            clear.opacity = shown ? 1 : 0
            updateLoading()
            layoutParts(animated: false)
        }
    }

    public override func editorMoved() { showTypedText() }

    public override func editorHandles(_ command: Selector) -> Bool {
        guard let onEditCommand, let command = LoomFieldCommand(NSStringFromSelector(command)) else { return false }
        return onEditCommand(command)
    }

    public override func editorCancelled() {
        setString("")
        focus()
    }

    public override func editorEditing(_ began: Bool) {
        answerEditor(began ? .editingBegan : .editingEnded)
    }

    public override func editorLeaves(for newWindow: LoomHostWindow?) {
        if window !== newWindow { onWindowDeparture?() }
        if newWindow == nil { answerEditor(.windowDetached) }
    }

    public override func mouseDown(at p: CGPoint) {
        guard isEnabled, !editorOnly else { return }
        pressedClear = model.pressesClear(at: p, in: layout, scale: scale)
    }

    public override func mouseUp(at p: CGPoint) {
        guard let pressedClear else { return }
        self.pressedClear = nil
        switch model.release(at: p, pressedClear: pressedClear, isResponder: isResponder, in: layout, scale: scale) {
        case .ignore: break
        case .cancel: requestCancel()
        case .focus: change(state: .focus, animated: true)
        case .refocus: focusInput()
        }
    }

    public override var accessibilityShowsField: Bool { editorOnly ? !model.showsText : scroll?.isHidden != false }

    public override func accessibilityPress() -> Bool {
        guard isEnabled else { return false }
        answerEditor(.accessibility)
        return true
    }

    public override func accessibilityFocusChanged(_ focused: Bool) {
        if focused, accessibilityShowsField { _ = accessibilityPress() }
    }

    public override func accessibilitySetValue(_ value: Any?) {
        guard isEnabled else { return }
        if accessibilityShowsField { _ = accessibilityPress() }
        makeInput().setAccessibilityValue((value as? NSAttributedString)?.string ?? (value as? String) ?? "")
    }

    public override var showsClearForAccessibility: Bool {
        isEnabled && !editorOnly && clearAccessibilityLabel != nil && (!clear.isHidden || model.showsSpinner)
    }

    public override var accessibleTitle: String { label.isEmpty ? style.placeholder : label }

    var label = "" {
        didSet { if label != oldValue { styleInput(ink: style.textColor, title: style.placeholder) } }
    }

    public override var clearScreenFrame: CGRect {
        guard window != nil else { return .zero }
        if editorOnly {
            guard let loomPresentation, let frame = loomClearFrame(in: loomPresentation) else { return .zero }
            return loomPresentation.screenRect(frame)
        }
        return host?.screenRect(hostRect(model.showsSpinner ? spinner.frame : clear.frame)) ?? .zero
    }

    public override var screenFrame: CGRect {
        guard window != nil else { return .zero }
        if let loomPresentation { return loomPresentation.screenRect(loomPresentation.bounds) }
        return host?.screenRect(hostRect(bounds)) ?? .zero
    }
#endif

    public func installEditorPolicy(_ document: Document) {
        guard editorOnly else { return }
        loomEditorPolicy = LoomRuntime(document: document, trust: .app)
    }

    public func makeLoomPresentation(document: Document) -> LoomView {
        precondition(editorOnly)
        if let loomPresentation { return loomPresentation }
        let assets = LoomSearchImages()
        let initial: [String: Value] = ["width": .double(Double(frame.width)), "height": .double(Double(frame.height))]
#if LOOM_PORTABLE
        let presentation = LoomView(document: document, context: LoomUIContext(theme: .light, localize: localizedString), initialState: initial, frame: frame, images: assets, trust: .app, rendersInitially: false)
#else
        let presentation = LoomView(document: document, initialState: initial, frame: frame, images: assets, trust: .app, rendersInitially: false)
#endif
        loomPresentation = presentation
        loomImages = assets
        presentation.backgroundToken = "clear"
        presentation.acceptsFocus = false
#if LOOM_PORTABLE
        presentation.media = { [weak self] element, _ in element.style.image == "search.editor" ? self?.editor : nil }
        presentation.hostHitTest = { [weak self, weak view = presentation] _, fallback in
            let hit = fallback()
            guard let self, let view, let hit, !model.showsText, hit === editor.view || hit.isDescendant(of: editor.view) else { return hit }
            return view
        }
        presentation.onWindowChange = { [weak self] change in
            if case let .attachment(window) = change { self?.follow(window) }
            self?.applyStyle()
        }
#else
        self.presentation = presentation
        presentation.usesAppKitAccessibility = true
        presentation.pointerTrackingRects = []
        clearElement.setAccessibilityParent(presentation)
        _ = makeInput()
        if let scroll = releaseScroll() {
            loomEditor = LoomSearchEditorControl(view: scroll) { [weak self] size in
                self?.sizeEditor(for: size)
            }
        }
        presentation.media = { [weak self] element, _ in
            element.style.image == "search.editor" ? self?.loomEditor : nil
        }
        presentation.onWindowChange = { [weak self] _ in self?.applyStyle() }
        presentation.hostHitTest = { [weak self, weak presentation] point, fallback in
            let hit = fallback()
            guard let self, let presentation, let hit else { return hit }
            if !model.showsText, let scroll, hit === scroll || hit.isDescendant(of: scroll) {
                return presentation.bounds.contains(presentation.convert(point, from: presentation.superview)) ? presentation : nil
            }
            return hit
        }
        presentation.hostAccessibilityChildren = { [weak self, weak presentation] defaults in
            guard let self, let presentation else { return defaults() }
            if !model.showsText { return accessibilityFieldChildren(parent: presentation) }
            let children = defaults() ?? []
            guard clearAccessibilityLabel != nil, loomClearFrame(in: presentation) != nil else { return children }
            return children + [clearElement]
        }
#endif
        presentation.onHostPrimaryPointer = { [weak presentation] event, point in
            guard let presentation else { return false }
            if event.eventKind == .primaryDown {
                _ = presentation.handle("searchPointerDown", [.double(point.x), .double(point.y)])
            } else if event.eventKind == .primaryUp {
                _ = presentation.handle("searchPointerUp", [.double(point.x), .double(point.y)])
            }
            return true
        }
        presentation.onHostScrollWheel = { [weak self] event in
            guard let onScroll = self?.onScroll else { return false }
            onScroll(event)
            return true
        }
        presentation.onWindowWillChange = { [weak self] next in
            guard let self else { return }
            if let window, window !== next { onWindowDeparture?() }
            if next == nil { answerEditor(.windowDetached) }
#if LOOM_PORTABLE
            if isResponder, window !== next { window?.makeFirstResponder(nil) }
#endif
        }
        presentation.onEmit = { [weak self] event, _ in
            guard let self else { return }
            if event == "searchClear" {
                requestCancel()
            } else if event == "searchFocus" {
                answerEditor(.pointer)
            }
        }
        applyStyle()
        presentation.updateNow()
        return presentation
    }

    private func answerEditor(_ event: LoomSearchEditorEvent) {
        switch event.answer(model, responder: isResponder, policy: loomEditorPolicy) {
        case let .change(state, animated): change(state: state, animated: animated)
        case .refocus: focusInput()
        case .clear: setString("")
        case nil: break
        }
    }

    private func accepts(_ replacement: LoomSearchFieldReplacement) -> Bool {
        guard let policy = loomEditorPolicy else { return replacement.isAccepted }
        guard policy.handle("searchValidateReplacement", [.bool(replacement.insertsAtStart), .bool(replacement.isBlank), .bool(replacement.isNewline), .bool(replacement.fieldIsEmpty)]),
              case let .bool(allowed)? = policy.value(of: "allowsReplacement") else { return false }
        return allowed
    }

    private func publishLoomChrome(animated: Bool) {
        guard let loomPresentation else { return }
        guard let value = chrome.update(model: model, layout: layout, isLeftOriented: isLeftOriented,
                                        placeholder: loomImages?.placeholder ?? "", icon: loomImages?.search ?? "", clear: loomImages?.clear ?? "",
                                        background: style.background.searchHex, radius: style.cornerRadius,
                                        spinnerColor: spinnerColor.searchHex) else { return }
#if !LOOM_PORTABLE
        input?.isHidden = !model.showsText
#endif
        _ = loomPresentation.handle("searchChrome", [value, .bool(animated)])
    }

    private func applyStyle() {
        if editorOnly && loomPresentation == nil { return }
        let image = LoomSearchField.placeholderImage(style.placeholder, font: style.font, color: style.placeholderColor, scale: scale)
        placeholderSize = image.size
        if let loomImages {
            loomImages.update(search: style.searchImage, clear: style.clearImage, placeholder: image.image)
#if LOOM_PORTABLE
            let input = editor.view.runtime
            input.set("placeholder", .string(style.placeholder))
            input.set("color", .string(style.textColor.searchHex))
            input.set("size", .double(Double(style.font.pointSize)))
#else
            styleInput(ink: style.textColor, title: style.placeholder)
#endif
            publishLoomChrome(animated: false)
            return
        }
#if !LOOM_PORTABLE
        styleLayers(image.image)
#endif
    }

    func updateLoading() {
        if editorOnly {
            if !loomStateChanging { publishLoomChrome(animated: false) }
            return
        }
#if !LOOM_PORTABLE
        updateSpinner()
#endif
    }

    private func reportText() {
        onText?(LoomSearchFieldText.query(query))
        report()
    }

    private func report() {
        let next = Snapshot.reported(state: state, text: query, responder: isResponder)
        guard next != snapshot else { return }
        snapshot = next
        onSnapshot?(next)
    }

    static func placeholderImage(_ string: String, font: LoomFont, color: LoomColor, scale: CGFloat) -> (image: LoomPixelImage?, size: CGSize) {
        let line = LoomCoreTextBackend.line(string, font: font, ink: color)
        let lineHeight = LoomTextBaseline.lineHeight(font)
        let spacing = LoomTextBaseline.spacing(lineHeight: lineHeight)
        let lift = LoomTextBaseline.lift(font, lineHeight: lineHeight, spacing: spacing)
        let raster = LoomSearchPlaceholderRasterPlan(lineWidth: LoomTypesetter.lineWidth(line), lineHeight: lineHeight, baselineLift: lift)
#if LOOM_PORTABLE
        let label = LoomCoreTextBackend.Label(string, font: font, color: color)
        let firstBaseline = label.layout(width: .greatestFiniteMagnitude)?.origins.first?.y ?? 0
        let image = LoomRaster.text(size: raster.size, scale: scale) {
            label.draw(at: CGPoint(x: raster.textOrigin.x, y: raster.textOrigin.y - firstBaseline))
        }
        return (image, raster.size)
#else
        guard let pixels = raster.pixelSize(scale: scale),
              let ctx = LoomRasterSpace.context(width: pixels.width, height: pixels.height) else { return (nil, raster.size) }
        ctx.drawPlaceholder(line, at: raster.textOrigin, height: pixels.height, scale: scale)
        return (ctx.makeImage(), raster.size)
#endif
    }

    private func imageSize(_ image: LoomPixelImage) -> CGSize {
        LoomSearchFieldGeometry.imageSize(width: image.width, height: image.height, scale: style.imageScale)
    }

    var isBare: Bool { bareInsets != nil }

    var model: LoomSearchFieldModel {
        LoomSearchFieldModel(state: state, hasText: !query.isEmpty, hasTokens: hasTokens, isLoading: isLoading, isClearHidden: isClearHidden, isBare: isBare)
    }

    var layout: LoomSearchFieldLayout {
        LoomSearchFieldLayout(size: bounds.size, placeholderSize: placeholderSize, searchImageSize: searchImageSize, clearSize: clearSize, tokensWidth: tokensWidth,
                              alignsLeft: isLeftOriented || model.showsText, bareInsets: bareInsets)
    }

    public func setSize(_ size: CGSize, animated: Bool) {
        if editorOnly {
            guard let loomPresentation, loomPresentation.frame.size != size else { return }
            _ = loomPresentation.handle("searchResize", [.bool(animated)])
            loomPresentation.setFrameSize(size)
            return
        }
#if !LOOM_PORTABLE
        guard animated, size != frame.size else {
            frame.size = size
            return
        }
        animateResize { frame.size = size }
#endif
    }

    func layoutParts(animated: Bool) {
        if editorOnly {
            if !loomStateChanging { publishLoomChrome(animated: animated) }
            return
        }
#if !LOOM_PORTABLE
        layoutLayers(animated: animated)
#endif
    }

    private func focusChanged(_ focused: Bool) {
        guard isResponder != focused else { return }
        isResponder = focused
        onResponder?(focused)
        if focused {
            becoming = true
            answerEditor(.became)
            becoming = false
        } else if !lock {
            answerEditor(.resigned)
        }
        report()
    }

    public func change(state: State, animated: Bool) {
        guard state != self.state, !lock, isEnabled || state == .none else { return }
        self.state = state
        loomStateChanging = true
        lock = true
        if state == .focus {
#if !LOOM_PORTABLE
            let input = makeInput()
            if scroll?.isHidden == true { scroll?.isHidden = false }
            input.isHidden = false
#endif
            if !becoming { focusInput() }
            lock = false
            if !isEnabled, isEmpty {
                change(state: .none, animated: false)
                return
            }
#if !LOOM_PORTABLE
            if !editorOnly {
                clear.isHidden = false
                clear.opacity = 1
                if animated { fadeClear(from: 0, to: 1) }
            }
#endif
        } else {
#if LOOM_PORTABLE
            if isResponder { window?.makeFirstResponder(nil) }
            fillInput("")
#else
            resignInput()
            if !editorOnly { scroll?.isHidden = true }
            if let input, !input.string.isEmpty { input.string = "" }
#endif
            lock = false
#if !LOOM_PORTABLE
            if !editorOnly {
                placeholder.isHidden = false
                clear.isHidden = true
                if animated { fadeClear(from: 1, to: 0) }
                clear.opacity = 0
            }
#endif
        }
        let text = LoomSearchFieldText.query(query)
        updateLoading()
        onState?(state, state == .none ? nil : text, animated)
        report()
        loomStateChanging = false
        layoutParts(animated: animated)
    }

    public func cancel(_ animated: Bool) {
        change(state: .none, animated: animated)
    }

    private func handleCancel() {
        if let onCancel { onCancel() } else { cancelSearch() }
    }

    public func cancelSearch() {
        answerEditor(.cancel)
    }

    public func focus(animated: Bool = true) {
        guard isEnabled else { return }
        if state == .focus { cancelSearch() } else { change(state: .focus, animated: animated) }
    }
}

#if LOOM_PORTABLE
extension LoomColor {
    var searchHex: String {
        guard let parts = components, parts.count == 4 else { return "#00000000" }
        return "#" + parts.map { part in
            let digits = String(Int((min(1, max(0, part)) * 255).rounded()), radix: 16)
            return digits.count == 1 ? "0" + digits : digits
        }.joined()
    }
}
#endif
