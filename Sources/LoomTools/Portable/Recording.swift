import CLoomBridge
import Foundation
import LoomBridge
@_spi(LoomTools) import LoomCore

public final class LoomRecordingTrace<Scroll> {
    public struct Frame {
        public let size: CGSize
        public let slots: [Value]
        public let scroll: Scroll?
    }

    @_spi(LoomDesktop) public static var snapshotRowLimit: Int { 513 }
    @_spi(LoomDesktop) public static var detailTreeLimit: Int { 80 }
    @_spi(LoomDesktop) public static var detailTreeTokens: Int { 2400 }

    public let document: Document
    public let live: Bool
    private let recording: LoomBridgeObject
    private let clock: (() -> Double)?
    private var inputBudget = 524288
    private weak var runtime: LoomRustSession?
    public private(set) var frames = [Frame]()

    public init(document: Document, seconds: Int, live: Bool, clock: (() -> Double)? = nil) throws {
        guard (1...60).contains(seconds), document.meta["sensitive"]?.isTruthy != true, document.secretSlots.isEmpty else {
            throw LoomToolError("Recording requires a non-sensitive screen and a duration of 1 to 60 seconds")
        }
        self.document = document
        self.live = live
        self.clock = clock
        let request = try Array(JSONSerialization.data(withJSONObject: ["action": "record", "seconds": seconds, "live": live]))
        recording = try LoomBridgeObject(loom_cli_request(5, request, request.count))
    }

    public func attach(to runtime: LoomRustSession) throws {
        guard runtime.traceInput == nil, runtime.secretSlots.isEmpty, !runtime.hiddenFields.any else {
            throw LoomToolError("Cannot record a secure or already recorded view")
        }
        guard runtime.document == document else { throw LoomToolError("Recording document changed") }
        self.runtime = runtime
        runtime.traceInput = { [weak self] kind, name, arguments in
            guard let self else { return }
            let event = Value.record(["kind": .string(kind), "name": .string(name), "arguments": .list(arguments)])
            guard let bytes = event.traceSize(limit: inputBudget),
                  let remaining = try? call("input", ["event": Self.plain(event), "bytes": bytes]) as? Int else {
                _ = try? call("input", ["bytes": -1])
                return
            }
            inputBudget = remaining
        }
    }

    public func isAttached(to candidate: LoomRustSession) -> Bool {
        runtime === candidate
    }

    public func detach() {
        runtime?.traceInput = nil
        runtime = nil
        inputBudget = 524288
        _ = try? call("detach")
    }

    public func reset() {
        detach()
        frames.removeAll()
        _ = try? call("reset")
    }

    deinit { runtime?.traceInput = nil }

    private func call(_ action: String, _ fields: [String: Any] = [:]) throws -> Any {
        let request = fields.merging(["action": action, "recording": recording.id]) { $1 }
        return try JSONSerialization.jsonObject(with: LoomToolRequest.run("record", request), options: .fragmentsAllowed)
    }

    private static func plain(_ value: Value) -> Any {
        switch value {
        case let .list(items): return items.map(plain)
        case let .record(fields): return fields.dictionary.mapValues(plain)
        case let .spans(spans): return ["\u{0}": spans.string, "runs": value.json]
        default: return value.json
        }
    }

    private static func layout(_ rows: [[String: Any]]) -> [[String: Any]] {
        rows.prefix(snapshotRowLimit).map { row in
            var plain: [String: Any] = row.filter { ["kind", "id", "text"].contains($0.key) && $0.value is String }
            plain["depth"] = row["depth"] as? Int
            plain["tappable"] = row["tappable"] as? Bool
            plain["frame"] = row["frame"] as? [Int]
            plain["bits"] = (row["value"] as? Double).map { String(($0 + 0).bitPattern) }
            return plain
        }
    }

    public func capture(size: CGSize, slots: [Value], scroll: Scroll?, scrollKey: Value?, rows: [[String: Any]]) {
        if let runtime, runtime.hiddenFields.any { return reset() }
        inputBudget = 524288
        guard size.width.isFinite, size.height.isFinite,
              let bytes = Value.list([.list(slots), scrollKey ?? .null]).traceSize(limit: 2 << 20) else {
            _ = try? call("capture", ["bytes": -1])
            return
        }
        var fields: [String: Any] = ["size": [Double(size.width), Double(size.height)], "bytes": bytes,
                                     "rows": Self.layout(rows)]
        fields["time"] = clock?()
        guard let gone = try? call("capture", fields) as? Int else {
            _ = try? call("capture", ["bytes": -1])
            return
        }
        guard gone >= 0 else { return }
        frames.removeFirst(gone)
        frames.append(Frame(size: size, slots: slots, scroll: scroll))
    }

    public func summary(recording: Bool) -> [String: Any] {
        (try? call("summary", ["attached": recording])) as? [String: Any] ?? [:]
    }

    public func export(to directory: URL? = nil) throws -> String {
        let folder = try directory ?? FileManager.default
            .url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
            .appendingPathComponent("Loom/Recordings", isDirectory: true)
        let file = folder.appendingPathComponent(UUID().uuidString + ".json")
        _ = try call("export", ["path": file.path, "slots": frames.map { $0.slots.map(Self.plain) }])
        return file.path
    }

    public func replay(
        index: Int? = nil,
        direction: String? = nil,
        element: String? = nil,
        anonymize: Bool = false,
        recording: Bool,
        render: (Frame, [String: Value]) throws -> (snapshotRows: [[String: Any]], detailTree: [[String: Any]])
    ) throws -> [String: Any] {
        var place: [String: Any] = [:]
        place["index"] = index
        place["direction"] = direction
        guard let step = try call("step", place) as? Int, frames.indices.contains(step) else { throw LoomBridgeError.failed }
        let names = document.state.map(\.name)
        let rendered = try render(frames[step], Dictionary(zip(names, frames[step].slots), uniquingKeysWith: { $1 }))
        let fields: [String: Any] = ["step": step, "names": names, "slots": frames[step].slots.map(Self.plain), "rows": Self.layout(rendered.snapshotRows), "anonymize": anonymize, "attached": recording]
        guard var reply = try call("replay", fields) as? [String: Any] else { throw LoomBridgeError.failed }
        let masked = anonymize || live
        reply["tree"] = masked ? rendered.detailTree.map { $0.filter { ["kind", "frame", "depth"].contains($0.key) } } : rendered.detailTree
        return reply
    }
}
