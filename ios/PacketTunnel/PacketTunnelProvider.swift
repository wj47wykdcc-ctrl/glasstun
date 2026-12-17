import NetworkExtension
import os.log

/// Pre-iOS 17 fallback. `NEPacketTunnelProvider` can also carry only
/// `proxySettings` (no packet reading/writing of our own), which keeps the
/// same low-memory shape as `TransparentProxyProvider` — we just need a
/// tunnel object to host the settings on older iOS. Use this target only
/// if you need to support iOS < 17; otherwise prefer the Transparent
/// Proxy provider above.
final class PacketTunnelProvider: NEPacketTunnelProvider {
    override func startTunnel(options: [String: NSObject]?, completionHandler: @escaping (Error?) -> Void) {
        guard let configJSON = ActiveConfig.load() else {
            completionHandler(NSError(domain: "GlassVPN", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "No server selected"
            ]))
            return
        }

        do {
            let port = try VPNCore.start(configJSON: configJSON)
            let settings = NEPacketTunnelNetworkSettings(tunnelRemoteAddress: "127.0.0.1")
            let proxy = NEProxySettings()
            // Apple's NEProxySettings has no SOCKS option — httpServer /
            // httpsServer (which vpn-core's local proxy now speaks, via
            // HTTP CONNECT for HTTPS and a plain forward proxy for HTTP)
            // is the only system-proxy API actually available here.
            proxy.httpServer = NEProxyServer(address: "127.0.0.1", port: Int(port))
            proxy.httpsServer = NEProxyServer(address: "127.0.0.1", port: Int(port))
            proxy.httpEnabled = true
            proxy.httpsEnabled = true
            proxy.matchDomains = []
            settings.proxySettings = proxy
            // Minimal IPv4 settings are required even though we're not
            // routing raw packets ourselves — the OS still needs a tunnel
            // interface to exist to apply the proxy settings against.
            settings.ipv4Settings = NEIPv4Settings(addresses: ["10.0.0.2"], subnetMasks: ["255.255.255.0"])
            settings.ipv4Settings?.includedRoutes = [NEIPv4Route.default()]

            setTunnelNetworkSettings(settings) { error in
                completionHandler(error)
            }
        } catch {
            completionHandler(error)
        }
    }

    override func stopTunnel(with reason: NEProviderStopReason, completionHandler: @escaping () -> Void) {
        VPNCore.stop()
        completionHandler()
    }

    override func handleAppMessage(_ messageData: Data, completionHandler: ((Data?) -> Void)?) {
        completionHandler?(VPNCore.stats().flatMap { try? JSONEncoder().encode($0) })
    }
}
