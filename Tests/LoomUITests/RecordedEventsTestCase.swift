#if DEBUG && os(macOS)
import AppKit
import LoomCore
@testable import LoomUI
import XCTest

struct RecordedEvent {
    enum Kind: String { case move, down, drag, up, touch, swipe, lift }
    struct Unreadable: Error { let line: String }

    let time: Double
    let kind: Kind
    let place: CGPoint
    let distance: CGSize

    static func tape(_ text: String) throws -> [RecordedEvent] {
        try text.split(separator: "\n").map { line in
            let words = line.split(separator: " "), numbers = words.compactMap { Double($0) }
            guard words.count == numbers.count + 1, numbers.count == 3 || numbers.count == 5, let kind = Kind(rawValue: String(words[1])) else { throw Unreadable(line: String(line)) }
            return RecordedEvent(time: numbers[0], kind: kind, place: CGPoint(x: numbers[1], y: numbers[2]), distance: numbers.count == 5 ? CGSize(width: numbers[3], height: numbers[4]) : .zero)
        }
    }
}

class RecordedEventsTestCase: RustPageTestCase {
    struct Page {
        var source: String
        var size: CGSize
        var state: [String: Value] = [:]
        var colors: [String: UInt32]
        var answer: (LoomView, String, [Value]) -> Void = { _, _, _ in }
    }

    struct Moment {
        let name: String
        let places: [String: CGRect]
        let state: [String]
        let calls: [String]
    }

    func play(_ tape: [RecordedEvent], on page: Page, isRust: Bool, settles: Bool = false) throws -> [Moment] {
        var moments: [Moment] = [], calls: [String] = []
        _ = try playInEngine(isRust: isRust, page.source, size: page.size, state: page.state) { hand in
            let view = hand.view, start = ProcessInfo.processInfo.systemUptime
            view.onEmit = { [weak view] name, arguments in
                calls.append("\(name)(\(arguments.map(\.text).joined(separator: ", ")))")
                if let view { page.answer(view, name, arguments) }
            }
            func note(_ name: String) throws {
                CATransaction.flush()
                let state = view.runtime.document.state.enumerated().map { "\($0.element.name) = \(view.runtime.slots[$0.offset].text)" }
                moments.append(Moment(name: name, places: try places(of: page.colors, in: try XCTUnwrap(view.layer)), state: state, calls: calls))
            }
            if !settles { hand.stopTime() }
            try note("open")
            for (index, event) in tape.enumerated() {
                view.revealSampleClock = { start + event.time }
                try send(event, with: hand, at: start + event.time)
                view.updateNow()
                CATransaction.flush()
                wait(settles ? 0.6 : 0.01)
                if !settles { hand.passTime(index + 1 < tape.count ? tape[index + 1].time - event.time : 0.1) }
                try note("\(index + 1) \(event.kind.rawValue)")
            }
            view.layer?.speed = 1
            view.layer?.timeOffset = 0
            wait(0.8)
            try note("rest")
        }
        return moments
    }

    func compare(_ tape: String, on page: Page, settles: Bool = false, known: [String] = [], because reason: String = "", file: StaticString = #filePath, line: UInt = #line) throws {
        let tape = try RecordedEvent.tape(tape)
        let swift = try play(tape, on: page, isRust: false, settles: settles), rust = try play(tape, on: page, isRust: true, settles: settles)
        XCTAssertEqual(swift.count, rust.count, file: file, line: line)
        XCTAssertTrue(swift.contains { $0.places != swift[0].places }, "nothing moves", file: file, line: line)
        var found: [String] = [], details: [String] = []
        for (a, b) in zip(swift, rust) {
            var differing: [String] = []
            for name in page.colors.keys.sorted() where !isSame(a.places[name], b.places[name]) {
                differing.append(name)
                details.append("\(a.name): \(name) is at \(text(b.places[name])), in Swift at \(text(a.places[name]))")
            }
            if a.state != b.state {
                differing.append("state")
                details.append("\(a.name): the state is \(b.state), in Swift \(a.state)")
            }
            if a.calls != b.calls {
                differing.append("calls")
                details.append("\(a.name): the calls are \(b.calls), in Swift \(a.calls)")
            }
            found += differing.map { "\(a.name): \($0)" }
        }
        let expected = known.flatMap { line in
            let parts = line.components(separatedBy: ": ")
            return parts[1].components(separatedBy: ", ").map { "\(parts[0]): \($0)" }
        }
        XCTAssertEqual(found.filter { !expected.contains($0) }, [], "differs from Swift\n\(details.joined(separator: "\n"))", file: file, line: line)
        XCTAssertEqual(expected.filter { !found.contains($0) }, [], "now equal, remove it from the list of known differences: \(reason)", file: file, line: line)
    }

