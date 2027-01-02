#if os(Linux) || os(Windows)
import CLoomHost
import Foundation
import PlatformServices

public final class HostPasteboard: PlatformPasteboard {
    private static let shared = HostPasteboard()
    private static let calls = NSLock()
    private static var received: Data?
    #if os(Linux)
    private static let scheduleLock = NSLock()
    private static var scheduler: (@escaping () -> Void) -> Void = HostMainQueue.async
    #endif

    private init() {}

    public static func connect(schedule: ((@escaping () -> Void) -> Void)? = nil) -> HostPasteboard? {
        #if os(Linux)
        signal(SIGPIPE, SIG_IGN)
        scheduleLock.withLock { scheduler = schedule ?? HostMainQueue.async }
        return loom_pasteboard_connect({ offer in
            let run = HostPasteboard.scheduleLock.withLock { HostPasteboard.scheduler }
            run { offer() }
        }) ? shared : nil
        #else
        return shared
        #endif
    }

    private static func png(_ image: PlatformImage) -> Data? {
        guard let pixels = image.pixels?.premultipliedRGBA, let width = UInt32(exactly: image.width), let height = UInt32(exactly: image.height) else { return nil }
        return take { loom_pasteboard_encode(width, height, [UInt8](pixels), pixels.count) { HostPasteboard.store($0) } }
    }

    public var changeCount: Int { Int(loom_pasteboard_query_bytes(nil, 0, nil).change_count) }
    public var hasString: Bool { loom_pasteboard_query_bytes(nil, 0, nil).has_string }
    public var canReadImage: Bool { loom_pasteboard_query_bytes(nil, 0, nil).can_read_image }
    public var types: [PlatformPasteboardType] { itemContents().types }

    public var filePaths: [String]? {
        let files = itemContents().files
        return files.isEmpty ? nil : files.map(\.path)
    }

    package static func windowsPath(_ url: URL) -> String? {
        guard url.isFileURL, let parts = URLComponents(url: url, resolvingAgainstBaseURL: true),
              parts.percentEncodedQuery == nil, parts.percentEncodedFragment == nil else { return nil }
        let authority = parts.percentEncodedHost.map { "//" + $0 } ?? ""
        let address = Array(("file:" + authority + parts.percentEncodedPath).utf8)
        var path = [UInt8](repeating: 0, count: address.count)
        let count = loom_file_path(address, address.count, &path, path.count)
        return count > 0 ? String(decoding: path.prefix(count), as: UTF8.self) : nil
    }

    public var pasteboardItems: [PlatformPasteboardItem] {
        let (types, files) = itemContents()
        if !files.isEmpty { return files.map { PlatformPasteboardItem(types: types, fileURL: URL(fileURLWithPath: $0.path, isDirectory: $0.isDirectory)) } }
        return types.isEmpty ? [] : [PlatformPasteboardItem(types: types, fileURL: nil)]
    }

    public func availableType(from types: [PlatformPasteboardType]) -> PlatformPasteboardType? {
        guard !types.isEmpty else { return nil }
        let packed = Self.pack(types.map(\.rawValue))
        let index = Int(loom_pasteboard_query_bytes(packed, packed.count, nil).available)
        return index >= 0 && index < types.count ? types[index] : nil
    }

    public func string(forType type: PlatformPasteboardType) -> String? {
        read(type, text: true).map { String(decoding: $0, as: UTF8.self) }
    }

    public func data(forType type: PlatformPasteboardType) -> Data? { read(type, text: false) }
    public func declareTypes(_ types: [PlatformPasteboardType]) -> Int { declare(types, replace: true) }
    public func addTypes(_ types: [PlatformPasteboardType]) -> Int { declare(types, replace: false) }

    public func setData(_ data: Data?, forType type: PlatformPasteboardType) -> Bool {
        let bytes = data.map { [UInt8]($0) } ?? []
        return Self.finish { loom_pasteboard_set_bytes(type.rawValue, data != nil, bytes, bytes.count) } == true
    }

