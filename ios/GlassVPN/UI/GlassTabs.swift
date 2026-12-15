import SwiftUI

/// "Travel": the selection is a lens of glass that travels between tabs,
/// rather than each tab re-rendering a new highlight.
struct GlassTabs<Tab: Hashable>: View {
    let tabs: [Tab]
    let title: (Tab) -> String
    @Binding var selection: Tab

    @Namespace private var lens

    var body: some View {
        HStack(spacing: 4) {
            ForEach(tabs, id: \.self) { tab in
                Text(title(tab))
                    .font(.subheadline.weight(.medium))
                    .padding(.horizontal, 16)
                    .padding(.vertical, 8)
                    .background {
                        if tab == selection {
                            RoundedRectangle(cornerRadius: 14, style: .continuous)
                                .fill(.ultraThinMaterial)
                                .matchedGeometryEffect(id: "lens", in: lens)
                        }
                    }
                    .onTapGesture {
                        withAnimation(GlassSpring.travel) { selection = tab }
                    }
            }
        }
        .padding(4)
        .glassMaterial(cornerRadius: 18)
    }
}
