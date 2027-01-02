import CLoomBridge
import Foundation
import LoomBridge
import LoomCore

extension LoomScreenResolver {
    public func staleIDs(_ ids: Set<String>? = nil) -> [String] {
        (try? changes("stale", ids: ids))?["ids"] as? [String] ?? []
    }

    public func reconcile(_ ids: Set<String>? = nil, baseSource: @escaping (String) -> String?, bundledDocument: @escaping (String) -> Document?) -> (outcomes: [String: String], due: [[String: String]]) {
        let answer = try? changes("follow", ids: ids, signs: true, baseSource: baseSource, bundledDocument: bundledDocument)
        return (answer?["outcomes"] as? [String: String] ?? [:], answer?["due"] as? [[String: String]] ?? [])
    }

    public func markRedoRequested(id: String) { _ = try? edit("requested", id: id) }

    package func changes(_ question: String, ids: Set<String>? = nil, signs: Bool = false, baseSource: @escaping (String) -> String? = { _ in nil },
                         bundledDocument: @escaping (String) -> Document? = { _ in nil }) throws -> [String: Any] {
        let config: [String: Any?] = [
            "operation": "changes", "question": question, "folder": directory?.path, "signed": requireSignatures, "now": Date().timeIntervalSince1970,
            "key": signs || requireSignatures ? signer?.signingKey?.base64EncodedString() : nil,
        ]
        func json(_ fields: [String: Any?]) -> [UInt8]? {
            (try? JSONSerialization.data(withJSONObject: fields.compactMapValues { $0 })).map { [UInt8]($0) }
        }
        var id = "", document: Document?
        let answer = try LoomCompilerCall.run { [self] kind, asked in
            let text = String(decoding: asked, as: UTF8.self)
            switch kind {
            case 0: return json(config)
            case 1: return text.isEmpty || ids?.contains(text) ?? true ? json(["locked": isLocked(text), "base": currentBase(id: text)]) : nil
            case 2:
                guard let source = baseSource(text) else { return nil }
                (id, document) = (text, bundledDocument(text))
                return source.utf8 + [document != nil || isModule(text) ? 1 : 0]
            case 3:
                let problem = document.map { validate(id: id, source: text, bundled: $0) } ?? validateModule(id: id, source: text)
                return problem.map { $0.utf8 + [0] } ?? [1]
            default: return nil
            }
        }
        return try JSONSerialization.jsonObject(with: Data(answer.bytes())) as? [String: Any] ?? [:]
    }

    package func edit(_ op: String, id: String, _ fields: [String: Any?] = [:], signs: Bool = true) throws -> [String: Any] {
        let isComponents = id == LoomOverrideHistory.componentsID
        let screen: [String: Any?] = [
            "op": op, "folder": directory?.path, "signed": requireSignatures, "now": Date().timeIntervalSince1970,
            "id": isComponents ? nil : id, "components": isComponents, "locked": !isComponents && isLocked(id),
            "base": isComponents ? nil : currentBase(id: id), "key": signs ? signer?.signingKey?.base64EncodedString() : nil,
        ]
        return try Self.answer(screen.merging(fields) { $1 })
    }

    static func answer(_ fields: [String: Any?]) throws -> [String: Any] {
        let request: [String: Any] = ["operation": "edits", "edits": [], "index": 0, "source": "", "screen": fields.compactMapValues { $0 }]
        let input = try [UInt8](JSONSerialization.data(withJSONObject: request))
        let result = try loom_cli_request(0, input, input.count).bytes()
        let text = Data(result.dropFirst())
        guard result.first == 0 else { throw LoomOverrideError(String(decoding: text, as: UTF8.self)) }
        return try JSONSerialization.jsonObject(with: text) as? [String: Any] ?? [:]
    }
}
