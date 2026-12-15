import SwiftUI

struct ConnectionView: View {
    @StateObject private var model = ConnectionModel()
    @State private var category = "Favorites"

    var body: some View {
        ZStack {
            backdrop
            VStack(spacing: 28) {
                GlassTabs(tabs: ["Favorites", "All"], title: { $0 }, selection: $category)
                    .padding(.top, 60)

                Spacer()

                ConnectButton(phase: model.phase) {
                    model.toggleConnection()
                }

                statusText

                Spacer()

                ServerListView(servers: model.servers, selected: $model.selected)
                    .frame(maxHeight: 220)
            }
            .padding()
        }
    }

    @ViewBuilder private var statusText: some View {
        switch model.phase {
        case .disconnected: Text("Not connected").foregroundStyle(.secondary)
        case .connecting: Text("Connecting…").foregroundStyle(.secondary)
        case .connected: Text("Connected — \(model.selected.displayName)").foregroundStyle(.green)
        case .disconnecting: Text("Disconnecting…").foregroundStyle(.secondary)
        case .failed(let message): Text(message).foregroundStyle(.red).font(.footnote).multilineTextAlignment(.center)
        }
    }

    private var backdrop: some View {
        LinearGradient(colors: [.indigo, .black], startPoint: .top, endPoint: .bottom)
            .ignoresSafeArea()
    }
}

/// "Merge": the one gooey effect in the original kit — here, the glow ring
/// around the button melts from idle -> connecting -> connected.
private struct ConnectButton: View {
    let phase: ConnectionPhase
    let action: () -> Void

    var body: some View {
        GlassButton(tinted: tint, action: action) {
            VStack(spacing: 8) {
                Image(systemName: icon)
                    .font(.system(size: 40))
                Text(label).font(.headline)
            }
            .frame(width: 160, height: 160)
        }
        .animation(GlassSpring.arrive, value: phaseKey)
    }

    private var phaseKey: Int {
        switch phase {
        case .disconnected: return 0
        case .connecting: return 1
        case .connected: return 2
        case .disconnecting: return 3
        case .failed: return 4
        }
    }

    private var icon: String {
        switch phase {
        case .connected: return "checkmark.shield.fill"
        case .connecting, .disconnecting: return "arrow.triangle.2.circlepath"
        case .failed: return "exclamationmark.triangle.fill"
        case .disconnected: return "power"
        }
    }

    private var label: String {
        switch phase {
        case .connected: return "Connected"
        case .connecting: return "Connecting"
        case .disconnecting: return "Disconnecting"
        case .failed: return "Retry"
        case .disconnected: return "Connect"
        }
    }

    private var tint: Color? {
        switch phase {
        case .connected: return .green
        case .failed: return .red
        default: return nil
        }
    }
}

#Preview {
    ConnectionView()
}
