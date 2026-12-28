#if os(Linux) || os(Windows)
import CLoomBridge
import Foundation
import LoomBridge
import LoomCore

final class RustHostedPage {
    static var isOn = ProcessInfo.processInfo.environment["TG_RUST_UI_PAGES"] == "1"
    private static var pages: [UInt64: Unowned] = [:], lastHost: UInt64 = 0
    private struct Unowned { weak var page: RustHostedPage? }
    private struct Opening: Equatable { let runtime: ObjectIdentifier, theme: Int, isDark: Bool, locale: String }
    private struct Surface: Equatable { let size: CGSize, scale: Double, flags: Int }
    struct RowRules: Equatable { var fades = false, backdrop: String? }
    private(set) var now = 0.0
    var rowRules = RowRules() { didSet { if rowRules != oldValue { sendRowRules() } } }

    private let host: UInt64, clock: Clock
    private var page: LoomBridgeObject?, opening: Opening?, surface: Surface?
    private weak var runtime: LoomRuntime?
    private var type: Typesetter?
    private var keptGates: [Value]?, isAsking = false, isBack = false
    private(set) var reason: String?, isMoving = false, deadline = Double.infinity
    private(set) var scrolls: [LoomRustScroll] = []
    private var isAwake = true, rowCounts: [ObjectIdentifier: Int] = [:], turned: (instance: Int, at: Double)?
    private(set) var pulled: [Element] = [], turnedList: (element: Element, at: Double)?
    var flags: Int { surface?.flags ?? 0 }
    var holdsLists: Bool { !isAwake && !scrolls.isEmpty }
    var scrollOffset: CGPoint? { scrolls.first?.offset }

    var handle: UInt64? { page?.id }

    init(_ clock: Clock) {
        self.clock = clock
        Self.lastHost += 1
        host = Self.lastHost
        Self.pages[host] = Unowned(page: self)
    }

    deinit {
        runtime?.setRustSync(false)
        Self.pages[host] = nil
    }

    static func refusal(_ document: Document, _ runtime: LoomRuntime) -> String? {
        if runtime.dropTargets { return "drop target" }
        if document.uses(.scrollPath) { return "scroll path" }
        if Screen.rustWheel, document.uses(.reveal, .onSwipe) { return "swipe actions" }
        if Screen.rustWheel, document.nodes.contains(where: { $0.kind == .slider && $0.props.contains { $0.key == .vertical } }) { return "vertical slider" }
        if document.nodes.contains(where: { $0.kind.isScroll }) {
            if !Screen.rustWheel { return "scrolling" }
            if Screen.needsSwiftLayout(document, runtime) { return "scrolling with geometry, busy, change or appearance handlers" }
            if document.nodes.contains(where: { $0.kind.isScroll && holdsField($0, document.nodes) }) { return "field in a list" }
            let watched: [PropKey] = [.onScroll, .scrollBinding, .pager]
            if document.nodes.contains(where: { $0.props.contains { watched.contains($0.key) } }) { return "scroll handler, position or pages" }
        }
        for node in document.nodes {
            switch node.kind {
            case .textField where RustHostedPage.typesInto(node): break
            case .textField, .searchField, .tokenField, .timePicker, .codeField, .keyEntry: return "field"
            case .scene3D: return "game or 3D scene"
            case .media: return "media"
            default: break
            }
            if node.props.contains(where: { $0.key == .physics }) { return "game or 3D scene" }
        }
        return nil
    }

    private static func holdsField(_ node: Node, _ nodes: [Node]) -> Bool {
        node.children.contains { nodes.indices.contains(Int($0)) && (nodes[Int($0)].kind == .textField || holdsField(nodes[Int($0)], nodes)) }
    }

    static func typesInto(_ node: Node) -> Bool {
        let held: [PropKey] = [.onChange, .onTap, .onFocus, .secure, .limit, .allow]
        return Screen.rustKeys && !node.props.contains { prop in held.contains(prop.key) }
    }

