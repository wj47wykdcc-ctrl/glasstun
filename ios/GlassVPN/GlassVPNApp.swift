import SwiftUI

@main
struct GlassVPNApp: App {
    var body: some Scene {
        WindowGroup {
            ConnectionView()
                .preferredColorScheme(.dark)
        }
    }
}
