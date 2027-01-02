import AppKit
import XCTest
import LoomApp; @testable import LoomCompiler
@testable import LoomUI

final class SplitTestPane: LoomSplitPane {
    let view: NSView
    var insets = NSEdgeInsets()
    var slot: (CGFloat, CGFloat) = (0, 0)
    var events: [String] = []
    var overlay = false
    var dismissed = 0

    init(width: CGFloat = 100) {
        view = NSView(frame: NSRect(x: 0, y: 0, width: width, height: 300))
    }

    var splitPaneView: LoomPlatformView { view }
    var splitPaneInsets: NSEdgeInsets { insets }
    func splitPaneSetSlot(leading: CGFloat, trailing: CGFloat, relayout: Bool) { slot = (leading, trailing) }
    func splitPaneWillAppear(_ animated: Bool) { events.append("willAppear") }
    func splitPaneDidAppear(_ animated: Bool) { events.append("didAppear") }
    func splitPaneWillDisappear(_ animated: Bool) { events.append("willDisappear") }
    func splitPaneDidDisappear(_ animated: Bool) { events.append("didDisappear") }
    func splitPaneSetOverlayMode(_ overlay: Bool) { self.overlay = overlay }
    func splitPaneDismissOverlay() { dismissed += 1 }
}

private final class SplitTestWindow: NSWindow {
    var pointer = NSPoint.zero
    override var mouseLocationOutsideOfEventStream: NSPoint { pointer }
}

private final class DragColumns {
    weak var split: LoomSplit?
    let leading = SplitTestPane(width: 300)
    let trailing = SplitTestPane(width: 400)
    var fullWidth: CGFloat = 300, railWidth: CGFloat = 0
    var compact = false
    var resizePoints: [CGFloat] = []
    var states: [LoomSplitState] = []

    func hold(_ split: LoomSplit) {
        self.split = split
        split.canFold = { true }
        split.changed = { [weak self] in self?.place($0) }
        split.resized = { [weak self] in self?.resize(to: $0) }
    }

    private func place(_ state: LoomSplitState) {
        guard let split else { return }
        states.append(state)
        compact = state == .minimisize
        split.mustMinimisize = compact
        switch state {
        case .dual, .minimisize:
            let width = compact ? 90 : fullWidth
            if split.contains(pane: leading) {
                split.setWidth(width, of: leading)
            } else {
                split.insert(pane: leading, min: width, max: width, at: split.fixedPaneCount)
            }
        case .single:
            if split.contains(pane: leading) { split.remove(pane: leading) }
        default:
            return
        }
        if !split.contains(pane: trailing) {
            split.insert(pane: trailing, min: 380, at: split.fixedPaneCount + (state == .single ? 0 : 1))
        }
    }

    private func resize(to x: CGFloat) {
        guard let split else { return }
        resizePoints.append(x)
        if !compact {
            let width = round(min(max(x - railWidth, 300), split.frame.width - 380 - railWidth))
            fullWidth = width
            split.setWidth(width, of: leading)
        }
    }

    func show(_ folders: SplitTestPane, in split: LoomSplit) {
        split.setRange(min: 650, max: 1250, state: .dual)
        hold(split)
        split.insert(pane: folders, min: 90, max: 90, at: 0)
    }
}

private extension LoomSplit {
    func resize(to width: CGFloat) {
        setFrameSize(NSSize(width: width, height: bounds.height))
        layout()
    }

    func show(_ pane: SplitTestPane?, animated: Bool = false, overlay: Bool = false) {
        setTrailing(pane: pane, width: pane == nil ? 0 : 358, minimumLeadingWidth: pane == nil ? 0 : 380, animated: animated, overlayWhenNarrow: overlay)
        layoutSubtreeIfNeeded()
    }
}

private final class DragFixture {
    let window: SplitTestWindow
    let split: LoomSplit
    let delegate = DragColumns()
    var handle: NSRect { split.handleFrame }
    private let sidebar: SplitTestPane?
    private var eventNumber = 0