    func update(_ runtime: LoomRuntime, palette: Palette, type: Typesetter, trust: LoomTrust, size: CGSize, scale: Double, time: Double, flags: Int, layout: () -> Void) -> Bool {
        self.type = type
        now = time
        let next = Opening(runtime: ObjectIdentifier(runtime), theme: palette.identity, isDark: palette.isDark, locale: runtime.environment?.localized("Language.Name") ?? "")
        let nextSurface = Surface(size: size, scale: scale, flags: flags)
        if next != opening {
            isBack = page == nil
            if !isBack { wake(layout) }
            opening = next
            self.runtime = runtime
            return open(runtime, palette, trust, nextSurface) && settle()
        }
        guard page != nil else { return false }
        guard settle(nextSurface) else { return false }
        runtime.deferFlushForRust()
        let events = runtime.takeRustEvents()
        if events.isEmpty, nextSurface == surface, !isMoving, deadline > time { return true }
        return step(nextSurface, events, [])
    }

    private func step(_ next: Surface, _ events: [Value], _ scrolls: [Value]) -> Bool {
        guard let page else { return false }
        surface = next
        let packet = Self.packet(.list([.list(values(next)), .list([]), .list(events), .list(scrolls)]))
        reason = nil
        let answer = page.use { loom_page_advance($0, packet, packet.count) }
        guard answer.state == LOOM_BRIDGE_DONE else {
            reason = reason ?? "step refused"
            return false
        }
        return readMotion(turnedAt: events.isEmpty && scrolls.isEmpty ? now : nil)
    }

    func send(_ events: [[Value]], at p: CGPoint, modifiers: UInt32) -> [UInt8]? {
        guard settle(), let page, let surface else { return nil }
        let at: [Value] = [.double(Double(p.x)), .double(Double(p.y)), .int(Int(modifiers))]
        let packet = Self.packet(.list([.list(values(surface)), .list([]), .list(at), .list(events.map { .list($0) })]))
        guard let data = try? page.use({ loom_page_input($0, packet, packet.count) }).bytes() else { return nil }
        _ = readMotion()
        return data
    }

    func point(_ events: [[Value]], at p: CGPoint, modifiers: UInt32) -> (redraws: Bool, cursor: UInt32??) {
        guard let data = send(events, at: p, modifiers: modifiers), data.count >= 9 else { return (false, nil) }
        let number = { (start: Int) in (0..<4).reduce(UInt32(0)) { $0 | UInt32(data[start + $1]) << (8 * $1) } }
        let looks = Int(number(5))
        var cursor: UInt32??
        for start in stride(from: 9, to: 9 + 5 * looks, by: 5) where data[start] == 4 {
            let kind = number(start + 1)
            cursor = .some(kind == .max ? nil : kind)
        }
        return (data.count > 9 + 5 * looks, cursor)
    }

    private func places(_ runtime: LoomRuntime) -> [(element: Element, place: LoomRustPlace)] {
        var known: [Int32: [Element]] = [:]
        let keep = { (element: Element) in if element.kind.isScroll { known[element.node, default: []].append(element) } }
        keep(runtime.root)
        runtime.root.forEachDescendant(keep)
        return scrolls.compactMap { scroll in
            var same = known[scroll.node] ?? []
            if same.count > 1 || scrolls.contains(where: { $0.node == scroll.node && $0.instance != scroll.instance }) {
                guard let locals = locals(scroll.instance) else { return nil }
                same = same.filter { $0.locals.elementsEqual(locals) }
            }
            return same.count == 1 ? (same[0], LoomRustPlace(same[0], scroll, lists: runtime.lazyForEaches)) : nil
        }
    }

    private func locals(_ instance: Int) -> [Value]? {
        let packet = Self.packet(.list([.string("field"), .int(instance)]))
        guard let page, let data = try? page.use({ loom_page_observe($0, packet, packet.count) }).bytes() else { return nil }
        var reader = Reader(bytes: [UInt8](data), at: 4)
        return reader.values()
    }

