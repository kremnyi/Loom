#if os(macOS)
import XCTest

final class SHA256TimingProbe: XCTestCase {
    func testReleaseTime() throws {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let work = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: work, withIntermediateDirectories: true)
        let main = work.appendingPathComponent("main.swift")
        try """
        import CommonCrypto
        import Foundation
        for size in [64, 4_096, 65_536, 262_144, 1_048_576, 3_145_728] {
            let input = (0..<size).map { UInt8(truncatingIfNeeded: $0 &* 31) }
            let rounds = max(5, 33_554_432 / max(size, 512))
            var sink = 0
            func time(_ body: () -> [UInt8]) -> Double {
                var best = Double.infinity
                for _ in 0..<5 {
                    let start = DispatchTime.now().uptimeNanoseconds
                    for _ in 0..<rounds { sink &+= Int(body()[0]) }
                    best = min(best, Double(DispatchTime.now().uptimeNanoseconds - start) / Double(rounds) / 1000)
                }
                return best
            }
            let portable = time { LoomSHA256.digest(input) }
            let common = time {
                var out = [UInt8](repeating: 0, count: 32)
                _ = CC_SHA256(input, CC_LONG(input.count), &out)
                return out
            }
            print("SHATIME size=\\(size) portable_us=\\(portable) commoncrypto_us=\\(common) sink=\\(sink & 1)")
        }
        """.write(to: main, atomically: true, encoding: .utf8)
        func run(_ path: String, _ arguments: [String]) throws -> String {
            let process = Process()
            let pipe = Pipe()
            process.executableURL = URL(fileURLWithPath: path)
            process.arguments = arguments
            process.standardOutput = pipe
            try process.run()
            let data = pipe.fileHandleForReading.readDataToEndOfFile()
            process.waitUntilExit()
            XCTAssertEqual(process.terminationStatus, 0)
            return String(decoding: data, as: UTF8.self)
        }
        let binary = work.appendingPathComponent("timing").path
        _ = try run("/usr/bin/xcrun", ["swiftc", "-O", "-wmo", "-package-name", "loom", root.appendingPathComponent("Sources/LoomCore/SHA256.swift").path, main.path, "-o", binary])
        print(try run(binary, []))
    }
}
#endif
