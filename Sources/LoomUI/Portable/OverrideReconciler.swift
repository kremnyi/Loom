import Foundation
import LoomCore

public final class LoomOverrideReconciler {
    public static let sourceUnavailable = "the new screen's source is not available yet"

    private let resolver: LoomScreenResolver
    private let baseSource: (String) -> String?
    private let bundledDocument: (String) -> Document?
    private var due: [LoomOverrideRecord] = []

    public init(resolver: LoomScreenResolver, baseSource: @escaping (String) -> String?, bundledDocument: @escaping (String) -> Document?) {
        self.resolver = resolver
        self.baseSource = baseSource
        self.bundledDocument = bundledDocument
    }

    public func staleIDs(_ ids: Set<String>? = nil) -> [String] { resolver.staleIDs(ids) }

    public func reconcile(ids: Set<String>? = nil) -> [String: String] {
        let answer = resolver.reconcile(ids, baseSource: baseSource, bundledDocument: bundledDocument)
        due = answer.due.map { LoomOverrideRecord(id: $0["id"] ?? "", request: $0["request"] ?? "", reason: $0["reason"] ?? "") }
        return answer.outcomes
    }

    public func pending() -> [LoomOverrideRecord] { due }

    public func markRedoRequested(id: String) { resolver.markRedoRequested(id: id) }
}
