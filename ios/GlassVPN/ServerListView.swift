import SwiftUI

/// "Hold": each row is a glass card holding one server's info.
struct ServerListView: View {
    let servers: [ServerConfig]
    @Binding var selected: ServerConfig

    var body: some View {
        ScrollView {
            VStack(spacing: 10) {
                ForEach(servers) { server in
                    row(for: server)
                }
            }
        }
    }

    private func row(for server: ServerConfig) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(server.displayName).font(.body.weight(.medium))
                Text(server.protocolName + (server.isImplemented ? "" : " · not wired up yet"))
                    .font(.caption)
                    .foregroundStyle(server.isImplemented ? AnyShapeStyle(.secondary) : AnyShapeStyle(Color.orange))
            }
            Spacer()
            if server == selected {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
            }
        }
        .padding(14)
        .glassMaterial(cornerRadius: 16)
        .contentShape(Rectangle())
        .onTapGesture {
            withAnimation(GlassSpring.press) { selected = server }
        }
    }
}