    init(width: CGFloat = 1000, fixedLeadingWidth: CGFloat = 0, savedWidth: CGFloat = 300, compact: Bool = false, trails: Bool = false, folderCollapsedWidth: CGFloat? = nil, foldersTrail: Bool = true) throws {
        window = SplitTestWindow(contentRect: NSRect(x: -10000, y: -10000, width: width, height: 300), styleMask: [.borderless], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        split = LoomSplit(frame: NSRect(x: 0, y: 0, width: width, height: 300))
        split.collapseToSingle = true
        split.listTrails = trails
        split.mustMinimisize = compact
        split.setRange(min: 650, max: 1250, state: .dual)
        window.contentView = split.view
        delegate.fullWidth = savedWidth
        delegate.hold(split)
        if fixedLeadingWidth > 0 {
            let pane = SplitTestPane(width: fixedLeadingWidth)
            sidebar = pane
            split.insert(pane: pane, min: fixedLeadingWidth, max: fixedLeadingWidth)
            delegate.railWidth = fixedLeadingWidth
            if folderCollapsedWidth != nil { split.userInterfaceLayoutDirection = .leftToRight }
            split.setSidebarAccessory(pane: pane, trails: folderCollapsedWidth != nil && foldersTrail, width: fixedLeadingWidth, collapsedWidth: folderCollapsedWidth ?? fixedLeadingWidth)
        } else {
            sidebar = nil
        }
        split.layoutSubtreeIfNeeded()
        split.layout()
        XCTAssertEqual(split.handleFrame.width, 10)
        window.pointer = NSPoint(x: split.handleFrame.midX, y: 150)
        window.orderBack(nil)
    }

    var width: CGFloat { delegate.leading.view.frame.width }

    func send(_ type: NSEvent.EventType, x: CGFloat) throws {
        window.pointer = NSPoint(x: x, y: 150)
        eventNumber += 1
        let event = try XCTUnwrap(NSEvent.mouseEvent(with: type, location: window.pointer, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil, eventNumber: eventNumber, clickCount: 1, pressure: type == .leftMouseUp ? 0 : 1))
        window.sendEvent(event)
        split.layoutSubtreeIfNeeded()
        split.layout()
    }

    func begin() throws {
        let x = handle.midX
        try send(.leftMouseDown, x: x)
        try send(.leftMouseDragged, x: x - 10)
    }

    func drag(to x: CGFloat, width: CGFloat? = nil, state: LoomSplitState? = nil, line: UInt = #line) throws {
        try send(.leftMouseDragged, x: x)
        if let width { XCTAssertEqual(self.width, width, line: line) }
        if let state { XCTAssertEqual(split.state, state, line: line) }
    }

    deinit {
        window.close()
    }
}

final class SplitTests: XCTestCase {
    private var previousCursor: NSCursor!

    override func setUp() {
        super.setUp()
        previousCursor = NSCursor.current
        let reduceMotion = LoomAccessibilityDisplay.reduceMotion
        LoomAccessibilityDisplay.reduceMotion = { false }
        addTeardownBlock { LoomAccessibilityDisplay.reduceMotion = reduceMotion }
    }

    override func tearDown() {
        previousCursor.set()
        super.tearDown()
    }

    func testDualLayoutFramesAndSlots() {
        let split = LoomSplit(frame: NSRect(x: 0, y: 0, width: 1000, height: 600))
        let sidebar = SplitTestPane(), left = SplitTestPane(), right = SplitTestPane()
        right.insets = NSEdgeInsets(top: 10, left: 0, bottom: 5, right: 0)
        split.insert(pane: sidebar, min: 70, max: 70)
        split.setSidebarAccessory(pane: sidebar, trails: false, width: 70, collapsedWidth: 70)
        split.insert(pane: left, min: 300, max: 300)
        split.insert(pane: right, min: 380)
        split.layout()
        XCTAssertEqual(sidebar.view.frame, NSRect(x: 0, y: 0, width: 70, height: 600))
        XCTAssertEqual(left.view.frame, NSRect(x: 70, y: 0, width: 300, height: 600))
        XCTAssertEqual(right.view.frame, NSRect(x: 0, y: 10, width: 1000, height: 585))
        XCTAssertEqual(right.slot.0, 370)
        XCTAssertEqual(right.slot.1, 0)
        XCTAssertEqual(split.fixedPaneCount, 1)
        XCTAssertTrue(split.view.subviews.firstIndex(of: right.view)! < split.view.subviews.firstIndex(of: left.view)!)
        XCTAssertTrue(split.view.subviews.firstIndex(of: left.view)! < split.view.subviews.firstIndex(of: sidebar.view)!)
    }

    func testSplitPaintsNoBackgroundOverTheWallpaperBehindIt() throws {
        let split = LoomSplit(frame: NSRect(x: 0, y: 0, width: 1000, height: 600))
        split.insert(pane: SplitTestPane(), min: 300, max: 300)
        split.layout()
        XCTAssertEqual(split.view.backgroundToken, "clear")
        XCTAssertEqual(try XCTUnwrap(split.view as? LoomMacPageView).display.backgroundColor?.alpha ?? 0, 0)
        split.view.replaceTheme(.dark)
        split.layout()
        XCTAssertEqual(try XCTUnwrap(split.view as? LoomMacPageView).display.backgroundColor?.alpha ?? 0, 0)
    }

