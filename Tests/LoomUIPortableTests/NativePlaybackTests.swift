#if LOOM_PORTABLE
import Foundation
import LoomCompiler
import LoomCore
import LoomNavigation
@testable import LoomUI
import XCTest

final class NativePlaybackTests: XCTestCase {
    private final class Player: LoomHostProvider, LoomNativePlaybackControl {
        var playsInBackgroundWindow = false
        var clipsToScrollViewport = true
        var changes: [Bool] = []

        let nativeHost: LoomHost = LoomHostView(frame: .zero)
        func update(_ element: LoomMediaSlot, theme: LoomTheme, animated: Bool) {}
        func setPlayable(_ playable: Bool) { changes.append(playable) }
    }

    private let window = LoomViewWindow(size: CGSize(width: 200, height: 200))

    private func view(_ source: String, _ factory: @escaping LoomNativeControlFactory) throws -> LoomView {
        LoomView(document: try LoomCompiler.compile(source), frame: window.root.bounds, media: factory, trust: .app)
    }

    func testAHiddenViewRestsItsMediaUntilItIsShownAgain() throws {
        let player = Player()
        let view = try view("Media(\"one\").frame(width: 40, height: 30)") { _, _ in player }
        let holder = LoomHostView(frame: window.root.bounds)
        holder.addSubview(view)
        window.root.addSubview(holder)
        view.updateNow()
        XCTAssertEqual(player.changes, [true])
        holder.isHidden = true
        XCTAssertEqual(player.changes, [true, false])
        holder.isHidden = false
        XCTAssertEqual(player.changes, [true, false, true])
        view.isHidden = true
        XCTAssertEqual(player.changes, [true, false, true, false])
    }

    private func wait(seconds: Double) {
        awaitMain(after: seconds)
    }

    func testMediaWaitsForAFastScrollToEndAndForADwellDuringASlowOne() throws {
        for distance in [CGFloat(5000), 0.5] {
            var players: [Player] = []
            let view = try view("""
            VStack {
                Media("one").frame(width: 40, height: 30)
                Media("two").frame(width: 40, height: 30)
            }
            """) { _, _ in
                players.append(Player())
                return players.last
            }
            window.root.addSubview(view)
            view.updateNow()
            view.pacesHostedStartsWhileScrolling = true
            view.setPlaybackActive(false)
            let now = LoomHostMotion.now()
            view.hostedPace.note(.zero, at: now)
            view.hostedPace.note(CGPoint(x: 0, y: distance), at: now + 0.01)
            view.setPlaybackActive(true)
            XCTAssertEqual(players.map(\.changes), [[true, false], [true, false]], "\(distance)")
            wait(seconds: 0.6)
            XCTAssertEqual(players.map(\.changes), [[true, false, true], [true, false, true]], "\(distance)")
            view.removeFromSuperview()
        }
    }

    func testPlaybackFollowsTheWindowAndThePauseRootWithoutRestartingOnLayout() throws {
        let first = Player(), second = Player()
        let view = try view("""
        VStack {
            VStack { Media("one").frame(width: 40, height: 30) }.id("panel")
            Media("two").frame(width: 40, height: 30)
        }
        """) { element, _ in element.image == "one" ? first : second }
        XCTAssertFalse(first.changes.contains(true))
        window.root.addSubview(view)
        view.updateNow()
        view.pausesWhenInactive = true
        view.inactivePauseRootId = "panel"
        window.isKeyWindow = false
        XCTAssertEqual([first.changes, second.changes], [[true, false], [true, false]])
        second.playsInBackgroundWindow = true
        view.setPlaybackActive(false)
        view.setPlaybackActive(true)
        XCTAssertEqual([first.changes, second.changes], [[true, false], [true, false, true]])
        window.isKeyWindow = true
        view.removeFromSuperview()
        XCTAssertEqual(first.changes, [true, false, true, false])
        XCTAssertEqual(second.changes, first.changes)
    }

    func testReassigningTheSamePlayerDoesNotRestartIt() throws {
        let player = Player()
        let view = try view("""
        state overlay = false
        ZStack {
            Media("first").frame(width: 40, height: 30)
            if overlay { Media("second").frame(width: 40, height: 30) }
        }
        """) { _, _ in player }
        window.root.addSubview(view)
        view.runtime.set("overlay", .bool(true))
        view.updateNow()
        XCTAssertEqual(player.changes, [true])
        view.media = nil
        XCTAssertEqual(player.changes, [true, false])
    }

