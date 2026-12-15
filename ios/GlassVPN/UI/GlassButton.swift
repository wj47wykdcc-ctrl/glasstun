import SwiftUI

/// "Press": swells under the pointer/finger, settles back on release.
struct GlassButton<Label: View>: View {
    var tinted: Color? = nil
    var action: () -> Void
    @ViewBuilder var label: () -> Label

    @State private var isPressed = false

    var body: some View {
        Button(action: action) {
            label()
                .padding(.horizontal, 22)
                .padding(.vertical, 14)
                .scaleEffect(isPressed ? 1.06 : 1.0)
                .glassMaterial(tinted: tinted, cornerRadius: 18)
        }
        .buttonStyle(.plain)
        .simultaneousGesture(
            DragGesture(minimumDistance: 0)
                .onChanged { _ in if !isPressed { withAnimation(GlassSpring.press) { isPressed = true } } }
                .onEnded { _ in withAnimation(GlassSpring.release) { isPressed = false } }
        )
    }
}
