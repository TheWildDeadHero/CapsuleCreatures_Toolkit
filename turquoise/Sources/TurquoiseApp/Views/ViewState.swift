import SwiftUI
import TurquoiseCore

/// How the window shows the Studio, which is the user's choice and stays for the next start.
@MainActor
final class ViewState: ObservableObject
{
   private static let INSPECTOR = "turquoise/inspector"
   private static let SHOWN = "shown"
   private static let HIDDEN = "hidden"

   let settings: UserSettings

   /// The layout, or nil while the user is asked for it.
   @Published private(set) var layout: StudioLayout?

   /// Whether the inspector is at the right of the page.
   @Published var is_inspector_shown: Bool
   {
      didSet { settings[ViewState.INSPECTOR] = is_inspector_shown ? ViewState.SHOWN : ViewState.HIDDEN }
   }

   /// Called when another layout was chosen.
   var on_change: () -> Void = {}

   init(_ settings: UserSettings)
   {
      self.settings = settings
      layout = StudioLayout.chosen(in: settings)
      is_inspector_shown = settings[ViewState.INSPECTOR] != ViewState.HIDDEN
   }

   /// Shows a layout without remembering it, for the automated builds; nil: the question for it.
   func try_out(_ layout: StudioLayout?) { self.layout = layout }

   func choose(_ layout: StudioLayout)
   {
      StudioLayout.choose(layout, in: settings)

      if layout != self.layout
      {
         self.layout = layout
         on_change()
      }
   }
}
