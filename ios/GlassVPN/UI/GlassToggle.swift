import SwiftUI

/// "Flip": the knob swells into clear glass while crossing the track.
struct GlassToggle: View {
    @Binding var isOn: Bool
    @State private var isCrossing = false

    private let trackWidth: CGFloat = 54
    private let trackHeight: CGFloat = 32
    private let knobSize: CGFloat = 26

    var body: some View {
        ZStack(alignment: isOn ? .trailing : .leading) {
            Capsule()
                .fill(isOn ? Color.accentColor.opacity(0.9) : Color.gray.opacity(0.35))
                .frame(width: trackWidth, height: trackHeight)

            Circle()
                .fill(.ultraThinMaterial)
                .overlay(Circle().strokeBorder(.white.opacity(0.7), lineWidth: 1))
                .frame(width: isCrossing ? knobSize * 1.18 : knobSize, height: isCrossing ? knobSize * 1.18 : knobSize)
                .shadow(radius: 3)
                .padding(3)
        }
        .onTapGesture {
            withAnimation(GlassSpring.travel) { isCrossing = true }
            withAnimation(GlassSpring.travel) { isOn.toggle() }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) {
                withAnimation(GlassSpring.release) { isCrossing = false }
            }
        }
        .animation(GlassSpring.travel, value: isOn)
    }
}