    #if DEBUG
    func testLiveFolderSwitchKeepsPaneSelectionAndScroll() {
        let window = makeWindow(frame: NSRect(x: -10000, y: -10000, width: 1000, height: 300))
        defer { window.close() }
        let split = LoomSplit(frame: NSRect(x: 0, y: 0, width: 1000, height: 300))
        window.contentView = split.view
        window.orderFront(nil)
        let delegate = DragColumns()
        let folders = SplitTestPane(width: 90)
        folders.view.wantsLayer = true
        delegate.leading.view.wantsLayer = true
        let scroll = NSScrollView(frame: folders.view.bounds)
        let chatScroll = NSScrollView(frame: delegate.leading.view.bounds)
        let selected = NSButton(checkboxWithTitle: "Work", target: nil, action: nil)
        scroll.documentView = NSView(frame: NSRect(x: 0, y: 0, width: 90, height: 700))
        chatScroll.documentView = NSView(frame: NSRect(x: 0, y: 0, width: 300, height: 1000))
        scroll.documentView?.addSubview(selected)
        selected.state = .on
        folders.view.addSubview(scroll)
        delegate.leading.view.addSubview(chatScroll)
        split.userInterfaceLayoutDirection = .leftToRight
        delegate.show(folders, in: split)
        split.setSidebarAccessory(pane: folders, trails: false, width: 90, collapsedWidth: 56)
        split.layoutSubtreeIfNeeded()
        window.displayIfNeeded()
        scroll.contentView.scroll(to: NSPoint(x: 0, y: 175))
        chatScroll.contentView.scroll(to: NSPoint(x: 0, y: 204))

        var time: CFTimeInterval = 0
        split.clockNow = { time }
        split.updateSidebarLayout(animated: true) {
            split.setSidebarAccessory(pane: folders, trails: true, width: 90, collapsedWidth: 56)
        }
        for (seconds, x) in [(0, 0), (0, 0), (0.1, 150), (0.1, 300)] as [(CFTimeInterval, CGFloat)] {
            time += seconds
            split.stepAnimations()
            split.layoutSubtreeIfNeeded()
            XCTAssertEqual([folders.view.frame.minX, delegate.leading.view.frame.minX], [x, 90 - x * 0.3])
            XCTAssertEqual([delegate.trailing.view.frame.minX, delegate.trailing.slot.0], [0, 390])
        }
        XCTAssertEqual(folders.view.frame.minX, 300)
        XCTAssertTrue(folders.view.superview === split.view)
        XCTAssertEqual(folders.events, ["willAppear", "didAppear"])
        XCTAssertEqual(delegate.leading.events, ["willAppear", "didAppear"])
        XCTAssertEqual(selected.state, .on)
        XCTAssertEqual(scroll.contentView.bounds.minY, 175)
        XCTAssertEqual(chatScroll.contentView.bounds.minY, 204)
    }
    #endif

    func testAHandleDragRunsThePanesLoomViewsAsALiveResizeUntilTheMouseIsReleased() throws {
        let fixture = try DragFixture()
        let pane = fixture.delegate.leading.view
        let source = "ScrollView { VStack(spacing: 0) { for i in range(40) { Text(\"Row \\(i) with a line long enough to wrap in a narrow sidebar\").padding(8) } } }.fillWidth().fillHeight()"
        let loom = openPage(document: try LoomCompiler.compile(source), frame: pane.bounds)
        var events: [LoomLiveResizeEvent] = []
        loom.onLiveResize = { events.append($0) }
        loom.autoresizingMask = [.width, .height]
        pane.addSubview(loom)
        loom.updateNow()
        try fixture.begin()
        XCTAssertFalse(loom.isLiveResizing, "pressing the handle is not a resize yet")
        try fixture.drag(to: 450, width: 450)
        XCTAssertEqual(loom.frame.width, 450)
        XCTAssertTrue(loom.isLiveResizing)
        XCTAssertEqual(events, [.began])
        try fixture.send(.leftMouseDragged, x: 420)
        XCTAssertEqual(loom.frame.width, 420)
        XCTAssertTrue(loom.isLiveResizing)
        try fixture.send(.leftMouseUp, x: 420)
        XCTAssertFalse(loom.isLiveResizing)
        XCTAssertEqual(events, [.began, .ended])
        XCTAssertFalse(loom.hasPendingUpdate)
        try fixture.begin()
        try fixture.send(.leftMouseDragged, x: 380)
        XCTAssertTrue(loom.isLiveResizing, "the next drag is another live resize")
        try fixture.send(.leftMouseUp, x: 380)
        XCTAssertFalse(loom.isLiveResizing)
    }

