import LoomGeometry

public struct LoomLoadMore: Equatable {
    public var id: String
    public var threshold: CGFloat
    public var hasMore: Bool
    public var loading: Bool
    public var token: Value

    public static let defaultThreshold: CGFloat = 1500

    public init(id: String, threshold: CGFloat = LoomLoadMore.defaultThreshold, hasMore: Bool = true, loading: Bool = false, token: Value = .null) {
        self.id = id
        self.threshold = threshold
        self.hasMore = hasMore
        self.loading = loading
        self.token = token
    }

    public init?(_ value: Value, fallbackId: String) {
        guard case let .record(r) = value else { return nil }
        if let enabled = r["enabled"], !enabled.isTruthy { return nil }
        id = r["id"]?.asString ?? fallbackId
        threshold = r["threshold"]?.asDouble.map { CGFloat($0) } ?? LoomLoadMore.defaultThreshold
        hasMore = r["hasMore"]?.isTruthy ?? true
        loading = r["loading"]?.isTruthy ?? false
        token = r["token"] ?? .null
    }
}

public struct LoomLoadMoreGate {
    private var inFlight: Value?
    private var sawLoading = false

    public init() {}

    public var isInFlight: Bool { inFlight != nil }

    public mutating func fire(_ pager: LoomLoadMore, remaining: CGFloat) -> Bool {
        if pager.loading {
            sawLoading = true
            return false
        }
        if sawLoading {
            sawLoading = false
            inFlight = nil
        }
        if let token = inFlight {
            guard token != pager.token else { return false }
            inFlight = nil
        }
        guard pager.hasMore, remaining <= pager.threshold else { return false }
        inFlight = pager.token
        return true
    }

    public static func fire(_ element: Element, in scroll: Element, gates: inout [String: LoomLoadMoreGate]) -> String? {
        guard var pager = LoomLoadMore(element.style.loadMore, fallbackId: "list") else { return nil }
        var current: Element? = element
        while pager.hasMore, let ancestor = current {
            if ancestor.style.hidden { pager.hasMore = false }
            current = ancestor.parent
        }
        let remaining = scroll.contentSize.height - scroll.contentInsetBottom - scroll.scrollOffset.y - scroll.frame.height
        return gates[pager.id, default: LoomLoadMoreGate()].fire(pager, remaining: remaining) ? pager.id : nil
    }

    public static func fire(below root: Element, gates: inout [String: LoomLoadMoreGate]) -> [String] {
        var fired: [String] = []
        func visit(_ element: Element, in enclosingScroll: Element?) {
            let scroll = element.kind == .scroll ? element : enclosingScroll
            if let scroll, let id = fire(element, in: scroll, gates: &gates) { fired.append(id) }
            for child in element.children { visit(child, in: scroll) }
        }
        visit(root, in: nil)
        return fired
    }
}
