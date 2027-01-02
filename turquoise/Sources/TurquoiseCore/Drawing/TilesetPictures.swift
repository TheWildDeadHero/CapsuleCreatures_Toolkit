/// Draws the parts of a compiled tileset.
struct TilesetPictures
{
   /// Brightness between the grays that stand for the colors of a bank the tileset has none for.
   private static let GRAY_STEP = 2

   let tileset: Tileset

   /// The tileset's metatiles as a map, or nil when it has none.
   let preview: CompiledMap?

   /// The palette bank a fixed tileset's sheets are shown in.
   let bank: Int

   private func colors(of sheet: Sheet, bank: Int) -> [Color5]
   {
      if let own = tileset.palettes[sheet.group]
      {
         return own
      }

      let at = bank - (tileset.place?.palette ?? 0)

      if tileset.bank_colors.indices.contains(at)
      {
         return tileset.bank_colors[at]
      }

      return (1..<TilesetCompiler.BANK_COLORS).map {
         let gray = $0 * TilesetPictures.GRAY_STEP
         return Color5(gray, gray, gray)
      }
   }

   private static func draw(_ tile: Tile, _ colors: [Color5], in image: inout PixelImage, x: Int, y: Int, flips: Int = 0)
   {
      for pixel in CellArea(0, 0, Tile.SIZE, Tile.SIZE).cells
      {
         let index = tile.pixel(pixel.x, pixel.y, flips: flips)

         if index != 0
         {
            image.set((y + pixel.y) * image.w + x + pixel.x, colors[index - 1].expanded)
         }
      }
   }

   private static func draw(_ tiles: [Tile], _ colors: [Color5], in image: inout PixelImage, x: Int, y: Int, across: Int)
   {
      for (i, tile) in tiles.enumerated()
      {
         draw(tile, colors, in: &image, x: x + i % across * Tile.SIZE, y: y + i / across * Tile.SIZE)
      }
   }

   /// A whole sheet, or nil when the tileset has none of that name.
   func sheet(_ name: String) -> PixelImage?
   {
      guard let sheet = tileset.sheets[name], let tiles = try? (0..<sheet.tile_count).map({ try sheet.tile($0, name) }) else
      {
         return nil
      }

      var image = PixelImage(w: sheet.w * Tile.SIZE, h: sheet.tile_count / sheet.w * Tile.SIZE)
      TilesetPictures.draw(tiles, colors(of: sheet, bank: bank), in: &image, x: 0, y: 0, across: sheet.w)
      return image
   }

   /// Rows of tile references beside and below each other.
   func block(_ rows: [[TileRef?]]) -> PixelImage
   {
      var image = PixelImage(w: (rows.first?.count ?? 0) * Tile.SIZE, h: rows.count * Tile.SIZE)

      for (y, row) in rows.enumerated()
      {
         for (x, ref) in row.enumerated()
         {
            if let ref, let sheet = tileset.sheets[ref.sheet], let tile = try? sheet.tile(ref.index, ref.sheet)
            {
               TilesetPictures.draw(tile, colors(of: sheet, bank: bank), in: &image, x: x * Tile.SIZE, y: y * Tile.SIZE,
                                    flips: ref.flips)
            }
         }
      }

      return image
   }

   /// A metatile as the manifest has it, also one that doesn't compile.
   func metatile(_ metatile: JsonObject) -> PixelImage
   {
      let side = TilesetEdits.SIDE

      guard let entries = metatile.array("entries") else
      {
         let given = (metatile.array("tiles")?.items ?? []) + Array(repeating: Json.null, count: TilesetEdits.SLOTS)
         let refs = given.map(TilesetEdits.parse)
         return block((0..<side).map { Array(refs[$0 * side..<($0 + 1) * side]) })
      }

      var image = PixelImage(w: MetatileAtlas.METATILE, h: MetatileAtlas.METATILE)

      if let preview
      {
         MapPicture.draw_metatile(&image, 0, 0, preview, Array(entries.integers.prefix(TilesetEdits.SLOTS)))
      }

      return image
   }

   /// The compiled metatiles, in the manifest's order.
   func metatiles() -> [PixelImage]
   {
      guard let preview else
      {
         return []
      }

      return preview.metatiles.map { entries in
         var image = PixelImage(w: MetatileAtlas.METATILE, h: MetatileAtlas.METATILE)
         MapPicture.draw_metatile(&image, 0, 0, preview, entries)
         return image
      }
   }

   // -- animations ---------------------------------------------------------------------------------------------------

   private static let TARGET_GAP = 4
   private static let TARGETS_PER_ROW = 8
   private static let TARGET_BACKGROUND = Color8(40, 40, 48)

   /// The frame each target of an animation shows at a time, in screen frames.
   static func frames(_ animation: TileAnimation, at time: Int) -> [Int]
   {
      let start = animation.targets.first?.phase ?? 0

      return animation.targets.map {
         ((time + ($0.phase ?? start)) / animation.period + $0.offset) % animation.frames.count
      }
   }

   /// Every target's tiles at a time.
   func targets(_ animation: TileAnimation, frame_sheet: String, bank: Int?, at time: Int) -> PixelImage?
   {
      guard let sheet = tileset.sheets[frame_sheet] else
      {
         return nil
      }

      let shown = TilesetPictures.frames(animation, at: time)
      let gap = TilesetPictures.TARGET_GAP
      let tiles_across = animation.count == TilesetEdits.SLOTS ? TilesetEdits.SIDE : animation.count
      let (w, h) = (tiles_across * Tile.SIZE, (animation.count + tiles_across - 1) / tiles_across * Tile.SIZE)
      let across = min(TilesetPictures.TARGETS_PER_ROW, shown.count)
      let down = (shown.count + across - 1) / across
      let colors = colors(of: sheet, bank: bank ?? self.bank)
      var image = PixelImage(w: across * (w + gap) + gap, h: down * (h + gap) + gap)

      for (k, frame) in shown.enumerated()
      {
         let (x, y) = (gap + k % across * (w + gap), gap + k / across * (h + gap))

         for cell in CellArea(x, y, w, h).cells
         {
            image.set(cell.y * image.w + cell.x, TilesetPictures.TARGET_BACKGROUND)
         }

         TilesetPictures.draw(animation.frames[frame], colors, in: &image, x: x, y: y, across: tiles_across)
      }

      return image
   }
}

extension Tileset
{
   private static let TILE_BYTES = 32

   /// Bytes the engine keeps for an animation, and for a target besides its first.
   private static let ANIMATION_BYTES = 12
   private static let TARGET_BYTES = 4

   /// Bytes of ROM saved by animations showing their frames in several places, against an animation for each.
   var saved_by_targets: Int
   {
      return animations.reduce(0) { sum, animation in
         let frames = animation.frames.count * animation.count * Tileset.TILE_BYTES
         return sum + (animation.targets.count - 1) * (frames + Tileset.ANIMATION_BYTES - Tileset.TARGET_BYTES)
      }
   }
}
