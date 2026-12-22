#if canImport(Darwin)
import Darwin
#else
import Dispatch
#endif

public enum LoomTraceClock {
    public static let origin = seconds
    public static var glideActive = false

    public static var seconds: Double { Double(uptimeNanoseconds()) / 1_000_000_000 }

    @inline(__always)
    public static func uptimeNanoseconds() -> UInt64 {
        #if canImport(Darwin)
        clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
        #else
        DispatchTime.now().uptimeNanoseconds
        #endif
    }
}