    private func wait(_ seconds: Double) { RunLoop.main.run(until: Date().addingTimeInterval(seconds)) }

    private func send(_ event: RecordedEvent, with hand: Hand, at time: Double) throws {
        let place = event.place
        switch event.kind {
        case .move: try hand.send(.mouseMoved, place.x, place.y, at: time)
        case .down: try hand.send(.leftMouseDown, place.x, place.y, at: time)
        case .drag: try hand.send(.leftMouseDragged, place.x, place.y, at: time)
        case .up: try hand.send(.leftMouseUp, place.x, place.y, at: time)
        case .touch, .swipe, .lift:
            let phase: CGScrollPhase = event.kind == .touch ? .began : event.kind == .swipe ? .changed : .ended, sign: CGFloat = LoomView.isScrollInverted ? 1 : -1
            let wheel = try XCTUnwrap(CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 2, wheel1: Int32(sign * event.distance.height), wheel2: Int32(sign * event.distance.width), wheel3: 0))
            wheel.setIntegerValueField(.scrollWheelEventIsContinuous, value: 1)
            wheel.setIntegerValueField(.scrollWheelEventScrollPhase, value: Int64(phase.rawValue))
            wheel.timestamp = UInt64(time * 1_000_000_000)
            hand.view.scrollWheel(with: try XCTUnwrap(NSEvent(cgEvent: wheel)), at: place)
        }
    }

    private func places(of colors: [String: UInt32], in layer: CALayer) throws -> [String: CGRect] {
        let image = try XCTUnwrap(coreAnimationImage(of: layer).cgImage), pixels = bytes(image), width = image.width
        let parts = colors.mapValues { color in [16, 8, 0].map { Int(color >> UInt32($0) & 255) } }
        var places: [String: CGRect] = [:], names: [Int: String?] = [:]
        for y in 0 ..< image.height {
            var x = 0
            while x < width {
                let start = x, at = (y * width + x) * 4
                let pixel = Int(pixels[at]) << 16 | Int(pixels[at + 1]) << 8 | Int(pixels[at + 2])
                repeat { x += 1 } while x < width && Int(pixels[at + (x - start) * 4]) << 16 | Int(pixels[at + (x - start) * 4 + 1]) << 8 | Int(pixels[at + (x - start) * 4 + 2]) == pixel
                if names[pixel] == nil {
                    names[pixel] = .some(parts.first { part in zip([pixel >> 16, pixel >> 8 & 255, pixel & 255], part.value).allSatisfy { abs($0 - $1) < 24 } }?.key)
                }
                guard case let name?? = names[pixel] else { continue }
                let run = CGRect(x: start, y: y, width: x - start, height: 1)
                places[name] = places[name]?.union(run) ?? run
            }
        }
        return places
    }

    private func isSame(_ a: CGRect?, _ b: CGRect?) -> Bool {
        guard let a, let b else { return a == nil && b == nil }
        return [a.minX - b.minX, a.maxX - b.maxX, a.minY - b.minY, a.maxY - b.maxY].allSatisfy { abs($0) <= 1 }
    }

    private func text(_ place: CGRect?) -> String {
        place.map { "\(Int($0.minX)), \(Int($0.minY)), \(Int($0.width))x\(Int($0.height))" } ?? "no place"
    }
}
#endif
