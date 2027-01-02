@testable import LoomDesktop
@testable import LoomRenderer
import CLoomHost
import Foundation
import LoomCompiler
import LoomCore
import LoomTools
import XCTest

final class HiddenFieldRecordTests: DesktopTextTestCase {
    private let kinds = [
        ("bound", ".secure(hidden)", ", text: $word"),
        ("own", ".secure(hidden)", ""),
        ("named", ".secretField(hidden ? \"key\" : \"\").secure(hidden)", ""),
    ]
    private let reports = [("silent", ""), ("copying", ".onChange { told = newValue }"), ("telling", ".onChange { emit(\"changed\", newValue) }.onTap { emit(\"sent\") }")]

    private func finds(_ told: String) -> Bool { told.contains("riv") || told.contains("qu") }

    private func printing() throws -> () throws -> String {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let stream = try XCTUnwrap(fopen(file.path, "w"))
        fflush(nil)
        let kept = [dup(1), dup(2)]
        dup2(fileno(stream), 1)
        dup2(fileno(stream), 2)
        return {
            fflush(nil)
            for (at, old) in kept.enumerated() { dup2(old, Int32(at + 1)); close(old) }
            fclose(stream)
            defer { try? FileManager.default.removeItem(at: file) }
            return try String(contentsOf: file, encoding: .utf8)
        }
    }

    func testNothingRecordsTheTextOfAHiddenField() throws {
        for (kind, modifiers, binding) in kinds {
            for (report, handlers) in reports {
                for way in ["click", "app"] {
                    let name = "\(kind) \(report) \(way)"
                    let journal = LoomDiagnostics()
                    var hidden = false, entries: [String] = [], rows: [String] = [], frames: [String] = [], printed = ""
                    journal.onEntry = { entry in
                        guard hidden else { return }
                        entries.append("\(entry.kind) \(entry.name) \(entry.arguments ?? []) \(String(describing: entry.value)) \(String(describing: entry.previous))")
                    }
                    let screen = try journal.withRecording {
                        try open("state hidden = false\nstate word = \"\"\nstate told = \"\"\nVStack { TextField(\"Input\"\(binding))\(modifiers)\(handlers).id(\"field\").fillWidth() }")
                    }
                    let e = try element(screen, "field")
                    let isLed = way == "click"
                    func draw() { for _ in 0..<2 { screen.frame(size, scale: 1, time: 0) } }
                    var trace: LoomRecordingTrace<Int>?, ends: (() throws -> String)?
                    func type(_ text: String) -> [() -> Void] { text.map { letter in { if isLed { loom_host_send_text(0, String(letter), .max, .max) } else { screen.type(String(letter)) } } } }
                    func press(_ key: String, _ modifiers: UInt32 = 0) -> () -> Void { { if isLed { _ = loom_host_send_key(HostKeystroke.name((modifiers == 0 ? "" : "ctrl-") + (key == "return" ? "enter" : key)), false, false) } else { screen.key(key, modifiers: modifiers) } } }
                    func look() {
                        do { rows.append(String(decoding: try screen.elementTree(), as: UTF8.self)) } catch { XCTFail("\(error)") }
                        if let trace, trace.isAttached(to: screen.runtime) {
                            trace.capture(size: size, slots: screen.runtime.slots, scroll: nil, scrollKey: nil, rows: screen.elementInspector().inspectionOfEverything())
                        }
                    }
                    let steps = type("river") + [{
                        ends = try? self.printing()
                        screen.runtime.set("hidden", .bool(true))
                    }, {
                        hidden = true
                        trace = try? LoomRecordingTrace<Int>(document: screen.runtime.document, seconds: 30, live: false)
                        try? trace?.attach(to: screen.runtime)
                    }, look] + (type("quartz") + [press("backspace"), press("return"), press("a", 16), press("backspace"), press("z", 18)]).flatMap { [$0, look] } + [{
                        frames = trace?.frames.map { "\($0.slots) \($0.events)" } ?? []
                        trace?.detach()
                        do { printed = try XCTUnwrap(ends)() } catch { XCTFail("\(error)") }
                    }]
                    if isLed {
                        try pressLed(screen, [screen.window(e).apply(CGPoint(x: 30, y: e.frame.height / 2))], size, then: steps)
                    } else {
                        XCTAssertTrue(screen.focus(on: "field"))
                        for step in steps { draw(); step() }
                    }
                    XCTAssertFalse(rows.isEmpty, name)
                    if report == "telling" { XCTAssertFalse(entries.isEmpty, name) }
                    for (place, told) in [("journal", entries), ("recording", frames), ("tree", rows), ("output", [printed])] {
                        XCTAssertEqual(told.filter(finds).count, 0, "\(name): \(place), \(told.count) looked at \(place == "journal" ? Set(told.filter(finds).map { $0.split(separator: " ").prefix(2).joined(separator: " ") }).sorted() : [])")
                    }
                    XCTAssertFalse(finds(screen.runtime.lastActionError ?? ""), name)
                }
            }
        }
    }

    func testARecordingEndsWhenAFieldHidesItsText() throws {
        for (kind, modifiers, _) in kinds where kind != "bound" {
            let screen = try open("state hidden = false\nstate told = \"\"\nVStack { TextField(\"Input\")\(modifiers).onChange { told = newValue }.id(\"field\").fillWidth() }")
            let trace = try LoomRecordingTrace<Int>(document: screen.runtime.document, seconds: 30, live: false)
            try trace.attach(to: screen.runtime)
            func look() { trace.capture(size: size, slots: screen.runtime.slots, scroll: nil, scrollKey: nil, rows: []) }
            look()
            XCTAssertEqual(trace.frames.count, 1, kind)
            screen.runtime.set("hidden", .bool(true))
            screen.frame(size, scale: 1, time: 0)
            look()
            XCTAssertTrue(trace.frames.isEmpty, kind)
            XCTAssertFalse(trace.isAttached(to: screen.runtime), kind)
        }
    }
}
