public struct LoomAudioSamples {
    public static let maximumFrames = Int(UInt32.max)

    private enum Storage {
        case floats([Float])
        case pcm(LoomAudioPCM)
    }

    public let channels: Int
    public let frames: Int
    public let sampleRate: Int
    private let storage: Storage

    public var byteCount: Int {
        switch storage {
        case let .floats(samples): return samples.count * 4
        case let .pcm(pcm): return pcm.byteCount
        }
    }

    public var ownedByteCount: Int {
        if case let .floats(samples) = storage { return samples.count * 4 }
        return 0
    }

    package init(samples: [Float], channels: Int, sampleRate: Int) {
        self.channels = channels
        self.frames = samples.count / channels
        self.sampleRate = sampleRate
        self.storage = .floats(samples)
    }

    public init(pcm: LoomAudioPCM) {
        self.channels = pcm.channels
        self.frames = pcm.frames
        self.sampleRate = pcm.sampleRate
        self.storage = .pcm(pcm)
    }

    public init(payload: LoomAudioPayload, outputRate: Double) throws {
        let (sampleCount, overflow) = payload.frames.multipliedReportingOverflow(by: payload.channels)
        guard (1...2).contains(payload.channels), payload.frames > 0, payload.frames <= Self.maximumFrames, payload.sampleRate > 0,
              !overflow, payload.samples.count == sampleCount,
              Double(payload.frames) * outputRate / Double(payload.sampleRate) <= Double(Self.maximumFrames - 4096) else {
            throw LoomAudioPayloadError.badFormat
        }
        self.init(samples: payload.samples, channels: payload.channels, sampleRate: payload.sampleRate)
    }

    public func read(channel: Int, from frame: Int, count: Int, into output: inout [Float], at offset: Int) {
        switch storage {
        case let .floats(samples):
            guard channel >= 0, channel < channels, frame >= 0, count > 0, frame <= frames - count,
                  offset >= 0, offset <= output.count - count else { return }
            let base = channel * frames + frame
            for index in 0..<count { output[offset + index] = samples[base + index] }
        case let .pcm(pcm):
            pcm.read(channel: channel, from: frame, count: count, into: &output, at: offset)
        }
    }

    public func peak() -> Float {
        var p: Float = 0
        let step = 4096
        var scratch = [Float](repeating: 0, count: step)
        for c in 0..<channels {
            var frame = 0
            while frame < frames {
                let n = min(step, frames - frame)
                read(channel: c, from: frame, count: n, into: &scratch, at: 0)
                for i in 0..<n { p = max(p, abs(scratch[i])) }
                frame += n
            }
        }
        return p
    }
}