    func wake(_ layout: () -> Void) {
        runtime?.restoreDeferredFlush()
        guard !isAwake, let runtime, !scrolls.isEmpty else {
            isAwake = true
            return layout()
        }
        isAwake = true
        (pulled, turnedList) = ([], nil)
        var adopted: Set<Int> = []
        for pass in 0 ..< 5 {
            var moved = false
            for case (let element, var place) in places(runtime) {
                if adopted.insert(place.instance).inserted {
                    let old = element.scrollOffset, known = element.kind == .scroll ? place.distance(deferred: false).map { element.scrollPosition - $0 }.flatMap { abs($0 - place.offset.y) > 0.01 ? $0 : nil } : nil
                    if element.overscroll != 0 { element.settleScroll(at: element.clampedScrollOffset(element.scrollPosition)) }
                    _ = element.adoptRustScroll(content: known == nil ? place.content : element.contentSize, size: place.size, offset: CGPoint(x: place.offset.x, y: known ?? place.offset.y))
                    if element.scrollOffset != old {
                        element.touchToRoot()
                        moved = true
                    }
                    element.elasticOffsets = element.kind == .scroll ? place.pull != 0 : element.overscroll != 0
                    if element.elasticOffsets { pulled.append(element) }
                    if let turned, turned.instance == place.instance { turnedList = (element, turned.at) }
                }
                guard pass > 0, element.kind == .scroll else { continue }
                if place.pull != 0 {
                    let target = place.pull + (place.pull > 0 ? element.furthestScrollOffset : 0)
                    if abs(element.scrollPosition - target) > 0.01 {
                        element.settleScroll(at: target)
                        element.touchToRoot()
                        moved = true
                    }
                } else if place.align(to: runtime.lazyForEaches, shift: 0, settled: {}) { moved = true }
            }
            if pass > 0, !moved { break }
            layout()
        }
        rowCounts = Dictionary(uniqueKeysWithValues: places(runtime).map { (ObjectIdentifier($0.element), $0.place.count) })
    }

    func settle() -> Bool {
        now = clock.now
        return settle(nil)
    }

    private func settle(_ next: Surface?) -> Bool {
        guard isAwake else { return true }
        defer { (isAwake, rowCounts, isBack) = (false, [:], false) }
        for _ in 0 ..< 4 {
            guard let surface = next ?? surface, let runtime, !scrolls.isEmpty else { return true }
            let requests = places(runtime).compactMap { element, place in rowCounts[ObjectIdentifier(element)] ?? place.count == place.count ? place.request(deferred: false, holdsPull: true, isPlaced: isBack) : nil }
            if requests.isEmpty { return true }
            guard step(surface, [], requests) else { return false }
        }
        return true
    }

    private func values(_ s: Surface) -> [Value] {
        let grid = RenderWindows.current.grid(density: s.scale)
        return [.double(Double(s.size.width)), .double(Double(s.size.height)), .double(now), .double(Double(grid.factor)), .double(Double(grid.backing)), .int(s.flags), .null, .int(1)]
    }

    private func open(_ runtime: LoomRuntime, _ palette: Palette, _ trust: LoomTrust, _ surface: Surface) -> Bool {
        keptGates = askedGates() ?? keptGates
        page = nil
        reason = nil
        self.surface = surface
        let document = [UInt8](runtime.document.withoutBehaviour().encoded())
        var colors: [String: Value] = [:]
        for (name, ink) in palette.colors { colors[name] = .list([ink.r, ink.g, ink.b, ink.a].map { .double(min(1, max(0, $0))) }) }
        runtime.setRustSync(true)
        let packet = Self.packet(.list([.list(values(surface)), .list(bindings(runtime, trust)), .list(runtime.slots.enumerated().map { .list([.int($0.offset), $0.element]) }), .record(colors), .null]))
        page = try? LoomBridgeObject(loom_page_open_hosted(document, document.count, UInt32(trust.rawValue), packet, packet.count, host, Self.ask))
        guard page != nil else {
            reason = reason ?? "open refused"
            return false
        }
        if rowRules != RowRules() { sendRowRules() }
        return readMotion()
    }

    private func sendRowRules() {
        let packet = Array("LPS1".utf8) + Self.packet(.list([.string("rowMoves"), .int(rowRules.fades ? 1 : 0), rowRules.backdrop.map { .string($0) } ?? .null]))
        _ = try? page?.use { loom_page_advance($0, packet, packet.count) }.bytes()
    }

    private func query(_ request: [Value]) -> Reader? {
        let packet = Self.packet(.list(request))
        return (try? page?.use { loom_page_observe($0, packet, packet.count) }.bytes()).map { Reader(bytes: $0) }
    }

    func askedGates() -> [Value]? {
        guard runtime?.hasLoadMore == true, var reader = query([.string("moreAsked")]) else { return nil }
        return reader.value()?.asList
    }

