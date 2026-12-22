import XCTest
@testable import LoomCore

final class SidecarSignatureTests: XCTestCase {
    private let key = Data((0..<32).map { UInt8($0) })

    func testDigestAtPaddingBoundaries() {
        let cases: [(length: Int, hex: String)] = [
            (55, "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"),
            (56, "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"),
            (63, "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34"),
            (64, "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"),
        ]
        for entry in cases {
            let digest = LoomSHA256.digest([UInt8](repeating: UInt8(ascii: "a"), count: entry.length))
            XCTAssertEqual(LoomSHA256.hex(digest), entry.hex, "\(entry.length) bytes")
        }
    }

    func testSignedBytesCarryTagNameLengthNameAndData() {
        XCTAssertEqual(
            LoomSidecarSignature.message(tag: "loom-override-v1", fileName: "é.loom", data: Data("hello".utf8)),
            Array("loom-override-v1\n7\né.loom\nhello".utf8)
        )
    }

    func testMacKnownAnswers() {
        func mac(_ key: Data, _ name: String, _ data: String) -> String {
            LoomSHA256.hex(Array(LoomSidecarSignature.mac(key: key, tag: "loom-override-v1", fileName: name, data: Data(data.utf8))))
        }
        XCTAssertEqual(mac(key, "a.loom", "hello"), "d7cc18bff09d561549c433c1c7f6a646cbad05d47517ff0cfa983df90dab1f5d")
        XCTAssertEqual(mac(key, "", ""), "8c6c9b2c6ebe763741720bdfddd7a88a1d11189ddc6e97f0850ead4b0bca768b")
        XCTAssertEqual(mac(Data(repeating: 7, count: 100), "é.loom", "hello"), "569600981a100cb9c1d1b34797cb85bc017d1c69ed3d330662ce5c8b109807fc")
    }

    func testSidecarRoundTrip() {
        let signature = Data((0..<32).map { UInt8($0 * 8) })
        let sidecar = LoomSidecarSignature.encode(signature)
        XCTAssertEqual(sidecar.count, 65)
        XCTAssertEqual(sidecar.last, 10)
        XCTAssertEqual(LoomSidecarSignature.decode(sidecar), signature)
        XCTAssertEqual(LoomSidecarSignature.decode(Data("  \(String(repeating: "AB", count: 32))\r\n".utf8)), Data(repeating: 0xab, count: 32))
    }

    func testSidecarRejectsBadText() {
        let bad = ["", "\n", String(repeating: "0", count: 63), String(repeating: "0", count: 66), String(repeating: "g", count: 64),
                   String(repeating: "é", count: 32), String(repeating: "0", count: 62) + "é"]
        for text in bad {
            XCTAssertNil(LoomSidecarSignature.decode(Data(text.utf8)), text)
        }
    }

    func testEqualComparesLengthAndEveryByte() {
        XCTAssertTrue(LoomSidecarSignature.equal(key, Data(key)))
        XCTAssertFalse(LoomSidecarSignature.equal(key, key.dropLast()))
        for index in [0, 31] {
            var other = key
            other[index] ^= 1
            XCTAssertFalse(LoomSidecarSignature.equal(key, other))
        }
    }
}
