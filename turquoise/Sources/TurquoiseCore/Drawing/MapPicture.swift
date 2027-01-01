/// Draws compiled maps the way the engine shows them.
public enum MapPicture
{
   /// Tiles along a side of a metatile.
   private static let TILES_PER_SIDE = 2

   /// A tile layer of a cell.
   struct Layer: Hashable
   {
      let cell: Cell
      let layer: Int
   }

   /// Draws a rectangle of a map, border included.
   public static func render(_ map: CompiledMap, _ area: CellArea) -> PixelImage { render(map, area, changed: [:]) }

   /// Draws a rectangle of a map where some layers of cells show other entries, as a door's do.
   static func render(_ map: CompiledMap, _ area: CellArea, changed: [Layer: [Int]]) -> PixelImage
   {
      let size = MetatileAtlas.METATILE
      var image = PixelImage(w: area.w * size, h: area.h * size)
      let backdrop = map.backdrop.expanded

      for pixel in 0..<image.count
      {
         image.set(pixel, backdrop)
      }

      let order = MapLayers.draw_order(map.layers)

      for cell in area.cells
      {
         for layer in order
         {
            let id = map.metatile(layer: layer, at: cell)
            let own = id < map.metatiles.count ? map.metatiles[id] : []
            let entries = changed.isEmpty ? own : changed[Layer(cell: cell, layer: layer)] ?? own
            draw_metatile(&image, (cell.x - area.x) * size, (cell.y - area.y) * size, map, entries)
         }
      }

      return image
   }

   /// Draws a metatile's four tiles, leaving pixels it does not cover as they are.
   static func draw_metatile(_ image: inout PixelImage, _ left: Int, _ top: Int, _ map: CompiledMap,
                             _ entries: [Int])
   {
      for (i, entry) in entries.enumerated()
      {
         draw_entry(&image, left + i % TILES_PER_SIDE * Tile.SIZE, top + i / TILES_PER_SIDE * Tile.SIZE, map, entry)
      }
   }

   /// Draws the tile a map entry names.
   static func draw_entry(_ image: inout PixelImage, _ left: Int, _ top: Int, _ map: CompiledMap,
                                  _ entry: Int)
   {
      let index = entry & CompiledMap.ENTRY_TILE_MASK
      let bank = entry >> CompiledMap.ENTRY_BANK_SHIFT

      // An entry may name a tile no tileset of the map places: VRAM is blank there.
      guard index < map.tiles.count else
      {
         return
      }

      let tile = map.tiles[index]

      for y in 0..<Tile.SIZE
      {
         for x in 0..<Tile.SIZE
         {
            let color = tile.pixel(x, y, flips: entry)

            if color != 0
            {
               let shown = bank < map.palettes.count ? map.palettes[bank][color - 1] : Color5.MISSING
               image.set((top + y) * image.w + left + x, shown.expanded)
            }
         }
      }
   }
}
