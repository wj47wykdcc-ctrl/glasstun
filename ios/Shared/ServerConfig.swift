import Foundation

/// Mirrors `vpn-core`'s `ProtocolConfig` (rust/vpn-core/src/config.rs).
/// Encodes with a `"protocol"` tag, matching serde's
/// `#[serde(tag = "protocol", rename_all = "lowercase")]`.
enum ServerConfig: Identifiable, Hashable {
    case shadowsocks(name: String, server: String, port: UInt16, password: String, method: String)
    case vless(name: String, server: String, port: UInt16, uuid: String)
    case vmess(name: String, server: String, port: UInt16, uuid: String)
    case trojan(name: String, server: String, port: UInt16, password: String)
    case hysteria2(name: String, server: String, port: UInt16, password: String)

    var id: String { displayName + protocolName }

    var displayName: String {
        switch self {
        case .shadowsocks(let name, _, _, _, _),
             .vless(let name, _, _, _),
             .vmess(let name, _, _, _),
             .trojan(let name, _, _, _),
             .hysteria2(let name, _, _, _):
            return name
        }
    }

    var protocolName: String {
        switch self {
        case .shadowsocks: return "Shadowsocks"
        case .vless: return "VLESS"
        case .vmess: return "VMess"
        case .trojan: return "Trojan"
        case .hysteria2: return "Hysteria2"
        }
    }

    /// Whether `vpn-core` can actually dial this yet (only Shadowsocks for
    /// now — see rust/vpn-core/src/protocols/*.rs for the rest).
    var isImplemented: Bool {
        if case .shadowsocks = self { return true }
        return false
    }

    /// Matches `StartConfig` in config.rs: `{ "outbound": {...}, "local_port": 0 }`.
    func startConfigJSON() -> String {
        var outbound: [String: Any] = [:]
        switch self {
        case .shadowsocks(_, let server, let port, let password, let method):
            outbound = ["protocol": "shadowsocks", "server": server, "port": port, "password": password, "method": method]
        case .vless(_, let server, let port, let uuid):
            outbound = ["protocol": "vless", "server": server, "port": port, "uuid": uuid]
        case .vmess(_, let server, let port, let uuid):
            outbound = ["protocol": "vmess", "server": server, "port": port, "uuid": uuid, "alter_id": 0, "security": "auto"]
        case .trojan(_, let server, let port, let password):
            outbound = ["protocol": "trojan", "server": server, "port": port, "password": password]
        case .hysteria2(_, let server, let port, let password):
            outbound = ["protocol": "hysteria2", "server": server, "port": port, "password": password]
        }
        let payload: [String: Any] = ["outbound": outbound, "local_port": 0]
        let data = (try? JSONSerialization.data(withJSONObject: payload)) ?? Data()
        return String(data: data, encoding: .utf8) ?? "{}"
    }
}
