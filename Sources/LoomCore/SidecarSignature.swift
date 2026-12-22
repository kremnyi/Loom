import Foundation

package enum LoomSidecarSignature {
    package static func message(tag: String, fileName: String, data: Data) -> [UInt8] {
        let name = Data(fileName.utf8)
        var message = Array("\(tag)\n\(name.count)\n".utf8)
        message.append(contentsOf: name)
        message.append(10)
        message.append(contentsOf: data)
        return message
    }

    package static func mac(key: Data, tag: String, fileName: String, data: Data) -> Data {
        Data(LoomSHA256.hmac(key: Array(key), message: message(tag: tag, fileName: fileName, data: data)))
    }

    package static func encode(_ signature: Data) -> Data {
        Data((LoomSHA256.hex(Array(signature)) + "\n").utf8)
    }

    package static func decode(_ sidecar: Data) -> Data? {
        let text = String(decoding: sidecar.prefix(256), as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
        guard text.utf8.count == LoomSHA256.digestLength * 2, text.count == text.utf8.count else { return nil }
        var out = [UInt8]()
        out.reserveCapacity(LoomSHA256.digestLength)
        var index = text.startIndex
        while index < text.endIndex {
            let next = text.index(index, offsetBy: 2)
            guard let byte = UInt8(text[index..<next], radix: 16) else { return nil }
            out.append(byte)
            index = next
        }
        return Data(out)
    }

    package static func equal(_ a: Data, _ b: Data) -> Bool {
        guard a.count == b.count else { return false }
        var diff: UInt8 = 0
        for (x, y) in zip(a, b) { diff |= x ^ y }
        return diff == 0
    }
}
