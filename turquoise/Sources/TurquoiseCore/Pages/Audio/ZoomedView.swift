import Foundation

/// A picture over time with zoom buttons and a marker that moves. It is a panel of its own, so a moving marker shows
/// only the picture again, not the page.
class ZoomedView: Panel
{
   /// The width a picture is made to fit, pixels: that of the page in a window of common size.
   static let FITTED_WIDTH = 760

   /// The key of the picture.
   static let PICTURE = "picture"

   private static let ZOOM_FACTOR = 1.5
   private static let ZOOM_RANGE = 0.125...16.0

   // A picture is painted as a whole, so a long song can't be zoomed without end.
   private static let WIDEST = 16000
   private static let MOST_PIXELS = 3_000_000
   private static let MARKER_WIDTH = 2

   /// Width of the names on the left side, pixels.
   let margin: Int

   /// Called with the tick or frame that is clicked.
   var picked: (Int) -> Void = { _ in }

   /// The tick or frame that is marked, or nil.
   private(set) var marked: Int?

   private let point_pixels: Double
   private var zoom = 1.0

   /// The picture without the marker, kept until what it shows changes.
   private var painted: PixelImage?

   /// - Parameters:
   ///   - point_pixels: Width of a tick or frame without zoom, pixels.
   ///   - margin: Width of the names on its left side, pixels.
   init(point_pixels: Double, margin: Int)
   {
      self.point_pixels = point_pixels
      self.margin = margin
   }

   /// Ticks or frames shown.
   var points: Double { 1 }

   /// Height of the picture, pixels.
   var height: Int { 1 }

   /// Draws everything but the marker.
   func draw(_ drawing: inout PixelDrawing) {}

   /// Pixels of a tick or frame.
   var step: Double
   {
      let widest = min(ZoomedView.WIDEST, ZoomedView.MOST_PIXELS / max(height, 1)) - margin
      return min(point_pixels * zoom, Double(widest) / max(points, 1))
   }

   /// The left side of a tick or frame, pixels.
   func x(of point: Double) -> Double { Double(margin) + point * step }

   func x(of point: Int) -> Double { x(of: Double(point)) }

   /// Marks a tick or frame, or nothing.
   func mark(_ point: Int?)
   {
      if marked != point
      {
         marked = point
         refresh()
      }
   }

   /// Zooms so that everything fits a common window.
   func fit() { set_zoom(Double(ZoomedView.FITTED_WIDTH - margin) / (max(points, 1) * point_pixels)) }

   /// Paints the picture again, because what it shows changed.
   func repaint()
   {
      painted = nil
      refresh()
   }

   override func view() -> Node
   {
      let image = painted ?? paint()
      painted = image
      var picture = PixelPicture(image)

      if let marked
      {
         picture.frames = [CellArea(Int(x(of: marked)), 0, ZoomedView.MARKER_WIDTH, image.h)]
      }

      picture.on_event = { [weak self] in self?.follow($0) }
      return .column(
         .row(.button("Zoom in") { [weak self] in self?.zoom(by: ZoomedView.ZOOM_FACTOR) },
              .button("Zoom out") { [weak self] in self?.zoom(by: 1 / ZoomedView.ZOOM_FACTOR) },
              .button("Show all") { [weak self] in self?.fit() }),
         .scroll(Node(.picture(picture)).with(key: ZoomedView.PICTURE)).with(fills: true))
   }

   private func zoom(by factor: Double) { set_zoom(zoom * factor) }

   private func set_zoom(_ wanted: Double)
   {
      zoom = min(max(wanted, ZoomedView.ZOOM_RANGE.lowerBound), ZoomedView.ZOOM_RANGE.upperBound)
      repaint()
   }

   private func paint() -> PixelImage
   {
      var drawing = PixelDrawing(w: max(Int(x(of: points)), margin) + 1, h: height, SoundColors.BACKGROUND)
      draw(&drawing)
      return drawing.image
   }

   private func follow(_ event: PixelPicture.Event)
   {
      if case .press(.left, let x, _) = event
      {
         let point = Int((Double(x - margin) / step).rounded(.down))

         if point >= 0 && Double(point) <= points
         {
            picked(point)
         }
      }
   }
}
