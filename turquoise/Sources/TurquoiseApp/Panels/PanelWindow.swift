import SwiftUI
import TurquoiseCore

/// A window of its own for a panel. It keeps itself until the user closes it.
@MainActor
final class PanelWindow: NSObject, NSWindowDelegate
{
   private static let SIZE = NSSize(width: 900, height: 700)
   private static let SMALLEST_SIZE = NSSize(width: 480, height: 320)

   private static var open: [PanelWindow] = []

   private let window: NSWindow
   private let panel: Panel

   private init(_ title: String, _ panel: Panel)
   {
      self.panel = panel
      window = NSWindow(contentRect: NSRect(origin: .zero, size: PanelWindow.SIZE),
                        styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
      super.init()
      window.title = title
      let content = NSHostingView(rootView: PanelView(panel).padding(Spacing.SMALL)
         .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity, alignment: .topLeading))

      // The user gives the window its size, not what is in it.
      content.sizingOptions = []
      window.contentView = content
      window.contentMinSize = PanelWindow.SMALLEST_SIZE
      window.isReleasedWhenClosed = false
      window.delegate = self
   }

   /// Shows a panel, or brings its window to the front when it has one.
   static func show(_ title: String, _ panel: Panel)
   {
      let found = open.first { $0.panel === panel }
      let shown = found ?? PanelWindow(title, panel)

      if found == nil
      {
         open.append(shown)
         shown.window.center()
      }

      shown.window.title = title
      shown.window.makeKeyAndOrderFront(nil)
   }

   func windowWillClose(_ notification: Notification)
   {
      PanelWindow.open.removeAll { $0 === self }
   }
}
