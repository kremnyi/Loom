import Foundation
import LoomCore

public struct LoomOverrideVersioning {
    public var flavour: String
    public var build: String
    public var abi: String
    public var revision: () -> Int64
    public var screen: (String) -> String

    public init(flavour: String, build: String, abi: String, revision: @escaping () -> Int64 = { 0 }, screen: @escaping (String) -> String = { _ in "" }) {
        self.flavour = flavour
        self.build = build
        self.abi = abi
        self.revision = revision
        self.screen = screen
    }

    public func base(id: String) -> [String: Any] {
        ["flavour": flavour, "build": build, "revision": NSNumber(value: revision()), "abi": abi, "screen": screen(id)]
    }
}

public struct LoomOverrideRecord {
    public let id: String
    public let request: String
    public let reason: String
    public var redoRequested: Date? { nil }

    public static func sha256(_ data: Data) -> String {
        LoomSHA256.digest(Array(data)).map { String(format: "%02x", $0) }.joined()
    }

    public static func sha256(_ text: String) -> String {
        sha256(Data(text.utf8))
    }
}
