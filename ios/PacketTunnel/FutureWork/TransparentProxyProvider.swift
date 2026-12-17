import NetworkExtension
import os.log

/// iOS 17+: `NETransparentProxyProvider` only has to describe where the
/// local proxy is — the OS routes matching app traffic to it directly.
/// No packet parsing, no user-space TCP/IP stack, no per-packet copies:
/// this is the lowest-RAM way to do this on iOS today, which is the
/// whole point of this rewrite.
@available(iOS 17.0, *)
final class TransparentProxyProvider: NETransparentProxyProvider {
    override func startProxy(options: [String: Any]?, completionHandler: @escaping (Error?) -> Void) {
        guard let configJSON = ActiveConfig.load() else {
            completionHandler(NSError(domain: "GlassVPN", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "No server selected"
            ]))
            return
        }

        do {
            let port = try VPNCore.start(configJSON: configJSON)
            let settings = NETransparentProxyNetworkSettings(tunnelRemoteAddress: "127.0.0.1")
            let proxy = NEProxySettings()
            // No SOCKS option in NEProxySettings — see PacketTunnelProvider.swift.
            proxy.httpServer = NEProxyServer(address: "127.0.0.1", port: Int(port))
            proxy.httpsServer = NEProxyServer(address: "127.0.0.1", port: Int(port))
            proxy.httpEnabled = true
            proxy.httpsEnabled = true
            proxy.matchDomains = [] // empty = match everything
            settings.proxySettings = proxy
            // IPv4/IPv6 "included routes" default to matching all app
            // traffic for a transparent proxy; nothing else to configure.

            setTunnelNetworkSettings(settings) { error in
                if let error {
                    os_log("setTunnelNetworkSettings failed: %{public}@", String(describing: error))
                }
                completionHandler(error)
            }
        } catch {
            completionHandler(error)
        }
    }

    override func stopProxy(with reason: NEProviderStopReason, completionHandler: @escaping () -> Void) {
        VPNCore.stop()
        completionHandler()
    }

    override func handleAppMessage(_ messageData: Data, completionHandler: ((Data?) -> Void)?) {
        completionHandler?(VPNCore.stats().flatMap { try? JSONEncoder().encode($0) })
    }
}
