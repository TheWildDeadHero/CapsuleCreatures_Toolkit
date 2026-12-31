import AppKit
import TurquoiseCore

/// The metatiles of the map's tilesets. A click picks one; a drag picks a rectangle inside one tileset to paint with.
@MainActor
final class PaletteView: NSView
{
   private static let FRAME_WIDTH: CGFloat = 2

   /// Called with the metatile under the mouse, or nil.
   var on_hover: (String?) -> Void = { _ in }

   private let pictures = MetatilePictures()
   private var session: MapSession?
   private var layout = PaletteLayout([], width: 0)
   private var anchor: PalettePosition?

   override var isFlipped: Bool { true }

   /// Shows a session's palette, or nothing.
   func show(_ shown: MapSession?)
   {
      session = shown
      arrange()
   }

   /// Lays the pictures out for the width there is.
   func arrange()
   {
      let width = enclosingScrollView?.contentView.bounds.width ?? bounds.width
      layout = PaletteLayout(session?.palette ?? [], width: width)
      setFrameSize(NSSize(width: width, height: CGFloat(layout.height)))
      needsDisplay = true
   }

   override func updateTrackingAreas()
   {
      super.updateTrackingAreas()
      trackingAreas.forEach(removeTrackingArea)
      addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow,
                                                            .inVisibleRect], owner: self))
   }

   private func position(under event: NSEvent) -> PalettePosition?
   {
      let point = convert(event.locationInWindow, from: nil)
      return layout.position(x: point.x, y: point.y)
   }

   override func mouseDown(with event: NSEvent)
   {
      anchor = position(under: event)

      if let anchor
      {
         session?.select_stamp(layout.stamp(from: anchor, to: anchor))
      }
   }

   override func mouseDragged(with event: NSEvent)
   {
      let under = position(under: event)
      on_hover(under.flatMap(layout.name))

      if let anchor, let under, let stamp = layout.stamp(from: anchor, to: under)
      {
         session?.select_stamp(stamp)
      }
   }

   override func mouseUp(with event: NSEvent) { anchor = nil }

   override func mouseMoved(with event: NSEvent) { on_hover(position(under: event).flatMap(layout.name)) }

   override func mouseExited(with event: NSEvent) { on_hover(nil) }

   override func draw(_ dirty: NSRect)
   {
      let region = dirty.intersection(bounds)

      guard !region.isEmpty, let context = NSGraphicsContext.current?.cgContext else
      {
         return
      }

      context.setShouldAntialias(false)
      ViewColors.BACKGROUND.setFill()
      region.fill()

      guard let session else
      {
         return
      }

      pictures.use(session)
      let picked = Set(session.stamp?.names ?? [])
      let size = CGFloat(PaletteLayout.PICTURE)

      for (name, x, y) in layout.pictures
      {
         let target = NSRect(x: CGFloat(x), y: CGFloat(y), width: size, height: size)

         guard target.intersects(region) else
         {
            continue
         }

         NSColor.black.setFill()
         target.fill()
         pictures.draw(name, in: target, context)

         if picked.contains(name)
         {
            ViewColors.PICKED.setFill()
            target.fill(using: .sourceOver)
            ViewColors.HOVER.setFill()
            target.frame(withWidth: PaletteView.FRAME_WIDTH)
         }
      }
   }
}
