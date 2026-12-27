import CLoomHost
import Foundation
import LoomCore
#if LOOM_PORTABLE
import LoomUI
#endif

struct CurrentRows {
    private struct Row: Equatable {
        weak var list: Element?
        let key: Value?
        weak var element: Element?

        init(_ node: Access.Node) {
            var last = node.element
            for parent in sequence(first: node.element, next: \.parent) {
                last = parent
                if parent.kind.isScroll { break }
            }
            list = last
            key = node.screen.flatMap { LoomLazyAnchor.rowKey(above: node.element, in: $0.runtime) }
            element = key == nil ? node.element : nil
        }

        static func == (a: Row, b: Row) -> Bool { a.list === b.list && a.key == b.key && a.element === b.element }
    }

    private var told: [Row] = []
    private var active: Row?

    mutating func pick(_ rows: [Int], in nodes: [Access.Node]) -> Int? {
        var shown: [(index: Int, row: Row)] = []
        for index in rows {
            let row = Row(nodes[index])
            if !shown.contains(where: { $0.row.list === row.list }) { shown.append((index, row)) }
        }
        let moved = shown.filter { !told.contains($0.row) }
        told.removeAll { old in
            old.list == nil || shown.contains { $0.row.list === old.list } || nodes.contains { !$0.current && Row($0) == old }
        }
        told += shown.map(\.row)
        let kept = moved.isEmpty ? shown.first { $0.row == active } : nil, pool = moved.isEmpty ? shown : moved
        let next = kept ?? pool.first { !nodes[$0.index].frame.isEmpty } ?? pool.first
        active = next?.row
        return next?.index
    }
}

extension Screen {
    func followCurrentRow(_ nodes: inout [Access.Node]) {
        let focus = nodes.firstIndex(where: \.focused)
        guard focus.map({ Field.takes(nodes[$0].element) }) ?? Self.isWindowActive() else { return }
        guard let row = currentRows.pick(rowsInFront(of: nodes), in: nodes), row != focus else { return }
        if let focus { nodes[focus].focused = false }
        nodes[row].focused = true
    }

    private func rowsInFront(of nodes: [Access.Node]) -> [Int] {
        let rows = nodes.indices.filter { nodes[$0].current }
        #if LOOM_PORTABLE
        guard !rows.isEmpty else { return rows }
        func view(_ index: Int) -> LoomView? {
            nodes[index].screen.flatMap { sequence(first: $0, next: \.parent).lazy.compactMap(\.hostingView).first }
        }
        if LoomMenuPresenter.isShown { return rows.filter { view($0).map(LoomMenuWindow.holds) == true } }
        guard let window = rows.lazy.compactMap({ view($0)?.window }).first else { return rows }
        for modal in LoomDocumentModal.presented.reversed() where !modal.rootView.view.isHidden && modal.isPresented(in: window) {
            let inside = rows.filter { view($0)?.isDescendant(of: modal.rootView.view) == true }
            if !inside.isEmpty || modal.blocksContentInteraction { return inside }
        }
        return rows
        #else
        return rows
        #endif
    }
}
