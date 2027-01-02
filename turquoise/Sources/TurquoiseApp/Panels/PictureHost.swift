import SwiftUI
import TurquoiseCore

/// Tiles and other things carried between the pictures of a page. The type is the application's own, so that nothing
/// else takes them.
enum Carried
{
   static let TYPE = NSPasteboard.PasteboardType("capsule-creatures.carried")

   @MainActor
   static func text(_ drag: NSDraggingInfo) -> String? { drag.draggingPasteboard.string(forType: TYPE) }
}

/// Shows a picture and tells what the mouse does on it.
struct PictureHost: NSViewRepresentable
{
   typealias NSViewType = PictureView

   let picture: PixelPicture
   let tip: String?

   func makeNSView(context: Context) -> PictureView { PictureView() }

   func updateNSView(_ view: PictureView, context: Context)
   {
      view.toolTip = tip
      view.show(picture)
   }

   func sizeThatFits(_ proposal: ProposedViewSize, nsView: PictureView, context: Context) -> CGSize?
   {
      return CGSize(width: picture.image.w * picture.zoom, height: picture.image.h * picture.zoom)
   }
}

/// Draws a picture in whole pixels, with its lines, frames and checkerboard.
@MainActor
final class PictureView: NSView, NSDraggingSource
{
   private static let FRAME_WIDTH: CGFloat = 2

   /// Pixels of the image per square of the checkerboard, and its two grays.
   private static let CHECKER_PIXELS = 2
   private static let LIGHT = NSColor(white: 0.79, alpha: 1)
   private static let DARK = NSColor(white: 0.64, alpha: 1)
   private static let BACKGROUND = NSColor(white: 0.25, alpha: 1)
   private static let LINE = NSColor(white: 0, alpha: 0.27)
   private static let STRONG_LINE = NSColor(srgbRed: 1, green: 0.86, blue: 0, alpha: 0.63)
   private static let SHADE = NSColor(white: 0.12, alpha: 0.67)
   private static let CARRIED_ZOOM = 3

   private var picture = PixelPicture(PixelImage(w: 1, h: 1))
   private var image: CGImage?

   override var isFlipped: Bool { true }

   override var acceptsFirstResponder: Bool { true }

   override var intrinsicContentSize: NSSize
   {
      return NSSize(width: picture.image.w * picture.zoom, height: picture.image.h * picture.zoom)
   }

   func show(_ next: PixelPicture)
   {
      let has_changed = image == nil || next.image.w != picture.image.w || next.image.rgba != picture.image.rgba
      picture = next

      if has_changed
      {
         image = next.image.upside_down
         invalidateIntrinsicContentSize()
      }

      if next.drop == nil
      {
         unregisterDraggedTypes()
      }
      else
      {
         registerForDraggedTypes([Carried.TYPE])
      }

      window?.invalidateCursorRects(for: self)
      needsDisplay = true
   }

   // -- drawing ------------------------------------------------------------------------------------------------------

   private func rectangle(_ area: CellArea) -> NSRect
   {
      let zoom = picture.zoom
      return NSRect(x: area.x * zoom, y: area.y * zoom, width: area.w * zoom, height: area.h * zoom)
   }

   override func draw(_ dirty: NSRect)
   {
      guard let context = NSGraphicsContext.current?.cgContext else
      {
         return
      }

      context.setShouldAntialias(false)

      if picture.is_checkered
      {
         draw_checkers(dirty)
      }
      else
      {
         PictureView.BACKGROUND.setFill()
         dirty.intersection(bounds).fill()
      }

      if let image
      {
         context.interpolationQuality = .none
         context.draw(image, in: rectangle(CellArea(0, 0, picture.image.w, picture.image.h)))
      }

      draw_lines(every: picture.line_step, PictureView.LINE)
      draw_lines(every: picture.strong_line_step, PictureView.STRONG_LINE)
      PictureView.SHADE.setFill()
      picture.shaded.forEach { rectangle($0).fill(using: .sourceOver) }
      NSColor.white.setFill()
      picture.frames.forEach { rectangle($0).frame(withWidth: PictureView.FRAME_WIDTH) }
      draw_hint()
   }

   private func draw_checkers(_ dirty: NSRect)
   {
      let square = CGFloat(PictureView.CHECKER_PIXELS * picture.zoom)
      let (columns, rows) = (Int(ceil(bounds.width / square)), Int(ceil(bounds.height / square)))
      PictureView.LIGHT.setFill()
      bounds.fill()
      PictureView.DARK.setFill()

      for row in 0..<rows
      {
         for column in 0..<columns where !(row + column).isMultiple(of: 2)
         {
            NSRect(x: CGFloat(column) * square, y: CGFloat(row) * square, width: square, height: square).fill()
         }
      }
   }

