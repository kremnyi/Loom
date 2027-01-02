@testable import LoomUI
import XCTest

final class ThemeScheduleTests: XCTestCase {
    private func text(_ request: LoomThemeRequest<String>?) -> String {
        guard let request else { return "nothing" }
        return request.theme + (request.force ? " forced" : "") + (request.rebuilds ? " rebuilt" : "")
    }

    func testAPresentationUpdateForcesItsLastTheme() {
        var update = LoomPresentationUpdate<String>()
        XCTAssertNil(update.request)
        update.add("dark", rebuilds: true)
        update.add("light", rebuilds: false)
        XCTAssertEqual(text(update.request), "light forced rebuilt")
    }

    func testAPresentationUpdateKeepsAForcedRender() {
        var update = LoomPresentationUpdate<String>()
        update.render(force: false)
        XCTAssertFalse(update.force)
        update.render(force: true)
        update.render(force: false)
        XCTAssertTrue(update.force)
    }
}
