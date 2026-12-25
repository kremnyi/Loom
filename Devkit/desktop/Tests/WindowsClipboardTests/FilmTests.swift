#if LOOM_PLATFORM_SERVICES
import Foundation
import HostInput
import PlatformServices
import XCTest
@testable import WindowsClipboard

private let film = URL(fileURLWithPath: "/film.mp4")
private let part = PlatformMediaRange(start: 1, duration: 2)

final class FilmTests: XCTestCase {
    func testTheProgramPlaysCutsAndWritesTheFilmsOfItsWindow() throws {
        let program = Program(), window: PlatformServicing = WindowsPlatform(FakeOwner(), base: program)
        XCTAssertTrue(window.makeMediaPlayer() === program.player)
        XCTAssertTrue(window.makeLoopingVideoPlayer(url: film, range: part) === program.loop)
        XCTAssertTrue(window.makeVideoEditSession(url: film) === program.cut)
        XCTAssertTrue(window.makeVideoEncoder(try picture()) === program.writer)
        XCTAssertTrue(window.makeVideoFileExport(try export()) === program.writer)
    }

    func testAWindowHasNoFilmsOfItsOwn() throws {
        let window: PlatformServicing = WindowsPlatform(FakeOwner(), base: Platform.headless())
        XCTAssertNil(window.makeMediaPlayer())
        XCTAssertNil(window.makeLoopingVideoPlayer(url: film, range: nil))
        XCTAssertNil(window.makeVideoEditSession(url: film))
        XCTAssertNil(window.makeVideoEncoder(try picture()))
        XCTAssertNil(window.makeVideoFileExport(try export()))
    }

    private func picture() throws -> PlatformVideoEncoderConfiguration {
        try XCTUnwrap(PlatformVideoEncoderConfiguration(output: film, width: 320, height: 240, codec: .h264, bitRate: 500_000, keyFrameInterval: 30))
    }

    private func export() throws -> PlatformVideoFileExportRequest {
        try XCTUnwrap(PlatformVideoFileExportRequest(asset: self, composition: self, output: film, start: 1, end: 3, maximumBytes: 1_000_000))
    }
}

private final class Program: HostServices {
    let base = Platform.headless(), cut = Cut(), writer = Writer()
    let player = PortableMediaPlayer(surface: Surface()) { _, _, _, _ in nil }
    let loop = PortableLoopingVideoPlayer(url: film, range: part, surface: Surface()) { _, _, _, _ in nil }
    func makeMediaPlayer() -> PlatformMediaPlayer? { player }
    func makeLoopingVideoPlayer(url: URL, range: PlatformMediaRange?) -> PlatformLoopingVideoPlayer? { url == film && range == part ? loop : nil }
    func makeVideoEditSession(url: URL) -> PlatformVideoEditSession? { url == film ? cut : nil }
    func makeVideoEncoder(_ configuration: PlatformVideoEncoderConfiguration) -> PlatformVideoEncoder? { configuration.output == film ? writer : nil }
    func makeVideoFileExport(_ request: PlatformVideoFileExportRequest) -> PlatformVideoFileExport? { request.output == film ? writer : nil }
    var workspace: PlatformWorkspace { base.workspace }
    var accessibility: PlatformAccessibility { base.accessibility }
    var pasteboard: PlatformPasteboard { base.pasteboard }
    var screens: PlatformScreens { base.screens }
    var cursor: PlatformCursor { base.cursor }
    var sounds: PlatformSounds { base.sounds }
    var notifications: PlatformNotifications { base.notifications }
    var filePanels: PlatformFilePanels { base.filePanels }
    var mediaControls: PlatformMediaControls { base.mediaControls }
    var capturePermissions: PlatformCapturePermissions { base.capturePermissions }
    var location: PlatformLocation { base.location }
    var userVerification: PlatformUserVerification { base.userVerification }
    var application: PlatformApplication { base.application }
    var input: PlatformInput { base.input }
}

private final class Surface: PlatformVideoSurface {
    func show(_ frame: PlatformVideoFrame) {}
    func clear() {}
}

private final class Writer: PlatformVideoEncoder, PlatformVideoFileExport {
    let progress = 0.0, duration: Double? = nil
    func start(on queue: DispatchQueue, cancelled: @escaping () -> Bool, next: @escaping () -> PlatformVideoEncodingFrame, completed: @escaping (Bool) -> Void) {}
    func start(completed: @escaping (Bool) -> Void) {}
    func cancel() {}
}

private final class Cut: PlatformVideoEditSession {
    let duration = 3.0, naturalSize = CGSize(width: 320, height: 240), transform = AffineTransform.identity
    var nativeAsset: AnyObject { self }
    func composition(size: CGSize, transform: AffineTransform) -> AnyObject? { nil }
    func configurePlayback(composition: AnyObject) -> Bool { false }
    func playbackLayer() -> AnyObject? { nil }
    func seek(time: PlatformVideoTime, end: PlatformVideoTime) {}
    func play(progress: @escaping (Double) -> Void, ended: @escaping () -> Void) {}
    func stop() {}
    func thumbnail(composition: AnyObject, time: PlatformVideoTime, maximumSize: CGSize) -> PlatformImage? { nil }
}
#endif