   private func draw_lines(every step: Int, _ color: NSColor)
   {
      guard step > 0 else
      {
         return
      }

      color.setFill()

      for x in stride(from: 0, through: picture.image.w, by: step)
      {
         NSRect(x: CGFloat(x * picture.zoom), y: 0, width: 1, height: bounds.height).fill(using: .sourceOver)
      }

      for y in stride(from: 0, through: picture.image.h, by: step)
      {
         NSRect(x: 0, y: CGFloat(y * picture.zoom), width: bounds.width, height: 1).fill(using: .sourceOver)
      }
   }

   private func draw_hint()
   {
      if !picture.hint.isEmpty
      {
         let style = NSMutableParagraphStyle()
         style.alignment = .center
         let look: [NSAttributedString.Key: Any] = [.paragraphStyle: style, .foregroundColor: NSColor.black]
         (picture.hint as NSString).draw(in: bounds.insetBy(dx: Spacing.SMALL, dy: Spacing.LARGE), withAttributes: look)
      }
   }

   override func resetCursorRects()
   {
      if picture.picks_pixel
      {
         addCursorRect(visibleRect, cursor: .crosshair)
      }
   }

   // -- mouse and keys -----------------------------------------------------------------------------------------------

   private func pixel(_ point: NSPoint) -> (x: Int, y: Int)
   {
      let zoom = CGFloat(picture.zoom)
      return (Int(floor(point.x / zoom)), Int(floor(point.y / zoom)))
   }

   private func pixel(under event: NSEvent) -> (x: Int, y: Int)
   {
      return pixel(convert(event.locationInWindow, from: nil))
   }

   override func updateTrackingAreas()
   {
      super.updateTrackingAreas()
      trackingAreas.forEach(removeTrackingArea)
      addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow,
                                                            .inVisibleRect], owner: self))
   }

   private func press(_ button: PixelPicture.MouseButton, _ event: NSEvent)
   {
      let place = pixel(under: event)
      picture.on_event(.press(button, x: place.x, y: place.y))
   }

   private func drag(_ event: NSEvent)
   {
      let place = pixel(under: event)
      picture.on_event(.drag(x: place.x, y: place.y))
   }

   override func mouseDown(with event: NSEvent)
   {
      window?.makeFirstResponder(self)
      press(.left, event)
   }

   override func mouseDragged(with event: NSEvent)
   {
      let point = convert(event.locationInWindow, from: nil)

      // Out of the picture, a drag carries what is picked.
      if !visibleRect.contains(point), let carried = picture.carry?()
      {
         let item = NSPasteboardItem()
         item.setString(carried.text, forType: Carried.TYPE)
         let dragged = NSDraggingItem(pasteboardWriter: item)
         let shown = carried.image.picture(zoom: PictureView.CARRIED_ZOOM)
         dragged.setDraggingFrame(NSRect(origin: point, size: shown.size), contents: shown)
         beginDraggingSession(with: [dragged], event: event, source: self)
      }
      else
      {
         drag(event)
      }
   }

   override func mouseUp(with event: NSEvent) { picture.on_event(.release) }

   override func rightMouseDown(with event: NSEvent) { press(.right, event) }

   override func rightMouseDragged(with event: NSEvent) { drag(event) }

   override func rightMouseUp(with event: NSEvent) { picture.on_event(.release) }

   override func mouseEntered(with event: NSEvent)
   {
      // A picture that takes keys gets them without a click, unless a text is being typed.
      if picture.drop != nil, !(window?.firstResponder is NSText)
      {
         window?.makeFirstResponder(self)
      }
   }

   override func mouseMoved(with event: NSEvent)
   {
      let place = pixel(under: event)
      picture.on_event(.hover(x: place.x, y: place.y))
   }

   override func mouseExited(with event: NSEvent) { picture.on_event(.leave) }

   override func keyDown(with event: NSEvent)
   {
      if let key = event.charactersIgnoringModifiers?.lowercased().first, key.isLetter
      {
         picture.on_event(.key(key))
      }
      else
      {
         super.keyDown(with: event)
      }
   }

   // -- drag and drop ------------------------------------------------------------------------------------------------

   func draggingSession(_ session: NSDraggingSession, sourceOperationMaskFor context: NSDraggingContext)
      -> NSDragOperation
   {
      return context == .withinApplication ? .copy : []
   }

   override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation { draggingUpdated(sender) }

   override func draggingUpdated(_ sender: NSDraggingInfo) -> NSDragOperation
   {
      let place = pixel(convert(sender.draggingLocation, from: nil))
      picture.on_event(.hover(x: place.x, y: place.y))
      return .copy
   }

   override func draggingExited(_ sender: NSDraggingInfo?) { picture.on_event(.leave) }

   override func performDragOperation(_ sender: NSDraggingInfo) -> Bool
   {
      let place = pixel(convert(sender.draggingLocation, from: nil))
      return Carried.text(sender).flatMap { picture.drop?($0, place.x, place.y) } == true
   }
}
