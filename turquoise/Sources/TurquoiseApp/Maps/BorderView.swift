import AppKit
import TurquoiseCore

/// The border pattern: every shown layer is drawn, the current one is painted. The tools work as on the map; the right
/// button picks.
@MainActor
final class BorderView: NSView
{
   private static let CELL_SIZE: CGFloat = 32

   private let pictures = MetatilePictures()
   private var session: MapSession?
   private var drag: [Cell] = []

   override var isFlipped: Bool { true }

   override var intrinsicContentSize: NSSize
   {
      // One more point for the grid's last line.
      let area = session?.map.map { MapBorder(of: $0).area } ?? CellArea(0, 0, 1, 1)
      return NSSize(width: CGFloat(area.w) * BorderView.CELL_SIZE + 1,
                    height: CGFloat(area.h) * BorderView.CELL_SIZE + 1)
   }

   /// Shows a session's border, or nothing.
   func show(_ shown: MapSession?)
   {
      session = shown
      invalidateIntrinsicContentSize()
      needsDisplay = true
   }

   private func cell(under event: NSEvent) -> Cell?
   {
      let point = convert(event.locationInWindow, from: nil)
      let cell = Cell(Int((point.x / BorderView.CELL_SIZE).rounded(.down)),
                      Int((point.y / BorderView.CELL_SIZE).rounded(.down)))
      return session?.map.map { MapBorder(of: $0).area.contains(cell) } == true ? cell : nil
   }

   override func mouseDown(with event: NSEvent)
   {
      guard let session, let map = session.map, let pressed = cell(under: event) else
      {
         return
      }

      if session.tool == .pick || event.modifierFlags.contains(.control)
      {
         session.pick_border(pressed)
      }
      else if session.tool == .fill
      {
         session.paint_border(MapBorder(of: map).area.cells)
      }
      else
      {
         drag = [pressed]
         needsDisplay = true
      }
   }

   override func rightMouseDown(with event: NSEvent)
   {
      if let pressed = cell(under: event)
      {
         session?.pick_border(pressed)
      }
   }

   override func mouseDragged(with event: NSEvent)
   {
      if !drag.isEmpty, let under = cell(under: event), !drag.contains(under)
      {
         drag.append(under)
         needsDisplay = true
      }
   }

   override func mouseUp(with event: NSEvent)
   {
      let cells = drag
      drag = []

      if !cells.isEmpty
      {
         session?.paint_border(cells)
      }
   }

   private func rect(of cell: Cell) -> NSRect
   {
      let size = BorderView.CELL_SIZE
      return NSRect(x: CGFloat(cell.x) * size, y: CGFloat(cell.y) * size, width: size, height: size)
   }

   override func draw(_ dirty: NSRect)
   {
      guard let session, let map = session.map, let context = NSGraphicsContext.current?.cgContext else
      {
         return
      }

      context.setShouldAntialias(false)
      pictures.use(session)
      let border = MapBorder(of: map)
      ViewColors.backdrop(of: map).setFill()
      bounds.fill()

      for layer in MapLayers.draw_order(map) where session.is_shown(layer) || layer == session.layer
      {
         for cell in border.area.cells
         {
            if let tile = border.patterns[layer][cell.y * border.w + cell.x]
            {
               pictures.draw(session.name(of: tile), in: rect(of: cell), context)
            }
         }
      }

      for cell in border.area.cells
      {
         ViewColors.GRID.setFill()
         rect(of: cell).frame(withWidth: 1, using: .sourceOver)
      }

      for cell in drag
      {
         ViewColors.STROKE_SHADE.setFill()
         rect(of: cell).fill(using: .sourceOver)
      }
   }
}
