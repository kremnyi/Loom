#if os(Windows)
import Foundation
import XCTest

final class ProofTests: XCTestCase {
    func testRust() throws {
        XCTAssertEqual(try cargo("--lib icon -- --skip pictures"), 0)
        print("PICTURES ALONE", try cargo("--lib pictures -- --test-threads=1"))
    }

    private func cargo(_ what: String) throws -> Int32 {
        let process = Process(), pipe = Pipe()
        process.executableURL = URL(fileURLWithPath: "C:/Windows/System32/cmd.exe")
        process.arguments = ["/c", "cd ..\\gpui && cargo test --locked --features capture \(what) 2>&1"]
        process.standardOutput = pipe
        try process.run()
        let output = pipe.fileHandleForReading.readDataToEndOfFile()
        process.waitUntilExit()
        print(String(decoding: output, as: UTF8.self).split(separator: "\n").suffix(60).joined(separator: "\n"))
        return process.terminationStatus
    }
}
#endif