    func more(after gates: [Value]) -> [String] {
        let kept = isAsking ? keptGates : gates
        guard var reader = query([.string("more"), kept.map(Value.list) ?? .null]), let count = reader.number(4) else { return [] }
        (isAsking, keptGates) = (true, nil)
        return (0 ..< count).compactMap { _ in reader.text() }
    }

    @discardableResult
    func readMotion(turnedAt time: Double? = nil) -> Bool {
        guard let page, let bytes = try? page.use({ loom_page_motion($0) }).bytes(), let motion = LoomRustScroll.read(motion: [UInt8](bytes)) else { return false }
        if let time, let list = zip(scrolls, motion.scrolls).first(where: { $0.instance == $1.instance && $0.node == $1.node && $0.offset.y != $1.offset.y }) { turned = (list.0.instance, time) }
        (isMoving, deadline, scrolls) = (motion.flags & 1 != 0, motion.deadline, motion.scrolls)
        return true
    }

    private static let ask: @convention(c) (UInt64, UInt32, UInt64, Int) -> Void = { host, kind, request, length in
        var bytes = [UInt8](repeating: 0, count: length)
        guard loom_bridge_read(request, &bytes, length), let page = pages[host]?.page else { return }
        if kind == 4 {
            page.reason = String(decoding: bytes, as: UTF8.self)
        } else if let answer = page.answer(kind, Reader(bytes: bytes)) {
            _ = loom_page_answer(request, answer, answer.count)
        }
    }

    private func answer(_ kind: UInt32, _ request: Reader) -> [UInt8]? {
        var request = request
        switch kind {
        case 0:
            guard let width = request.number(8).map({ Double(bitPattern: $0) }), request.number(8) != nil, let type,
                  let rows = request.rows(), let made = Element.detached(rows, vectors: [], contentOnly: true) else { return nil }
            let maxWidth: CGFloat = width.isFinite ? CGFloat(width) : .greatestFiniteMagnitude
            return withExtendedLifetime(made.ancestors) {
                var out = Self.packet(type.measureText(made.element, maxWidth: maxWidth))
                let broke = type.textBrokeLines(made.element)
                out[5] = 3
                out.append(broke == true ? 2 : broke == false ? 1 : 0)
                return out
            }
        case 1:
            guard let type, let rows = request.rows(), let made = Element.detached(rows, vectors: [], contentOnly: true) else { return nil }
            return withExtendedLifetime(made.ancestors) { Self.packet(type.imageSize(made.element)) }
        case 2:
            guard let name = request.text(), let args = request.values(), let value = runtime?.answer(function: name, args) else { return nil }
            return Self.packet(value)
        case 3:
            guard let code = request.number(1).map({ UInt8($0) }), let args = request.values(), let value = runtime?.answer(builtin: code, args) else { return nil }
            return Self.packet(value)
        default: return nil
        }
    }

    private func bindings(_ runtime: LoomRuntime, _ trust: LoomTrust) -> [Value] {
        runtime.document.functions.flatMap { name in
            runtime.functions(named: name).filter { trust.allows($0.access) }.map { f in
                .list([.string(name), .int(Int(f.kind.rawValue)), .int(Int(f.access.rawValue)), .int(f.arity.lowerBound), .int(f.arity.upperBound)])
            }
        }
    }

    private static func packet(_ size: CGSize) -> [UInt8] { packet(.list([.double(Double(size.width)), .double(Double(size.height))])) }

    private static func packet(_ value: Value) -> [UInt8] {
        var out: [UInt8] = [76, 80, 73, 49]
        append(value, to: &out)
        return out
    }

    private static func append(_ number: UInt64, _ width: Int, to out: inout [UInt8]) {
        for shift in stride(from: 0, to: width * 8, by: 8) { out.append(UInt8(truncatingIfNeeded: number >> shift)) }
    }

    private static func append(_ text: String, to out: inout [UInt8]) {
        append(UInt64(text.utf8.count), 4, to: &out)
        out.append(contentsOf: text.utf8)
    }

