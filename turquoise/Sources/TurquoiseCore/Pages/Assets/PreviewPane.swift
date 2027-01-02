/// The pane that shows the game's screen beside a form.
enum PreviewPane
{
   /// The margins of a pane that scrolls, and its scroll bar, in points.
   private static let SPARE = 36

   /// The width with which a screen fits the pane without scrolling.
   /// - Parameter zoom: points per pixel.
   static func width(zoom: Int) -> Double { Double(ScreenText.WIDTH * zoom + SPARE) }
}
