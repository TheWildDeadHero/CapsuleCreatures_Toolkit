/// Draws a frame of a door as the engine shows it: by itself, or on a cell of a map.
enum DoorPicture
{
   /// Cells drawn around a door on a map.
   static let MARGIN = 1

   private static let GRAY_STEP = 2

   /// Every bank a ramp of grays: a door's own tiles have indices, no colors.
   private static let GRAYS: [[Color5]] = {
      let ramp = (1..<AssetValues.PALETTE_ENTRIES).map { Color5($0 * GRAY_STEP, $0 * GRAY_STEP, $0 * GRAY_STEP) }
      return Array(repeating: ramp, count: AssetValues.PALETTE_ENTRIES)
   }()

   /// The entries a frame draws: per cell, top row first, and per layer; nil for the closed door.
   private static func cells(_ door: CompiledDoor, _ frame: Int?) -> [[[Int]]]?
   {
      guard let frame, (0..<door.look.frames).contains(frame) else
      {
         return nil
      }

      let slots = DoorEdits.SLOTS.count
      let first = door.is_override ? frame * door.cells * door.layers * slots : 0

      return (0..<door.cells).map { cell in
         (0..<door.layers).map { layer in
            let start = first + (cell * door.layers + layer) * slots
            return Array(door.look.entries[start..<start + slots])
         }
      }
   }

   /// A map with a frame's tiles loaded, as the engine does before it draws them.
   private static func load(_ door: CompiledDoor, _ frame: Int?, into map: CompiledMap) -> CompiledMap
   {
      guard !door.is_override, cells(door, frame) != nil, let frame else
      {
         return map
      }

      let first = frame * door.look.frame_tiles
      return map.loading(Array(door.look.tiles[first..<first + door.look.frame_tiles]), at: door.look.load_at)
   }

   /// A frame by itself, in grays.
   static func alone(_ door: CompiledDoor, _ frame: Int?) -> PixelImage
   {
      let size = MetatileAtlas.METATILE
      var image = PixelImage(w: door.w * size, h: door.h * size)
      let map = CompiledMap(name: "", key: 0)
      map.palettes = GRAYS
      let shown = load(door, frame, into: map)

      for (i, layers) in (cells(door, frame) ?? []).enumerated()
      {
         for entries in layers
         {
            MapPicture.draw_metatile(&image, i % door.w * size, i / door.w * size, shown, entries)
         }
      }

      return image
   }

   /// A frame on a map with the cells around it.
   /// - Parameter cell: the door's bottom-left cell.
   static func on(_ map: CompiledMap, at cell: Cell, _ door: CompiledDoor, _ frame: Int?) -> PixelImage
   {
      let top = cell.y - (door.h - 1)
      var changed: [MapPicture.Layer: [Int]] = [:]

      for (i, layers) in (cells(door, frame) ?? []).enumerated()
      {
         for (layer, entries) in layers.enumerated()
         {
            changed[MapPicture.Layer(cell: Cell(cell.x + i % door.w, top + i / door.w), layer: layer)] = entries
         }
      }

      let area = CellArea(cell.x - MARGIN, top - MARGIN, door.w + MARGIN * 2, door.h + MARGIN * 2)
      return MapPicture.render(load(door, frame, into: map), area, changed: changed)
   }
}