    private static func append(_ value: Value, to out: inout [UInt8]) {
        switch value {
        case .null: out.append(0)
        case let .bool(flag): out.append(flag ? 2 : 1)
        case let .int(number): out.append(3); append(UInt64(bitPattern: Int64(number)), 8, to: &out)
        case let .double(number): out.append(4); append(number.bitPattern, 8, to: &out)
        case let .string(text): out.append(5); append(text, to: &out)
        case let .list(items):
            out.append(6); append(UInt64(items.count), 4, to: &out)
            for item in items { append(item, to: &out) }
        case let .record(record):
            out.append(7); append(UInt64(record.count), 4, to: &out)
            for i in record.values.indices { append(record.keys[i], to: &out); append(record.values[i], to: &out) }
        case let .spans(parsed): append(parsed.asValueList(), to: &out)
        }
    }

    private struct Reader {
        let bytes: [UInt8]
        var at = 0

        mutating func number(_ width: Int) -> UInt64? {
            guard width <= bytes.count - at else { return nil }
            var result: UInt64 = 0
            for i in 0..<width { result |= UInt64(bytes[at + i]) << (8 * UInt64(i)) }
            at += width
            return result
        }

        mutating func text() -> String? {
            guard let n = number(4).map(Int.init), n <= bytes.count - at else { return nil }
            defer { at += n }
            return String(decoding: bytes[at..<at + n], as: UTF8.self)
        }

        mutating func values() -> [Value]? {
            guard let n = number(4) else { return nil }
            var items: [Value] = []
            for _ in 0..<n {
                guard let item = value() else { return nil }
                items.append(item)
            }
            return items
        }

        mutating func value() -> Value? {
            switch number(1) {
            case 0: return .null
            case 1: return .bool(false)
            case 2: return .bool(true)
            case 3: return number(8).map { .int(Int(Int64(bitPattern: $0))) }
            case 4: return number(8).map { .double(Double(bitPattern: $0)) }
            case 5: return text().map { .string($0) }
            case 6: return values().map { .list($0) }
            case 7:
                guard let n = number(4) else { return nil }
                var fields: [String: Value] = [:]
                for _ in 0..<n {
                    guard let key = text(), let item = value() else { return nil }
                    fields[key] = item
                }
                return .record(fields)
            default: return nil
            }
        }

        mutating func rows() -> [LoomElementRow]? {
            var rows: [LoomElementRow] = []
            while at < bytes.count {
                guard let kind = number(1).flatMap({ NodeKind(rawValue: UInt8($0)) }), let n = number(4) else { return nil }
                var properties: [(PropKey, Value)] = []
                for _ in 0..<n {
                    guard let code = number(2), let item = value() else { return nil }
                    if let key = PropKey(rawValue: UInt16(code)) { properties.append((key, item)) }
                }
                rows.append(LoomElementRow(kind: kind, properties: properties))
            }
            return rows
        }
    }
}

extension Screen {
    func updateHostedPage(_ size: CGSize, scale: Double, time: Double) -> String? {
        let runtime = self.runtime, identity = ObjectIdentifier(runtime)
        if let refused = hostedRefusal, refused.runtime == identity { return refused.reason }
        func refuse(_ reason: String) -> String {
            hostedRefusal = (identity, reason)
            return reason
        }
        if hostedPage == nil, let reason = RustHostedPage.refusal(document, runtime) { return refuse(reason) }
        if painter.isStage { return "stage" }
        if !scrollActions.isIdle || hostedPage == nil && (elasticEdge != nil || painter.scrolled.map { indicator($0.element) > 0 } == true) { return "scrolling" }
        if !nested.isEmpty { return "child page" }
        if painter.menu != nil || painter.closingMenu != nil || painter.field != nil { return "open menu or field" }
        if focused != nil { return "keyboard focus" }
        if !painter.lights.isEmpty { return "lit row" }
        clock.advance(to: time, with: clock)
        takeUpdates()
        if publishedSize != size {
            publishedSize = size
            runtime.publishViewSize(size)
        }
        session.engine.scale = CGFloat(scale)
        painter.scale = CGFloat(scale)
        if needsSwiftLayout { runHandlers(in: size, at: time) }
        let held = hostedPage ?? RustHostedPage(clock)
        hostedPage = held
        held.rowRules = .init(fades: session.hostRules.fadesOffscreenMoves, backdrop: session.hostRules.moveBackdrop)
        let flags = (theme.isDark ? 1 : 0) | (rightToLeft ? 2 : 0) | (LoomStandardLibrary.reduceMotion ? 4 : 0) | 16 | (GlassSetting.reducesTransparency ? 32 : 0) | (!painter.glass.keyWindow() ? 64 : 0)
        guard held.update(runtime, palette: theme, type: type, trust: trust, size: size, scale: scale, time: time, flags: flags, layout: { relayout() }) else { return refuse(held.reason ?? "page refused") }
        return nil
    }

