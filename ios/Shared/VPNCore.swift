import Foundation

/// Thin, typed Swift face on top of the Rust `vpn-core` C FFI
/// (see rust/include/vpn_core.h). Used by both the main app (to show
/// stats) and the Network Extension target (to actually run the proxy).
enum VPNCore {
    enum StartError: Error {
        case alreadyRunning
        case badConfig
        case ioError
        case unknown(Int32)
    }

    private static let logQueue = DispatchQueue(label: "vpncore.log")
    private static var didInstallLogger = false

    /// Routes Rust's `log` output into os_log. Safe to call more than once.
    static func installLoggerIfNeeded() {
        guard !didInstallLogger else { return }
        didInstallLogger = true
        vpn_core_set_logger { level, message in
            guard let message else { return }
            let text = String(cString: message)
            // 1=Error 2=Warn 3=Info 4=Debug 5=Trace, matches the `log` crate.
            os_log_vpn_core(level: level, text)
        }
    }

    /// Starts the local SOCKS5 relay for the given protocol config and
    /// returns the bound localhost port to point `NEProxySettings` at.
    static func start(configJSON: String) throws -> UInt16 {
        installLoggerIfNeeded()
        let result = configJSON.withCString { vpn_core_start($0) }
        switch result {
        case 1...Int32(UInt16.max): return UInt16(result)
        case -1: throw StartError.alreadyRunning
        case -2: throw StartError.badConfig
        case -3: throw StartError.ioError
        default: throw StartError.unknown(result)
        }
    }

    static func stop() {
        _ = vpn_core_stop()
    }

    struct Stats: Decodable {
        let running: Bool
        let localPort: UInt16?
        let bytesUp: UInt64?
        let bytesDown: UInt64?

        enum CodingKeys: String, CodingKey {
            case running, localPort = "local_port", bytesUp = "bytes_up", bytesDown = "bytes_down"
        }
    }

    static func stats() -> Stats? {
        guard let cstr = vpn_core_stats_json() else { return nil }
        defer { vpn_core_free_string(cstr) }
        let json = String(cString: cstr)
        return try? JSONDecoder().decode(Stats.self, from: Data(json.utf8))
    }
}

import os.log
private let coreLog = OSLog(subsystem: "app.glasstun", category: "vpn-core")
private func os_log_vpn_core(level: Int32, _ text: String) {
    let type: OSLogType = level == 1 ? .error : level == 2 ? .default : .info
    os_log("%{public}@", log: coreLog, type: type, text)
}
