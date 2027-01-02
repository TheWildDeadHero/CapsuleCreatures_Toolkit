import AppKit
import TurquoiseCore

/// Draws the edited map and turns the mouse into tool strokes. Only the visible part is drawn, and moving the mouse
/// repaints only the cells it touches. The scroll bars always work, also during a stroke.
@MainActor
final class MapCanvas: NSView
{
   private static let PERCENT: CGFloat = 100

   /// Share of the view that lies before its middle.
   private static let MIDDLE: CGFloat = 0.5

   /// Unpainted cells shown around the map, on each side.
   private static let MARGIN = 4

   /// Cells shown of a map without chunks, on each side.
   private static let EMPTY_SIZE = 16

   /// Smallest cell that still gets the cell grid, in points.
   private static let SMALLEST_GRID_CELL: CGFloat = 16

   private static let FADED_OPACITY: CGFloat = 0.35
   private static let STAMP_OPACITY: CGFloat = 0.6
   private static let FRAME_WIDTH: CGFloat = 2
   private static let DASH: [CGFloat] = [4, 3]
   private static let TEXT_SIZE: CGFloat = 11
   private static let TEXT_INSET: CGFloat = 2

   /// Scroll distance with Command held, or share of a pinch, that makes one zoom step.
   private static let POINTS_PER_ZOOM_STEP: CGFloat = 20
   private static let PINCH_PER_ZOOM_STEP: CGFloat = 0.25

   /// Called with the cell under the mouse, or nil.
   var on_hover: (Cell?) -> Void = { _ in }

   /// Called with the zoom wanted by the wheel or a pinch.
   var on_zoom: (Int) -> Void = { _ in }

   private let pictures = MetatilePictures()
   private var session: MapSession?
   private var shown_area = CellArea(0, 0, EMPTY_SIZE, EMPTY_SIZE)
   private var shown_map: String?
   private var shown_world: World?
   private var zoom = ZoomLevels.DEFAULT
   private var grid_shown = true
   private var hover: Cell?
   private var stroke: MapStroke?

   /// Whether the drag in progress picks (right button) rather than paints.
   private var is_picking = false

   /// Zoom input that did not make a whole step yet.
   private var zoom_rest: CGFloat = 0

   override var isFlipped: Bool { true }

   override var acceptsFirstResponder: Bool { true }

   /// Points per cell.
   private var cell_size: CGFloat { CGFloat(MetatileAtlas.METATILE * zoom) / MapCanvas.PERCENT }

   // -- showing ------------------------------------------------------------------------------------------------------

   /// Shows a session's map, or nothing.
   func show(_ shown: MapSession?, zoom new_zoom: Int, grid_shown new_grid_shown: Bool)
   {
      let old_area = shown_area
      let same_map = shown_world === shown?.world && shown_map == shown?.map_name
      session = shown
      shown_world = shown?.world
      shown_map = shown?.map_name
      grid_shown = new_grid_shown
      shown_area = MapCanvas.area(of: shown?.map)

      // Where the view's top left and middle lie, before the size changes.
      let visible = visibleRect
      let old_size = cell_size
      zoom = new_zoom
      setFrameSize(NSSize(width: CGFloat(shown_area.w) * cell_size, height: CGFloat(shown_area.h) * cell_size))

      if !same_map
      {
         scroll(.zero)
      }
      else if old_size != cell_size
      {
         // Zooming keeps the middle of the view in place.
         let scale = cell_size / old_size
         let half = NSPoint(x: visible.width * MapCanvas.MIDDLE, y: visible.height * MapCanvas.MIDDLE)
         scroll(NSPoint(x: (visible.minX + half.x) * scale - half.x, y: (visible.minY + half.y) * scale - half.y))
      }
      else if (old_area.x, old_area.y) != (shown_area.x, shown_area.y)
      {
         // A chunk added left of or above the view must not move the map under the mouse.
         scroll(NSPoint(x: visible.minX + CGFloat(old_area.x - shown_area.x) * cell_size,
                        y: visible.minY + CGFloat(old_area.y - shown_area.y) * cell_size))
      }

      needsDisplay = true
   }

