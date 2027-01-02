import SwiftUI
import TurquoiseCore

/// The window of the program's settings. A change shows at once, as in other Mac applications.
@MainActor
final class SettingsWindow
{
   private let state: ViewState
   private var window: NSWindow?

   init(_ state: ViewState)
   {
      self.state = state
   }

   func show()
   {
      let shown = window ?? make()
      window = shown
      shown.makeKeyAndOrderFront(nil)
   }

   private func make() -> NSWindow
   {
      let content = NSHostingView(rootView: SettingsView(state: state))
      let made = NSWindow(contentRect: NSRect(origin: .zero, size: content.fittingSize),
                          styleMask: [.titled, .closable], backing: .buffered, defer: false)
      made.title = "Settings"
      made.contentView = content
      made.isReleasedWhenClosed = false
      made.center()
      return made
   }
}

private struct SettingsView: View
{
   @ObservedObject var state: ViewState

   var body: some View
   {
      VStack(alignment: .leading, spacing: Spacing.LARGE)
      {
         Text("Layout").font(.headline)
         LayoutChoice(chosen: state.layout ?? .native) { state.choose($0) }.fixedSize(horizontal: false, vertical: true)
         Text("Both show the same pages and change the same files.").foregroundColor(.secondary)
      }
      .padding(Spacing.LARGE)
   }
}
