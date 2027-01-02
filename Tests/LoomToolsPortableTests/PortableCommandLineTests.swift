import Foundation
import LoomCore
@testable import LoomTools
import XCTest

final class PortableCommandLineTests: XCTestCase {
    func testASensitivityOfAManifestCrossesFromRust() throws {
        let file = try temporaryFolder().appendingPathComponent("shop.json")
        func load(_ tag: String) throws -> LoomLibrary {
            try Data(#"{"name":"shop","summary":"S","functions":[{"name":"shop.buy","parameters":[],"optional":0,"kind":"action","access":"app","summary":"Buys","sensitive":"\#(tag)"}]}"#.utf8).write(to: file)
            return try LoomLibraryManifest.load(file)
        }
        for sensitive in LoomSensitivity.allCases {
            XCTAssertEqual(try load("\(sensitive)").functions.first?.sensitive, sensitive)
        }
        XCTAssertThrowsError(try load("cash")) { XCTAssertEqual("\($0)", "invalid function sensitivity cash") }
    }
}
