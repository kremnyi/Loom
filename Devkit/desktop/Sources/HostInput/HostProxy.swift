#if os(Linux) || os(Windows)
import CLoomHost
import Foundation
import PlatformServices

package final class HostProxy: PlatformSystemProxy {
    package static let system = HostProxy()
    private static let answers = HostReplies<SystemProxyResolution>()
    private static let observers: HostObservers = HostObservers(start: { loom_proxy_observe { HostProxy.observers.notify() } }, stop: { loom_proxy_observe(nil) })

    package func resolve(for url: URL, completion: @escaping @Sendable (SystemProxyResolution) -> Void) {
        DispatchQueue.global(qos: .userInitiated).async {
            loom_proxy_resolve(Self.answers.add(completion), url.absoluteString) { id, route, host, port in
                let proxy = SystemProxyEndpoint(host: String(cString: host), port: port)
                let answer: SystemProxyResolution = switch route {
                case .direct: .direct
                case .socks: .socks5(proxy)
                case .HTTP: .http(proxy)
                case .unavailable: .unavailable
                }
                HostProxy.answers.answer(id, answer)
            }
        }
    }

    package func observeSettings(_ changed: @escaping @Sendable () -> Void) -> PlatformObservation? { Self.observers.add(changed) }
}
#endif
