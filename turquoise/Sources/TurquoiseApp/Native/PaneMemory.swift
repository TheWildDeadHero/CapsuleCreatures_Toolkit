import TurquoiseCore

/// The lengths the user gave the panes of the Mac layout, kept for the next start.
struct PaneMemory
{
   private static let PANES = "turquoise/panes/"

   let settings: UserSettings

   /// A pane's length in points, or nil when the user never changed it.
   func length(of pane: String) -> Double? { settings[PaneMemory.PANES + pane].flatMap { Double($0) } }

   func keep(_ length: Double, of pane: String)
   {
      settings[PaneMemory.PANES + pane] = String(Int(length.rounded()))
   }
}
