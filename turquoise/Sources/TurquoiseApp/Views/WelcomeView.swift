import SwiftUI
import TurquoiseCore

/// What the first start shows before anything else: the choice of the layout.
struct WelcomeView: View
{
   private static let GAP: CGFloat = 20

   let done: (StudioLayout) -> Void

   @State private var chosen = StudioLayout.native

   var body: some View
   {
      VStack(spacing: WelcomeView.GAP)
      {
         Text("Welcome to \(Studio.NAME)").font(.largeTitle)
         Text("How should it look and work? You can change this at any time in Settings.")
            .foregroundColor(.secondary)
         LayoutChoice(chosen: chosen) { chosen = $0 }.fixedSize(horizontal: false, vertical: true)
         Button("Continue") { done(chosen) }.keyboardShortcut(.defaultAction).controlSize(.large)
      }
      .padding(WelcomeView.GAP)
      .frame(maxWidth: .infinity, maxHeight: .infinity)
   }
}
