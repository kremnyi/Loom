struct LoomThemeRequest<Theme> {
    let theme: Theme
    let force: Bool
    let rebuilds: Bool

    init(_ theme: Theme, force: Bool = false, rebuilds: Bool = false) {
        self.theme = theme
        self.force = force
        self.rebuilds = rebuilds
    }

    func replaced(by next: LoomThemeRequest) -> LoomThemeRequest {
        LoomThemeRequest(next.theme, force: force || next.force, rebuilds: rebuilds || next.rebuilds)
    }
}

struct LoomPresentationUpdate<Theme> {
    private(set) var request: LoomThemeRequest<Theme>?
    private(set) var renders = false
    private(set) var force = false

    mutating func add(_ theme: Theme, rebuilds: Bool) {
        let next = LoomThemeRequest(theme, force: true, rebuilds: rebuilds)
        request = request?.replaced(by: next) ?? next
    }

    mutating func render(force: Bool) {
        renders = true
        if force { self.force = true }
    }

}