    func askForMoreRows() {
        guard let hostedPage, runtime.hasLoadMore, runtime.hasHandler("loadMore") else { return }
        for id in hostedPage.more(after: loadMore.keptGates) { _ = runtime.handle("loadMore", [.string(id)]) }
    }

    func inputRustPage(_ handle: UInt64, _ size: CGSize, scale: Double, at p: CGPoint, events: [[UInt8]]) -> (consumed: Bool, moved: Bool) {
        var packet: [UInt8] = [76, 80, 73, 49]
        func list(_ count: Int) {
            packet.append(6)
            for shift in stride(from: 0, to: 32, by: 8) { packet.append(UInt8(truncatingIfNeeded: count >> shift)) }
        }
        list(4)
        list(8)
        let grid = RenderWindows.current.grid(density: scale)
        for n in [Double(size.width), Double(size.height), rustPageNow, Double(grid.factor), Double(grid.backing)] { packet += Self.rustNumber(n) }
        packet += Self.rustNumber(hostedPage?.flags ?? rustFlags)
        packet.append(0)
        packet += Self.rustNumber(hostedPage == nil ? 0 : 1)
        list(0)
        list(3)
        packet += Self.rustNumber(Double(p.x)) + Self.rustNumber(Double(p.y)) + Self.rustNumber(Int(scrollModifiers))
        list(events.count)
        for event in events { packet += event }
        guard let data = try? loom_page_input(handle, packet, packet.count).bytes(), data.count >= 9 else { return (false, false) }
        hostedPage?.readMotion(turnedAt: clock.now)
        let looks = (0..<4).reduce(0) { $0 | Int(data[5 + $1]) << (8 * $1) }
        return (data[4] != 0, data.count > 9 + 5 * looks)
    }

    var rustFlags: Int { (theme.isDark ? 1 : 0) | (rightToLeft ? 2 : 0) | (LoomStandardLibrary.reduceMotion ? 4 : 0) | (GlassSetting.reducesTransparency ? 32 : 0) }

    static func rustNumber(_ value: Double) -> [UInt8] { [4] + rustBytes(value.bitPattern) }
    static func rustNumber(_ value: Int) -> [UInt8] { [3] + rustBytes(UInt64(bitPattern: Int64(value))) }
    static func rustBytes(_ bits: UInt64) -> [UInt8] {
        stride(from: 0, to: 64, by: 8).map { UInt8(truncatingIfNeeded: bits >> $0) }
    }

    func wheelRustPage(_ handle: UInt64, _ size: CGSize, scale: Double, at p: CGPoint, dx: Double, dy: Double, precise: Bool, phase: Int, momentum: Int) -> (consumed: Bool, moved: Bool) {
        var rolls: [UInt8] = [6, 2, 0, 0, 0]
        rolls += Self.rustNumber(9)
        rolls.append(Self.rustWheelRolls ? 2 : 1)
        var wheel: [UInt8] = [6, 10, 0, 0, 0]
        wheel += Self.rustNumber(3)
        let line = precise ? 1 : Self.wheelLineHeight
        for n in [Double(p.x), Double(p.y), dx / line, dy / line] { wheel += Self.rustNumber(n) }
        wheel += Self.rustNumber(phase) + Self.rustNumber(momentum)
        wheel.append(precise ? 2 : 1)
        wheel += Self.rustNumber(Int(scrollModifiers))
        wheel.append(painter.swipes.isInverted() ? 2 : 1)
        return inputRustPage(handle, size, scale: scale, at: p, events: [rolls, wheel])
    }

    func rollRustPage(_ handle: UInt64, _ size: CGSize, scale: Double) -> (consumed: Bool, moved: Bool) {
        var frame: [UInt8] = [6, 1, 0, 0, 0]
        frame += Self.rustNumber(10)
        return inputRustPage(handle, size, scale: scale, at: .zero, events: [frame])
    }
}
#endif
