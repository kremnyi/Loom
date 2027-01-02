import Foundation
import LoomAssetClient
import LoomAssetWire
import LoomCompiler
@_spi(LoomTools) import LoomUI
import LoomCore

public final class LoomDirectoryHost {
    public let resolver: LoomScreenResolver
    public var vocabulary: LoomDocs.HostVocabulary
    public let renderDirectory: URL
    public var drafts: (read: (String) -> String?, write: (String, String) -> Bool)?
    let bundled: () -> [String: URL]
    let table: () -> [String: String]
    let overrides: URL
    let makeContext: () -> LoomUIContext
    private let makeThemes: () -> [(name: String, theme: LoomTheme)]

    public init(bundled: @escaping () -> [String: URL], overrides: URL, renderDirectory: URL, prelude: String?, vocabulary: LoomDocs.HostVocabulary = LoomDocs.HostVocabulary(), context: @escaping () -> LoomUIContext, themes: @escaping () -> [(name: String, theme: LoomTheme)] = { [] }, strings: @escaping () -> [String: String] = { [:] }, signer: LoomOverrideSigner? = nil, requireSignatures: Bool = false, grantsAppAccess: Bool = false, userPrelude: LoomUserPrelude? = nil) {
        self.renderDirectory = renderDirectory
        self.makeThemes = themes
        var resolver = LoomScreenResolver(directory: overrides, prelude: prelude, signer: signer, requireSignatures: requireSignatures)
        resolver.grantsAppAccess = grantsAppAccess
        resolver.userPrelude = userPrelude
        resolver.libraries = context().libraries
        resolver.baselineSource = { bundled()[$0] }
        self.resolver = resolver
        self.bundled = bundled
        self.overrides = overrides
        self.vocabulary = vocabulary
        self.makeContext = context
        self.table = strings
    }

    public func draft(of id: String) -> String? {
        drafts?.read(id)
    }

    public func writeDraft(id: String, source: String) -> Bool {
        drafts?.write(id, source) ?? false
    }

    public var themes: [(name: String, theme: LoomTheme)] { makeThemes() }

    func bundledOrigin(_ id: String) -> String {
        switch resolver.userPrelude?.status(id: id) ?? .inactive {
        case .inactive: return "bundled"
        case .applied: return "bundled, with the user's components"
        case let .waiting(reason): return "bundled, the user's components are not applied yet: \(reason)"
        case let .fallback(reason): return "bundled, the user's components can't apply: \(reason)"
        }
    }

    func screenURL(_ id: String) -> URL? { bundled()[id] }

    public static func loadStrings(_ url: URL) -> [String: String] {
        (NSDictionary(contentsOf: url) as? [String: String]) ?? [:]
    }

    public static func loadCheckoutStrings(_ url: URL) throws -> [String: String] {
        let operation = LoomAssetServiceInterface.Operation.localization
        let bytes = try LoomToolRequest.run("readBytes", ["path": url.path, "limit": operation.maxInputBytes])
        let result = try LoomAssetClient.shared.value(bytes, operation: operation)
        return try LoomAssetMetadataDecoder.decode([String: String].self, from: result)
    }
}
