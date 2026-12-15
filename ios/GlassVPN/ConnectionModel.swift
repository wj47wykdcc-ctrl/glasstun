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

    init() {
        selected = SampleServers.all.first!
        Task { await loadManager() }
    }

    private func loadManager() async {
        let managers = (try? await NETunnelProviderManager.loadAllFromPreferences()) ?? []
        manager = managers.first ?? NETunnelProviderManager()
        syncPhase()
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
                phase = .connected
            } catch {
                phase = .failed(error.localizedDescription)
            }
        }
    }

    func disconnect() {
        phase = .disconnecting
        manager?.connection.stopVPNTunnel()
        phase = .disconnected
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
