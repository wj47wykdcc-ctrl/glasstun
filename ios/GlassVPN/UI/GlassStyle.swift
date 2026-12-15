import SwiftUI

/// Shared "feel" constants so every glass control springs the same way —
/// mirrors bilalgursen/liquid-glass's one-verb-per-component logic:
/// press = swell under the pointer, flip = swells while crossing, drag =
/// spring back on release. Reimplemented natively (SwiftUI + Core
/// Animation / Metal), since the original is WebGL/React and has no
/// path onto iOS directly.
enum GlassSpring {
    static let press = Animation.spring(response: 0.32, dampingFraction: 0.62)
    static let release = Animation.spring(response: 0.45, dampingFraction: 0.78)
    static let travel = Animation.spring(response: 0.38, dampingFraction: 0.82)
    static let arrive = Animation.spring(response: 0.5, dampingFraction: 0.72)
}

/// A frosted glass surface with a subtle refracted rim highlight, used as
/// the base material under every control below.
struct GlassMaterial: ViewModifier {
    var tinted: Color? = nil
    var cornerRadius: CGFloat = 20

    func body(content: Content) -> some View {
        content
            .background(
                ZStack {
                    if let tinted {
                        tinted.opacity(0.35)
                    }
                    Rectangle().fill(.ultraThinMaterial)
                }
            )
            .clipShape(RoundedRectangle(cornerRadius: cornerRadius, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                    .strokeBorder(
                        LinearGradient(
                            colors: [.white.opacity(0.55), .white.opacity(0.08)],
                            startPoint: .topLeading, endPoint: .bottomTrailing
                        ),
                        lineWidth: 1
                    )
            )
            .shadow(color: .black.opacity(0.18), radius: 12, y: 6)
    }
}

extension View {
    func glassMaterial(tinted: Color? = nil, cornerRadius: CGFloat = 20) -> some View {
        modifier(GlassMaterial(tinted: tinted, cornerRadius: cornerRadius))
    }
}
