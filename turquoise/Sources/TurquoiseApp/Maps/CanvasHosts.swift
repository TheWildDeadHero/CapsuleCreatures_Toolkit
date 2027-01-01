import SwiftUI
import TurquoiseCore

/// Puts the map canvas, with its scroll bars, into the page.
struct MapCanvasHost: NSViewRepresentable
{
   @ObservedObject var model: StudioModel

   func makeNSView(context: Context) -> NSScrollView
   {
      let canvas = MapCanvas()
      let model = model
      canvas.on_zoom = { model.zoom = $0 }
      canvas.on_hover = { cell in model.cell_info = cell.flatMap { model.session?.describe($0) } ?? "" }

      let scroller = NSScrollView()
      scroller.documentView = canvas
      scroller.hasHorizontalScroller = true
      scroller.hasVerticalScroller = true
      scroller.backgroundColor = ViewColors.BACKGROUND
      return scroller
   }

   func updateNSView(_ scroller: NSScrollView, context: Context)
   {
      (scroller.documentView as? MapCanvas)?.show(model.session, zoom: model.zoom, grid_shown: model.grid_shown)
   }

   func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSScrollView, context: Context) -> CGSize?
   {
      return proposal.replacingUnspecifiedDimensions(by: Spacing.LIST)
   }
}

/// Puts the palette, with its scroll bar, into the side pane.
struct PaletteHost: NSViewRepresentable
{
   @ObservedObject var model: StudioModel

   func makeNSView(context: Context) -> PaletteScroller
   {
      let palette = PaletteView()
      let model = model
      palette.on_hover = { model.hovered_metatile = $0 }

      let scroller = PaletteScroller()
      scroller.documentView = palette
      scroller.hasVerticalScroller = true
      scroller.backgroundColor = ViewColors.BACKGROUND
      return scroller
   }

   func updateNSView(_ scroller: PaletteScroller, context: Context)
   {
      (scroller.documentView as? PaletteView)?.show(model.session)
   }

   func sizeThatFits(_ proposal: ProposedViewSize, nsView: PaletteScroller, context: Context) -> CGSize?
   {
      return proposal.replacingUnspecifiedDimensions(by: Spacing.LIST)
   }
}

/// A scroll view that lays the palette out again when its width changes.
@MainActor
final class PaletteScroller: NSScrollView
{
   private var arranged_width: CGFloat = 0

   override func layout()
   {
      super.layout()

      if contentView.bounds.width != arranged_width
      {
         arranged_width = contentView.bounds.width
         (documentView as? PaletteView)?.arrange()
      }
   }
}

/// Puts the border pattern into the side pane.
struct BorderHost: NSViewRepresentable
{
   @ObservedObject var model: StudioModel

   func makeNSView(context: Context) -> BorderView { BorderView() }

   func updateNSView(_ view: BorderView, context: Context) { view.show(model.session) }

   func sizeThatFits(_ proposal: ProposedViewSize, nsView: BorderView, context: Context) -> CGSize?
   {
      return nsView.intrinsicContentSize
   }
}