   private static func area(of map: JsonObject?) -> CellArea
   {
      guard let map, let bounds = try? MapCells.bounds(map) else
      {
         return CellArea(0, 0, EMPTY_SIZE, EMPTY_SIZE)
      }

      return CellArea(bounds.x - MARGIN, bounds.y - MARGIN, bounds.w + MARGIN + MARGIN, bounds.h + MARGIN + MARGIN)
   }

   private func rect(of cells: CellArea) -> NSRect
   {
      return NSRect(x: CGFloat(cells.x - shown_area.x) * cell_size, y: CGFloat(cells.y - shown_area.y) * cell_size,
                    width: CGFloat(cells.w) * cell_size, height: CGFloat(cells.h) * cell_size)
   }

   private func rect(of cell: Cell) -> NSRect { rect(of: CellArea(cell.x, cell.y, 1, 1)) }

   private func repaint(_ cells: CellArea)
   {
      // The hover frame reaches past its cells.
      setNeedsDisplay(rect(of: cells).insetBy(dx: -MapCanvas.FRAME_WIDTH, dy: -MapCanvas.FRAME_WIDTH))
   }

   // -- mouse --------------------------------------------------------------------------------------------------------

   override func updateTrackingAreas()
   {
      super.updateTrackingAreas()
      trackingAreas.forEach(removeTrackingArea)
      addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow,
                                                            .inVisibleRect], owner: self))
   }

   private func cell(under event: NSEvent) -> Cell
   {
      let point = convert(event.locationInWindow, from: nil)
      return Cell(shown_area.x + Int((point.x / cell_size).rounded(.down)),
                  shown_area.y + Int((point.y / cell_size).rounded(.down)))
   }

   override func mouseDown(with event: NSEvent)
   {
      // Control-click is the Mac's right click.
      press(event, picks: event.modifierFlags.contains(.control))
   }

   override func rightMouseDown(with event: NSEvent) { press(event, picks: true) }

   override func mouseDragged(with event: NSEvent) { move(event) }

   override func rightMouseDragged(with event: NSEvent) { move(event) }

   override func mouseMoved(with event: NSEvent) { move(event) }

   override func mouseUp(with event: NSEvent) { release() }

   override func rightMouseUp(with event: NSEvent) { release() }

   override func mouseExited(with event: NSEvent) { set_hover(nil) }

   private func press(_ event: NSEvent, picks: Bool)
   {
      guard let session, session.map != nil, stroke == nil else
      {
         return
      }

      window?.makeFirstResponder(self)
      let pressed = cell(under: event)

      if !picks && session.takes_clicks
      {
         session.apply([pressed])
         return
      }

      is_picking = picks
      let has_shift = event.modifierFlags.contains(.shift)
      stroke = MapStroke(from: pressed, is_rectangle: picks || session.covers_rectangle(shift: has_shift))
      needsDisplay = true
   }

   private func move(_ event: NSEvent)
   {
      let under = cell(under: event)

      guard under != hover else
      {
         return
      }

      set_hover(under)

      if stroke != nil
      {
         stroke?.extend(to: under)
         needsDisplay = true
      }
   }

   private func release()
   {
      guard let done = stroke, let session else
      {
         stroke = nil
         return
      }

      stroke = nil
      needsDisplay = true

      if is_picking
      {
         session.pick(done.area)
      }
      else
      {
         session.apply(done.cells)
      }
   }

   override func scrollWheel(with event: NSEvent)
   {
      // The wheel scrolls; with Command it zooms.
      guard event.modifierFlags.contains(.command) else
      {
         super.scrollWheel(with: event)
         return
      }

      // A trackpad sends many small distances, a wheel one notch at a time.
      zoom_by(event.hasPreciseScrollingDeltas ? event.scrollingDeltaY / MapCanvas.POINTS_PER_ZOOM_STEP
                                              : CGFloat(event.scrollingDeltaY.sign == .minus ? -1 : 1))
   }

   override func magnify(with event: NSEvent) { zoom_by(event.magnification / MapCanvas.PINCH_PER_ZOOM_STEP) }

   private func zoom_by(_ steps: CGFloat)
   {
      zoom_rest += steps
      let whole = Int(zoom_rest)
      zoom_rest -= CGFloat(whole)

      if whole != 0
      {
         on_zoom(ZoomLevels.stepped(zoom, by: whole))
      }
   }

   private func set_hover(_ cell: Cell?)
   {
      for changed in [hover, cell].compactMap({ $0 })
      {
         repaint(hover_area(changed))
      }

      hover = cell
      on_hover(cell)
   }

   /// The cells a click would touch: Paint puts the whole stamp down.
   private func hover_area(_ cell: Cell) -> CellArea
   {
      guard let session, session.tool == .paint, let stamp = session.active_stamp else
      {
         return CellArea(cell.x, cell.y, 1, 1)
      }

      return CellArea(cell.x, cell.y, stamp.w, stamp.h)
   }

   // -- drawing ------------------------------------------------------------------------------------------------------

   override func draw(_ dirty: NSRect)
   {
      let region = dirty.intersection(bounds)

      guard !region.isEmpty, let context = NSGraphicsContext.current?.cgContext else
      {
         return
      }

      context.clip(to: region)
      context.setShouldAntialias(false)
      ViewColors.BACKGROUND.setFill()
      region.fill()

      if let session, let map = session.map
      {
         pictures.use(session)
         draw_map(context, session, map, cells(in: region))
      }
   }

   private func cells(in region: NSRect) -> CellArea
   {
      let left = max(0, Int((region.minX / cell_size).rounded(.down)))
      let top = max(0, Int((region.minY / cell_size).rounded(.down)))
      let right = min(shown_area.w, Int((region.maxX / cell_size).rounded(.up)))
      let bottom = min(shown_area.h, Int((region.maxY / cell_size).rounded(.up)))
      return CellArea(shown_area.x + left, shown_area.y + top, max(0, right - left), max(0, bottom - top))
   }

   private func draw_map(_ context: CGContext, _ shown: MapSession, _ map: JsonObject, _ visible: CellArea)
   {
      let chunks = (try? MapCells.chunk_index(map)) ?? [:]
      let cells = visible.cells.map { cell -> (cell: Cell, chunk: JsonObject?, attributes: Int?) in
         let chunk = chunks[MapCells.chunk_of(cell)]
         return (cell, chunk, MapCells.attribute(in: chunk, cell))
      }

      ViewColors.backdrop(of: map).setFill()
      rect(of: visible).fill()
      let border = MapBorder(of: map)

      // Back to front; a cell's tiles never reach another cell, so whole layers can follow each other.
      for layer in MapLayers.draw_order(map) where shown.is_shown(layer)
      {
         let opacity = shown.is_faded(layer) ? MapCanvas.FADED_OPACITY : 1

         for (cell, chunk, attributes) in cells
         {
            let is_border = attributes == nil
            let tile = is_border ? border.patterns[layer][border.position(at: cell)]
                                 : MapCells.tile(in: chunk, layer: layer, cell)

            if tile != nil
            {
               pictures.draw(shown.name(of: tile), in: rect(of: cell), context, opacity: is_border ? 1 : opacity)
            }
         }
      }

      let marks = shown.marks

      for (cell, _, attributes) in cells
      {
         if attributes != nil
         {
            if let attributes, marks == nil, shown.attributes_shown
            {
               draw_attribute(shown, rect(of: cell), attributes)
            }
         }
         else
         {
            ViewColors.BORDER_SHADE.setFill()
            rect(of: cell).fill(using: .sourceOver)
         }

         if let mark = marks?[cell]
         {
            draw_mark(mark, rect(of: cell))
         }
      }

      draw_lines(visible)
      draw_stroke(context, shown)
   }

   private func draw_attribute(_ shown: MapSession, _ target: NSRect, _ cell: Int)
   {
      let value = AttributeCell.get(cell, shown.field)
      let encounters = AttributeCell.get(cell, .encounter) != 0
      var tint: NSColor?

      switch shown.field
      {
         case .collision:
            tint = value != 0 ? ViewColors.BLOCKED : nil

         case .encounter, .slot:
            tint = encounters ? ViewColors.ENCOUNTER : nil

         case .behavior:
            tint = value != 0 ? ViewColors.BEHAVIORS[(value - 1) % ViewColors.BEHAVIORS.count] : nil

         case .elevation, .env:
            tint = nil
      }

      if let tint
      {
         tint.setFill()
         target.fill(using: .sourceOver)
      }

      if let text = shown.attribute_text(cell)
      {
         draw_text(text, at: NSPoint(x: target.minX + MapCanvas.TEXT_INSET, y: target.minY))
      }
   }

   private func draw_mark(_ mark: MapMark, _ target: NSRect)
   {
      ViewColors.tint(mark.color, opacity: mark.opacity).setFill()
      target.fill(using: .sourceOver)
      draw_text(mark.text, at: NSPoint(x: target.minX + MapCanvas.TEXT_INSET, y: target.minY))
   }

   private func draw_text(_ text: String, at point: NSPoint)
   {
      let font = NSFont.systemFont(ofSize: MapCanvas.TEXT_SIZE)
      let shade = NSPoint(x: point.x + 1, y: point.y + 1)
      (text as NSString).draw(at: shade, withAttributes: [.font: font, .foregroundColor: ViewColors.TEXT_SHADE])
      (text as NSString).draw(at: point, withAttributes: [.font: font, .foregroundColor: ViewColors.TEXT])
   }

   private func draw_lines(_ visible: CellArea)
   {
      let area = rect(of: visible)
      let cell_lines = grid_shown && cell_size >= MapCanvas.SMALLEST_GRID_CELL

      // The far edge of the last cell gets a line too.
      for x in visible.x...visible.x + visible.w
      {
         let at = CGFloat(x - shown_area.x) * cell_size
         draw_line(NSRect(x: at, y: area.minY, width: 1, height: area.height), x, cell_lines)
      }

      for y in visible.y...visible.y + visible.h
      {
         let at = CGFloat(y - shown_area.y) * cell_size
         draw_line(NSRect(x: area.minX, y: at, width: area.width, height: 1), y, cell_lines)
      }
   }

   private func draw_line(_ line: NSRect, _ position: Int, _ cell_lines: Bool)
   {
      let is_chunk = position & MapFormat.CHUNK_MASK == 0

      if is_chunk || cell_lines
      {
         (is_chunk ? ViewColors.CHUNK_LINE : ViewColors.GRID).setFill()
         line.fill(using: .sourceOver)
      }
   }

   private func draw_frame(_ target: NSRect, _ color: NSColor, dashed: Bool)
   {
      let path = NSBezierPath(rect: target)
      path.lineWidth = MapCanvas.FRAME_WIDTH

      if dashed
      {
         path.setLineDash(MapCanvas.DASH, count: MapCanvas.DASH.count, phase: 0)
      }

      color.setStroke()
      path.stroke()
   }

   private func draw_stroke(_ context: CGContext, _ shown: MapSession)
   {
      if let stroke, is_picking
      {
         draw_frame(rect(of: stroke.area), ViewColors.PICK_AREA, dashed: true)
         return
      }

      if let stroke
      {
         ViewColors.STROKE_SHADE.setFill()

         for cell in shown.footprint(stroke.cells)
         {
            rect(of: cell).fill(using: .sourceOver)
         }

         return
      }

      guard let hover else
      {
         return
      }

      let covered = hover_area(hover)

      if let stamp = shown.active_stamp
      {
         // What a click would put down, see-through.
         for cell in covered.cells
         {
            if let name = stamp.at(anchor: hover, cell)
            {
               pictures.draw(name, in: rect(of: cell), context, opacity: MapCanvas.STAMP_OPACITY)
            }
         }
      }

      draw_frame(rect(of: covered), ViewColors.HOVER, dashed: false)
   }
}
