import Foundation
import LoomCore

public enum LoomOverrideSignature: Equatable {
    case signed
    case unsigned
    case mismatch
    case noKey
}

public struct LoomOverrideError: Error, CustomStringConvertible {
    public let description: String
    public init(_ description: String) { self.description = description }
}

public final class LoomOverrideSigner {
    public static let tag = "loom-override-v1"
    public static let keyLength = 32

    private let fetch: () -> Data?
    private let lock = NSLock()
    private var key: Data?

    public init(key: @escaping () -> Data?) {
        self.fetch = key
    }

    private func currentKey() -> Data? {
        lock.lock()
        defer { lock.unlock() }
        if let key { return key }
        guard let fetched = fetch(), fetched.count >= LoomOverrideSigner.keyLength else { return nil }
        key = fetched
        return fetched
    }

    public func signature(fileName: String, data: Data) -> Data? {
        currentKey().map { LoomOverrideSigner.mac(key: $0, fileName: fileName, data: data) }
    }

    public func verify(fileName: String, data: Data, sidecar: Data) -> LoomOverrideSignature {
        guard let stored = LoomOverrideSigner.decode(sidecar) else { return .mismatch }
        guard let expected = signature(fileName: fileName, data: data) else { return .noKey }
        return LoomSidecarSignature.equal(stored, expected) ? .signed : .mismatch
    }

    public static func mac(key: Data, fileName: String, data: Data) -> Data {
        LoomSidecarSignature.mac(key: key, tag: tag, fileName: fileName, data: data)
    }

    public static func encode(_ signature: Data) -> Data {
        LoomSidecarSignature.encode(signature)
    }

    public static func decode(_ sidecar: Data) -> Data? {
        LoomSidecarSignature.decode(sidecar)
    }
}
