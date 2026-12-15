import Foundation

/// Config handoff from the main app to the Network Extension process, via
/// the shared App Group container (they're two separate processes, no
/// shared memory).
enum ActiveConfig {
    static let suiteName = "group.app.glasstun" // must match the App Group entitlement
    static let key = "active_server_config_json"

    static func save(_ json: String) {
        UserDefaults(suiteName: suiteName)?.set(json, forKey: key)
    }

    static func load() -> String? {
        UserDefaults(suiteName: suiteName)?.string(forKey: key)
    }
}
