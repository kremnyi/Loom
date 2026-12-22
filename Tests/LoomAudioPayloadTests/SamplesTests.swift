import Foundation
import LoomAudioPayload
import XCTest

final class LoomAudioSamplesTests: XCTestCase {
    private func payload(channels: Int, frames: Int, sampleRate: Int = 48000, samples: [Float]? = nil) -> LoomAudioPayload {
        LoomAudioPayload(sampleRate: sampleRate, channels: channels, frames: frames,
                         samples: samples ?? [Float](repeating: 0, count: frames * channels))
    }

    private func reject(_ payload: LoomAudioPayload, outputRate: Double = 48000, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertThrowsError(try LoomAudioSamples(payload: payload, outputRate: outputRate), file: file, line: line) {
            XCTAssertEqual($0 as? LoomAudioPayloadError, .badFormat, file: file, line: line)
        }
    }

    func testChannelAndFrameLimits() {
        XCTAssertEqual(LoomAudioSamples.maximumFrames, 4_294_967_295)
        reject(payload(channels: 0, frames: 1, samples: []))
        reject(payload(channels: 3, frames: 1))
        reject(payload(channels: 1, frames: 0))
        reject(payload(channels: 1, frames: 1, sampleRate: 0))
        reject(payload(channels: 2, frames: 2, samples: [0, 0, 0]))
        reject(payload(channels: 1, frames: LoomAudioSamples.maximumFrames + 1, samples: []))
    }

    func testSampleCountOverflowIsRejected() {
        reject(payload(channels: 2, frames: Int.max, samples: []))
    }

    func testResampledLengthLimit() throws {
        let limit = Double(LoomAudioSamples.maximumFrames - 4096)
        let one = payload(channels: 1, frames: 1, sampleRate: 1)
        XCTAssertEqual(try LoomAudioSamples(payload: one, outputRate: limit).frames, 1)
        reject(one, outputRate: limit + 1)
    }

    func testReadsAtBothEndsAndOutOfRange() throws {
        let source = payload(channels: 2, frames: 3, samples: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6])
        let floats = try LoomAudioSamples(payload: source, outputRate: 48000)
        let pcm = LoomAudioSamples(pcm: try LoomAudioPayload.pcm(source.encoded(), limits: .plugin))
        XCTAssertEqual(floats.byteCount, 24)
        XCTAssertEqual(floats.ownedByteCount, 24)
        XCTAssertEqual(pcm.byteCount, source.byteCount)
        XCTAssertEqual(pcm.ownedByteCount, 0)
        for samples in [floats, pcm] {
            XCTAssertEqual(samples.channels, 2)
            XCTAssertEqual(samples.frames, 3)
            XCTAssertEqual(samples.sampleRate, 48000)
            var out: [Float] = [9, 9]
            samples.read(channel: 0, from: 0, count: 1, into: &out, at: 0)
            samples.read(channel: 1, from: 2, count: 1, into: &out, at: 1)
            XCTAssertEqual(out, [0.1, 0.6])
            for (channel, frame, count, offset) in [(-1, 0, 1, 0), (2, 0, 1, 0), (0, -1, 1, 0), (0, 3, 1, 0), (0, 2, 2, 0),
                                                    (0, 0, 0, 0), (0, 0, 1, -1), (0, 0, 1, 2)] {
                samples.read(channel: channel, from: frame, count: count, into: &out, at: offset)
                XCTAssertEqual(out, [0.1, 0.6])
            }
        }
    }

    func testPeakOverAnOddBlock() throws {
        var values = [Float](repeating: 0.25, count: 4097 * 2)
        values[values.count - 1] = -0.75
        let source = payload(channels: 2, frames: 4097, samples: values)
        XCTAssertEqual(try LoomAudioSamples(payload: source, outputRate: 48000).peak(), 0.75)
        XCTAssertEqual(LoomAudioSamples(pcm: try LoomAudioPayload.pcm(source.encoded(), limits: .standard)).peak(), 0.75)
    }
}