    func testMainWindowResizeAndReopenKeepTheMountedContentAndRestorePreferences() throws {
        final class FocusableView: NSView {
            override var acceptsFirstResponder: Bool { true }
        }

        let fixture = try DragFixture()
        let content = fixture.delegate.trailing
        let sidebarFocus = FocusableView(frame: NSRect(x: 10, y: 10, width: 50, height: 20))
        let contentFocus = FocusableView(frame: sidebarFocus.frame)
        fixture.delegate.leading.view.addSubview(sidebarFocus)
        content.view.addSubview(contentFocus)
        XCTAssertTrue(fixture.window.makeFirstResponder(sidebarFocus))
        XCTAssertTrue(fixture.window.firstResponder === sidebarFocus)
        XCTAssertTrue(fixture.window.makeFirstResponder(contentFocus))

        try fixture.begin()
        try fixture.send(.leftMouseDragged, x: 437)
        try fixture.send(.leftMouseUp, x: 437)
        let restored = try DragFixture(savedWidth: fixture.delegate.fullWidth, compact: fixture.delegate.compact)
        XCTAssertEqual(restored.width, 437)
        XCTAssertEqual(restored.split.state, .dual)

        fixture.split.resize(to: 649)
        XCTAssertEqual(fixture.split.state, .single)
        XCTAssertEqual(content.slot.0, 0)
        XCTAssertFalse(fixture.split.isHandleActive)
        XCTAssertTrue(fixture.window.firstResponder === contentFocus)
        fixture.split.resize(to: 1000)
        XCTAssertEqual(fixture.width, 437)
        XCTAssertEqual(content.events, ["willAppear", "didAppear"])

        try fixture.begin()
        try fixture.send(.leftMouseDragged, x: 99)
        try fixture.send(.leftMouseUp, x: 99)
        XCTAssertTrue(fixture.window.firstResponder === contentFocus)
        let compact = try DragFixture(savedWidth: fixture.delegate.fullWidth, compact: fixture.delegate.compact)
        XCTAssertEqual(compact.split.state, .minimisize)
        XCTAssertEqual(compact.width, 90)
        compact.split.needFullsize()
        compact.split.layout()
        XCTAssertEqual(compact.width, fixture.delegate.fullWidth)
    }

    func testRightToLeftMovesTheLeadingSidebarToTheRightAndFollowsTheInterface() throws {
        defer { LoomMacPageView.setInterfaceRightToLeft(false) }
        let fixture = try DragFixture(fixedLeadingWidth: 70)
        let main = fixture.delegate.trailing
        XCTAssertEqual(fixture.handle.midX, 370)
        LoomMacPageView.setInterfaceRightToLeft(true)
        XCTAssertTrue(fixture.split.needsLayout)
        fixture.split.layout()
        XCTAssertEqual(fixture.handle.midX, 630)
        XCTAssertEqual(fixture.delegate.leading.view.frame.minX, 630)
        XCTAssertEqual(main.slot.0, 0)
        XCTAssertEqual(main.slot.1, 370)
        fixture.split.userInterfaceLayoutDirection = .leftToRight
        fixture.split.layout()
        XCTAssertEqual(fixture.handle.midX, 370)
        XCTAssertEqual(main.slot.0, 370)
    }

    func testWindowResizeMovesThePanesWithoutADocumentPass() throws {
        let fixture = try DragFixture()
        let split = fixture.split
        let renders = split.view.renderPasses
        for width in [1010, 1040, 990, 1200] as [CGFloat] {
            split.setFrameSize(NSSize(width: width, height: 300))
            split.layoutSubtreeIfNeeded()
            XCTAssertEqual(fixture.delegate.leading.view.frame, NSRect(x: 0, y: 0, width: 300, height: 300))
            XCTAssertEqual(fixture.delegate.trailing.view.frame, NSRect(x: 0, y: 0, width: width, height: 300))
            XCTAssertEqual(fixture.delegate.trailing.slot.0, 300)
            XCTAssertEqual(split.handleFrame, NSRect(x: 295, y: 0, width: 10, height: 300))
        }
        XCTAssertEqual(split.view.renderPasses, renders, "a resize that moves no drawn element renders nothing")
        XCTAssertTrue(split.view.hitTest(NSPoint(x: 1100, y: 150)) === fixture.delegate.trailing.view)
        XCTAssertTrue(split.view.hitTest(NSPoint(x: 300, y: 150)) === split.view)
    }

