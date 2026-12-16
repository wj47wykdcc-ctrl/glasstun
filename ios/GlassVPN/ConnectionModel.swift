import Foundation
import NetworkExtension
import Combine

enum ConnectionPhase: Equatable {
    case disconnected
    case connecting
    case connected
    case disconnecting
    case failed(String)
}

@MainActor
final class ConnectionModel: ObservableObject {
    @Published var phase: ConnectionPhase = .disconnected
    @Published var servers: [ServerConfig] = SampleServers.all
    @Published var selected: ServerConfig

    private var manager: NETunnelProviderManager?
    private var statusObserver: NSObjectProtocol?
    private var isManagerLoaded = false

    init() {
        selected = SampleServers.all[0]
        statusObserver = NotificationCenter.default.addObserver(
            forName: .NEVPNStatusDidChange,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor in self?.syncPhase() }
        }
        Task { await loadManager() }
    }

    deinit {
        if let statusObserver {
            NotificationCenter.default.removeObserver(statusObserver)
        }
    }

    private func loadManager() async {
        do {
            let managers = try await NETunnelProviderManager.loadAllFromPreferences()
            manager = managers.first ?? NETunnelProviderManager()
            isManagerLoaded = true
            syncPhase()
        } catch {
            phase = .failed("Unable to load VPN settings: \(error.localizedDescription)")
        }
    }

    private func syncPhase() {
        switch manager?.connection.status {
        case .connected: phase = .connected
        case .connecting, .reasserting: phase = .connecting
        case .disconnecting: phase = .disconnecting
        default: phase = .disconnected
        }
    }

    func toggleConnection() {
        switch phase {
        case .connected, .connecting:
            disconnect()
        default:
            connect()
        }
    }

    func connect() {
        guard selected.isImplemented else {
            phase = .failed("\(selected.protocolName) isn't wired up in vpn-core yet — see rust/vpn-core/src/protocols/. Shadowsocks works today.")
            return
        }
        phase = .connecting
        ActiveConfig.save(selected.startConfigJSON())

        Task {
            do {
                // Avoid racing the initial preference load when the user
                // taps Connect immediately after the screen appears.
                if !isManagerLoaded {
                    await loadManager()
                }
                let mgr = manager ?? NETunnelProviderManager()
                let proto = NETunnelProviderProtocol()
                proto.providerBundleIdentifier = "app.glasstun.PacketTunnel"
                proto.serverAddress = selected.displayName
                mgr.protocolConfiguration = proto
                mgr.localizedDescription = "GlassVPN"
                mgr.isEnabled = true
                try await mgr.saveToPreferences()
                try await mgr.loadFromPreferences()
                manager = mgr
                try mgr.connection.startVPNTunnel()
                // The system reports the actual state asynchronously via
                // NEVPNStatusDidChange; do not mark connected optimistically.
                syncPhase()
            } catch {
                phase = .failed(error.localizedDescription)
            }
        }
    }

    func disconnect() {
        phase = .disconnecting
        manager?.connection.stopVPNTunnel()
        // The final disconnected state arrives through NEVPNStatusDidChange.
    }
}

enum SampleServers {
    /// Replace with your own subscription import / server list storage.
    static let all: [ServerConfig] = [
        .shadowsocks(name: "Example SS node", server: "203.0.113.10", port: 8388, password: "replace-me", method: "chacha20-ietf-poly1305"),
        .vless(name: "Example VLESS node", server: "203.0.113.11", port: 443, uuid: "00000000-0000-0000-0000-000000000000"),
        .trojan(name: "Example Trojan node", server: "203.0.113.12", port: 443, password: "replace-me"),
    ]
}
