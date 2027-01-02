import SwiftUI
import TurquoiseCore

/// Shows pictures in rows, as many as fit beside each other.
struct GalleryHost: NSViewRepresentable
{
   typealias NSViewType = GalleryScroller

   let gallery: Gallery

   func makeNSView(context: Context) -> GalleryScroller
   {
      let scroller = GalleryScroller()
      scroller.documentView = GalleryView()
      scroller.hasVerticalScroller = true
      scroller.backgroundColor = ViewColors.BACKGROUND
      return scroller
   }

   func updateNSView(_ scroller: GalleryScroller, context: Context)
   {
      (scroller.documentView as? GalleryView)?.show(gallery)
   }

   func sizeThatFits(_ proposal: ProposedViewSize, nsView: GalleryScroller, context: Context) -> CGSize?
   {
      return proposal.replacingUnspecifiedDimensions(by: Spacing.LIST)
   }
}

/// A scroll view that lays the pictures out again when its width changes.
@MainActor
final class GalleryScroller: NSScrollView
{
   private var arranged_width: CGFloat = 0

   override func layout()
   {
      super.layout()

      if contentView.bounds.width != arranged_width
      {
         arranged_width = contentView.bounds.width
         (documentView as? GalleryView)?.arrange()
      }
   }
}

/// Draws the pictures and picks one on a click.
@MainActor
final class GalleryView: NSView
{
   /// Side of a picture, the space around it and the height of a name below it, in points.
   private static let PICTURE: CGFloat = 32
   private static let GAP: CGFloat = 2
   private static let NAME: CGFloat = 16
   private static let FRAME_WIDTH: CGFloat = 2

   private var gallery = Gallery(items: [], selected: nil, select: { _ in }, drop: nil)
   private var images: [CGImage?] = []

   /// Names shown as tips; AppKit doesn't keep them alive itself.
   private var tips: [NSString] = []

   override var isFlipped: Bool { true }

   private var side: CGFloat { gallery.side.map { CGFloat($0) } ?? GalleryView.PICTURE }
   private var name_height: CGFloat { gallery.has_names ? GalleryView.NAME : 0 }
   private var row_step: CGFloat { side + name_height + GalleryView.GAP }
   private var columns: Int { max(1, Int((bounds.width - GalleryView.GAP) / (side + GalleryView.GAP))) }

   func show(_ next: Gallery)
   {
      let has_changed = next.items != gallery.items
      gallery = next

      if has_changed
      {
         images = next.items.map { $0.image?.upside_down }
      }

      if next.drop == nil
      {
         unregisterDraggedTypes()
      }
      else
      {
         registerForDraggedTypes([Carried.TYPE])
      }

      arrange()
   }

   func arrange()
   {
      let shown = enclosingScrollView?.contentView.bounds.size ?? bounds.size
      setFrameSize(NSSize(width: shown.width, height: bounds.height))
      let rows = (gallery.items.count + columns - 1) / columns

      // At least as high as the pane, so tiles can be dropped below the pictures.
      let height = max(CGFloat(rows) * row_step + GalleryView.GAP, shown.height)
      setFrameSize(NSSize(width: shown.width, height: height))
      removeAllToolTips()
      tips = gallery.items.map { ($0.tip ?? $0.id) as NSString }

      for (index, tip) in tips.enumerated()
      {
         addToolTip(rectangle(index), owner: tip, userData: nil)
      }

      needsDisplay = true
   }

   private func rectangle(_ index: Int) -> NSRect
   {
      return NSRect(x: GalleryView.GAP + CGFloat(index % columns) * (side + GalleryView.GAP),
                    y: GalleryView.GAP + CGFloat(index / columns) * row_step, width: side, height: side)
   }

   private func name_rectangle(_ index: Int) -> NSRect
   {
      let picture = rectangle(index)
      return NSRect(x: picture.minX, y: picture.maxY, width: side, height: name_height)
   }

   private func draw_name(_ index: Int)
   {
      let style = NSMutableParagraphStyle()
      style.alignment = .center
      style.lineBreakMode = .byTruncatingMiddle
      let text = gallery.items[index].id as NSString

      // White: the background is dark in every appearance.
      text.draw(in: name_rectangle(index),
                withAttributes: [.font: NSFont.systemFont(ofSize: NSFont.smallSystemFontSize),
                                 .foregroundColor: NSColor.white, .paragraphStyle: style])
   }

   override func draw(_ dirty: NSRect)
   {
      guard let context = NSGraphicsContext.current?.cgContext else
      {
         return
      }

      context.interpolationQuality = .none

      for (index, item) in gallery.items.enumerated()
         where rectangle(index).union(name_rectangle(index)).intersects(dirty)
      {
         let target = rectangle(index)
         NSColor.black.setFill()
         target.fill()

         if images.indices.contains(index), let image = images[index]
         {
            context.draw(image, in: target)
         }

         if item.id == gallery.selected
         {
            NSColor.white.setFill()
            target.frame(withWidth: GalleryView.FRAME_WIDTH)
         }

         if gallery.has_names
         {
            draw_name(index)
         }
      }
   }

   override func mouseDown(with event: NSEvent)
   {
      let point = convert(event.locationInWindow, from: nil)

      if let index = gallery.items.indices.first(where: { rectangle($0).contains(point) })
      {
         gallery.select(gallery.items[index].id)
      }
   }

   override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation { .copy }

   override func draggingUpdated(_ sender: NSDraggingInfo) -> NSDragOperation { .copy }

   override func performDragOperation(_ sender: NSDraggingInfo) -> Bool
   {
      return Carried.text(sender).flatMap { gallery.drop?($0) } == true
   }
}