    func testTheHandleHoldsItsDocumentPlaceDuringADragAndCatchesUpOnRelease() throws {
        let fixture = try DragFixture()
        let view = fixture.split.view
        func drawn() throws -> CGRect { try XCTUnwrap(view.pageRect(id: "handle")) }
        let start = try drawn()
        XCTAssertEqual(start, fixture.handle)
        try fixture.begin()
        try fixture.drag(to: 420, width: 420)
        XCTAssertEqual(fixture.handle.midX, 420)
        XCTAssertEqual(try drawn(), start)
        try fixture.send(.leftMouseUp, x: 420)
        XCTAssertEqual(try drawn(), fixture.handle)
        XCTAssertTrue(fixture.split.view.hitTest(NSPoint(x: 420, y: 150)) === fixture.split.view)
        XCTAssertTrue(fixture.split.view.hitTest(NSPoint(x: 300, y: 150)) === fixture.delegate.leading.view)
    }

    func testHitsOutsideTheHandleReachThePanes() throws {
        let fixture = try DragFixture()
        XCTAssertTrue(fixture.split.view.hitTest(NSPoint(x: fixture.handle.midX, y: 150)) === fixture.split.view)
        XCTAssertTrue(fixture.split.view.hitTest(NSPoint(x: 50, y: 150)) === fixture.delegate.leading.view)
        XCTAssertTrue(fixture.split.view.hitTest(NSPoint(x: 700, y: 150)) === fixture.delegate.trailing.view)
        try fixture.send(.leftMouseDown, x: 700)
        try fixture.drag(to: 80, state: .dual)
        try fixture.send(.leftMouseUp, x: 80)
    }

    private func trailingSplit(width: CGFloat) -> (LoomSplit, SplitTestPane, NSWindow, (CFTimeInterval) -> Void) {
        let window = makeWindow(frame: NSRect(x: 0, y: 0, width: width, height: 650))
        let split = LoomSplit(frame: window.contentView!.bounds)
        split.canChangeState = false
        let main = SplitTestPane()
        split.insert(pane: main, min: width)
        window.contentView = split.view
        var time: CFTimeInterval = 0
        split.clockNow = { time }
        return (split, main, window, { time += $0; split.stepAnimations(); split.layoutSubtreeIfNeeded() })
    }

    func testTrailingShowsReservesAndOverlays() {
        let (split, main, window, _) = trailingSplit(width: 1100)
        defer { window.close() }
        let pane = SplitTestPane()
        split.show(pane, overlay: true)
        XCTAssertEqual(main.slot.1, 358)
        XCTAssertEqual(pane.view.superview?.frame, NSRect(x: 742, y: 0, width: 358, height: 650))
        XCTAssertEqual(pane.view.superview?.layer?.cornerRadius, 20)
        XCTAssertFalse(pane.overlay)
        XCTAssertTrue(split.canShowTrailing(width: 358, minimumLeadingWidth: 380))
        split.resize(to: 500)
        XCTAssertTrue(pane.overlay)
        XCTAssertEqual(main.slot.1, 0)
        XCTAssertEqual(pane.view.superview?.frame, NSRect(x: 142, y: 0, width: 358, height: 650))
        XCTAssertNotNil(split.view.pageRect(id: "backdrop"))
        XCTAssertNotNil(split.backdropFrame)
    }

    func testTheOverlayBackdropDimsExactlyItsPlanRectWhileTheWindowResizes() throws {
        let (split, main, window, _) = trailingSplit(width: 1100)
        defer { window.close() }
        defer { withExtendedLifetime(main) {} }
        let pane = SplitTestPane()
        split.show(pane, overlay: true)
        split.resize(to: 500)
        XCTAssertTrue(pane.overlay)
        let renders = split.view.renderPasses
        for width in [500, 520, 560, 510] as [CGFloat] {
            split.setFrameSize(NSSize(width: width, height: 650))
            split.layoutSubtreeIfNeeded()
            let backdrop = try XCTUnwrap(split.backdropFrame)
            let frame = try XCTUnwrap(split.view.pageRect(id: "backdrop"))
            XCTAssertEqual(frame.intersection(split.bounds), backdrop)
            XCTAssertEqual(pane.view.superview?.frame, NSRect(x: width - 358, y: 0, width: 358, height: 650))
        }
        XCTAssertEqual(split.view.renderPasses, renders)
    }