    public func copyImage(_ image: PlatformImage) -> Bool { write(fileURLs: [], images: [image]) }
    public func write(fileURLs: [URL], images: [PlatformImage]) -> Bool { prepareWrite(fileURLs: fileURLs, images: images)() }

    public func prepareWrite(fileURLs: [URL], images: [PlatformImage]) -> () -> Bool {
        let packedFiles = Self.pack(files: fileURLs.filter(\.isFileURL))
        let pngBytes = images.first.flatMap(Self.png).map { [UInt8]($0) } ?? []
        guard !packedFiles.isEmpty || !pngBytes.isEmpty else { return { false } }
        return { Self.finish { loom_pasteboard_write_bytes(packedFiles, packedFiles.count, pngBytes, pngBytes.count) } == true }
    }

    private func declare(_ types: [PlatformPasteboardType], replace: Bool) -> Int {
        let packed = Self.pack(types.map(\.rawValue))
        return Self.finish { Int(loom_pasteboard_declare_bytes(packed, packed.count, replace)) } ?? changeCount
    }

    private func read(_ type: PlatformPasteboardType, text: Bool) -> Data? {
        Self.take { Self.finish { loom_pasteboard_read(type.rawValue, text) { HostPasteboard.store($0) } } == true }
    }

    private func itemContents() -> (types: [PlatformPasteboardType], files: [(path: String, isDirectory: Bool)]) {
        let raw = Self.take { Self.finish { loom_pasteboard_query_bytes(nil, 0) { HostPasteboard.store($0) } } != nil }
        return raw.map { Self.unpackItems([UInt8]($0)) } ?? (types: [], files: [])
    }

    private static func take(_ read: () -> Bool) -> Data? {
        calls.withLock {
            received = nil
            return read() ? received : nil
        }
    }

    private static func finish<T>(_ call: () -> T) -> T? {
        #if os(Windows)
        var result: T?
        while Int(loom_pasteboard_turn(Task.isCancelled)) == LOOM_PASTEBOARD_TRY { result = call() }
        return result
        #else
        return call()
        #endif
    }

    private static func store(_ bytes: LoomPasteboardBytes) {
        received = bytes.length == 0 ? Data() : Data(bytes: bytes.data, count: bytes.length)
    }

    private static func append(_ text: String, to out: inout [UInt8]) {
        let utf8 = Array(text.utf8)
        let count = UInt32(utf8.count)
        out.append(contentsOf: [UInt8(count & 255), UInt8((count >> 8) & 255), UInt8((count >> 16) & 255), UInt8(count >> 24)])
        out.append(contentsOf: utf8)
    }

    private static func pack(_ strings: [String]) -> [UInt8] {
        strings.reduce(into: []) { append($1, to: &$0) }
    }

    private static func pack(files: [URL]) -> [UInt8] {
        files.reduce(into: []) { out, url in
            out.append(url.hasDirectoryPath ? 1 : 0)
            #if os(Windows)
            append(url.absoluteString, to: &out)
            #else
            append(url.path, to: &out)
            #endif
        }
    }

    private static func unpackItems(_ bytes: [UInt8]) -> (types: [PlatformPasteboardType], files: [(path: String, isDirectory: Bool)]) {
        var rest = bytes[...]
        func readCount() -> Int? {
            guard rest.count >= 4 else { return nil }
            let n = rest.prefix(4).enumerated().reduce(UInt32(0)) { $0 | (UInt32($1.element) << ($1.offset * 8)) }
            rest = rest.dropFirst(4)
            return Int(n)
        }
        func readString() -> String? {
            guard let length = readCount(), rest.count >= length else {
                rest = rest[rest.endIndex...]
                return nil
            }
            defer { rest = rest.dropFirst(length) }
            return String(decoding: rest.prefix(length), as: UTF8.self)
        }
        func readList<T>(_ item: () -> T?) -> [T] {
            guard let count = readCount() else { return [] }
            var out: [T] = []
            for _ in 0 ..< count {
                guard let value = item() else { break }
                out.append(value)
            }
            return out
        }
        return (readList { readString().map { PlatformPasteboardType($0) } },
                readList { rest.popFirst().flatMap { flag in readString().map { ($0, flag != 0) } } })
    }
}
#endif