    private final class Preview: LoomHostedArtwork, LoomHostedPlaybackLayer {
        var onPlaybackEvent: ((Value) -> Void)?
    }

    func testAddingAndRemovingTheLayerFactoryHandsOffPlaybackImmediately() throws {
        let player = Player(), preview = Preview()
        let view = try view("""
        state status = "idle"
        ZStack {
            Media("clip").fillWidth().fillHeight().id("clip").onChange { status = newValue }
        }.cornerRadius(7).clip()
        """) { _, _ in player }
        window.root.addSubview(view)
        let clip = try XCTUnwrap(view.element(id: "clip"))
        let native = try XCTUnwrap(view.nativeView(for: clip))
        XCTAssertEqual(native.cornerRadius, 7)
        view.hostedLayers = { _ in preview }
        XCTAssertNil(view.nativeView(for: clip))
        XCTAssertEqual(native.cornerRadius, 0)
        XCTAssertEqual(player.changes, [true, false])
        XCTAssertTrue(preview.isPlayable)
        let oldLayer = try XCTUnwrap(preview.onPlaybackEvent)
        oldLayer(.string("layer"))
        XCTAssertEqual(view.runtime.value(of: "status"), .string("layer"))

        view.hostedLayers = nil
        XCTAssertNil(preview.attachedHost)
        XCTAssertFalse(preview.isPlayable)
        XCTAssertTrue(view.nativeView(for: clip) === player.nativeHost)
        XCTAssertEqual(native.cornerRadius, 7)
        XCTAssertEqual(player.changes, [true, false, true])
        oldLayer(.string("late"))
        XCTAssertEqual(view.runtime.value(of: "status"), .string("layer"))
    }

    func testReorderingNativeMediaWithAnInsertionAndARemovalKeepsTheOtherPlayers() throws {
        var made: [String] = []
        let a = Player(), b = Player(), c = Player(), d = Player()
        let players = ["a": a, "b": b, "c": c, "d": d]
        let view = try view("""
        state rows = ["a", "b", "c"]
        VStack {
            for row in rows key row { Media(row).frame(width: 40, height: 30).id(row) }
        }
        """) { element, _ in
            made.append(element.image)
            return players[element.image]
        }
        window.root.addSubview(view)
        let removed = try XCTUnwrap(view.element(id: "b"))
        view.runtime.set("rows", .list([.string("c"), .string("d"), .string("a")]))
        view.updateNow()
        XCTAssertEqual(made, ["a", "b", "c", "d"])
        XCTAssertNil(view.nativeView(for: removed))
        XCTAssertEqual(b.changes, [true, false])
        XCTAssertEqual(a.changes, [true])
        XCTAssertEqual(c.changes, [true])
        XCTAssertEqual(d.changes, [true])
    }

    func testAPlayerClippedByAScrollViewRunsOnlyWhileInView() throws {
        let player = Player()
        let view = try view("""
        VStack(spacing: 0) {
            Rect().frame(width: 50, height: 80)
            ScrollView {
                VStack(spacing: 0) {
                    Media("clip").frame(width: 40, height: 30)
                    Rect().frame(width: 40, height: 220)
                }
            }.frame(width: 50, height: 60).id("feed")
        }
        """) { _, _ in player }
        window.root.addSubview(view)
        XCTAssertEqual(player.changes, [true])
        XCTAssertTrue(view.scroll(id: "feed", toOffset: 50, animated: false))
        view.updateNow()
        XCTAssertTrue(view.visibleRect.intersects(player.nativeHost.frame))
        XCTAssertEqual(player.changes, [true, false])
        player.clipsToScrollViewport = false
        view.updateNow()
        XCTAssertEqual(player.changes, [true, false, true])
        player.clipsToScrollViewport = true
        view.updateNow()
        view.scroll(id: "feed", toOffset: 0, animated: false)
        view.updateNow()
        XCTAssertEqual(player.changes, [true, false, true, false, true])
    }
}
#endif