    func testRightToLeftPutsTheTrailingPaneOnTheLeftAndReservesItThere() {
        let (split, main, window, _) = trailingSplit(width: 1100)
        defer { window.close() }
        split.userInterfaceLayoutDirection = .rightToLeft
        let pane = SplitTestPane()
        split.show(pane, overlay: true)
        XCTAssertEqual(main.slot.0, 358, "the reserved width is on the left")
        XCTAssertEqual(main.slot.1, 0)
        XCTAssertEqual(pane.view.superview?.frame, NSRect(x: 0, y: 0, width: 358, height: 650))
        XCTAssertEqual(pane.view.superview?.autoresizingMask, [], "the split places a locally docked trailing pane itself")
        split.resize(to: 500)
        XCTAssertTrue(pane.overlay)
        XCTAssertEqual(main.slot.0, 0)
        XCTAssertEqual(main.slot.1, 0)
        XCTAssertEqual(pane.view.superview?.frame, NSRect(x: 0, y: 0, width: 358, height: 650))
        XCTAssertNotNil(split.view.pageRect(id: "backdrop"))
        XCTAssertEqual(split.backdropFrame, NSRect(x: 0, y: 0, width: 500, height: 650))
        split.userInterfaceLayoutDirection = .leftToRight
        split.resize(to: 1100)
        XCTAssertEqual(main.slot.0, 0)
        XCTAssertEqual(main.slot.1, 358)
        XCTAssertEqual(pane.view.superview?.frame, NSRect(x: 742, y: 0, width: 358, height: 650))
    }

    func testClockRunsTheShowAndStops() {
        hold(LoomFrameClock.assumeVisible, true) { LoomFrameClock.assumeVisible = $0 }
        let (split, main, window, _) = trailingSplit(width: 1100)
        defer { window.close() }
        split.clockNow = nil
        window.orderFront(nil)
        let pane = SplitTestPane()
        split.show(pane, animated: true)
        XCTAssertTrue(split.runs)
        let end = Date().addingTimeInterval(5)
        while Date() < end, main.slot.1 < 358 {
            RunLoop.main.run(until: Date().addingTimeInterval(0.005))
            split.layoutSubtreeIfNeeded()
        }
        XCTAssertEqual(main.slot.1, 358)
        XCTAssertFalse(split.isAnimating)
        let clockEnd = Date().addingTimeInterval(5)
        while Date() < clockEnd, split.runs {
            RunLoop.main.run(until: Date().addingTimeInterval(0.005))
        }
        XCTAssertFalse(split.runs)
    }

    func testPaneIsReleasedAfterItsViewIsRemoved() {
        for width: CGFloat in [500, 1100] {
            let (split, main, window, advance) = trailingSplit(width: width)
            defer { withExtendedLifetime(main) {} }
            var pane: SplitTestPane? = SplitTestPane()
            weak let retained = pane
            let paneView = pane!.view
            split.show(pane, overlay: true)
            pane = nil
            XCTAssertNotNil(retained)
            split.show(nil, animated: true)
            advance(1)
            XCTAssertNil(paneView.superview)
            XCTAssertNil(retained)
            window.close()
        }
    }
}

extension EngineLeakTests {
    func testSplitViewAndTrailingPaneAreFreedWhileAnimating() {
        weak var weakSplit: LoomSplit?
        weak var weakPane: SplitTestPane?
        autoreleasepool {
            let window = makeWindow(frame: NSRect(x: 0, y: 0, width: 1100, height: 650))
            let split = LoomSplit(frame: window.contentView!.bounds)
            let main = SplitTestPane()
            split.insert(pane: main, min: 1100)
            split.setRange(min: 650, max: 1250, state: .dual)
            window.contentView = split.view
            let saved = LoomFrameClock.assumeVisible
            LoomFrameClock.assumeVisible = true
            defer { LoomFrameClock.assumeVisible = saved }
            let pane = SplitTestPane()
            split.show(pane, animated: true, overlay: true)
            weakSplit = split
            weakPane = pane
            window.contentView = nil
            window.close()
        }
        drain { weakSplit == nil && weakPane == nil }
        XCTAssertNil(weakSplit, "LoomSplit leaked")
        XCTAssertNil(weakPane, "trailing pane leaked")
    }
}
