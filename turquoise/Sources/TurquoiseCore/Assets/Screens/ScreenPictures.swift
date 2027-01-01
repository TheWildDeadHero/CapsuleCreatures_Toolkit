/// Draws what a full-screen scene loads, the way video memory holds it. Colors are BGR555 numbers.
enum ScreenPictures
{
   /// Tiles across a sheet that doesn't say.
   static let SHEET_COLUMNS = 16

   /// Pixels across and down a palette's color.
   static let SWATCH = 12

   /// Colors of a palette in a row: a bank.
   static let SWATCHES_ACROSS = ScreenGraphics.BANK_COLORS

   /// How a map or a sheet is drawn: with which palette, bank and tiles.
   struct Look
   {
      var palette: String?
      var bank = 0
      var tiles: String?

      /// The number the first of those tiles has.
      var first_tile = 0
   }

   /// The tiles bytes hold.
   static func tiles(_ data: some RandomAccessCollection<UInt8>, bits: Int) -> [Tile]
   {
      let bytes = Array(data)
      let (per_byte, size) = (Tile.BITS_8BPP / bits, Tile.PIXELS * bits / Tile.BITS_8BPP)

      return (0..<bytes.count / size).map { number in
         Tile(pixels: (0..<Tile.PIXELS).map { pixel in
            let byte = bytes[number * size + pixel / per_byte]
            return byte >> UInt8(pixel % per_byte * bits) & UInt8(1 << bits - 1)
         })
      }
   }

   /// A palette asset's colors, or grays when there is none that compiles.
   static func colors(_ project: AssetProject, _ key: String?) -> [Int]
   {
      if let palette = key.flatMap(project.find), palette.text("kind") == AssetCompiler.Kind.PALETTE,
         case .palette(let colors) = try? ScreenGraphics.check(project, palette)
      {
         return colors
      }

      return ScreenGraphics.gray_ramp().map { Color5(Color8(manifest: .string($0)) ?? Color8(0, 0, 0)).bgr555 }
   }

   /// The color a palette shows at a place, on the screen; one past its end is told by a loud color.
   static func shown(_ colors: [Int], _ index: Int) -> Color8
   {
      return (colors.indices.contains(index) ? AssetValues.color(colors[index]) : Color5.MISSING).expanded
   }

   /// Draws a tile without its transparent pixels.
   static func draw(_ tile: Tile, _ colors: [Int], bank: Int, bits: Int, flips: Int = 0, in image: inout PixelImage,
                    _ x: Int, _ y: Int)
   {
      let first = bits == Tile.BITS_8BPP ? 0 : bank * ScreenGraphics.BANK_COLORS

      for row in 0..<Tile.SIZE
      {
         for column in 0..<Tile.SIZE
         {
            let index = tile.pixel(column, row, flips: flips)

            if index > 0
            {
               image.put(x + column, y + row, shown(colors, first + index))
            }
         }
      }
   }

   /// Tiles in rows, or each at a place of its own.
   static func sheet(_ tiles: [Tile], _ colors: [Int], bank: Int, bits: Int, columns: Int,
                     places: [Cell]? = nil) -> PixelImage
   {
      let columns = max(1, columns)
      let places = places ?? tiles.indices.map { Cell($0 % columns, $0 / columns) }
      let rows = (places.map(\.y).max() ?? 0) + 1
      var image = PixelImage(w: columns * Tile.SIZE, h: rows * Tile.SIZE)

      for (tile, place) in zip(tiles, places)
      {
         draw(tile, colors, bank: bank, bits: bits, in: &image, place.x * Tile.SIZE, place.y * Tile.SIZE)
      }

      return image
   }

   /// Where drawn tiles that are cut by blocks lie on their canvas, so the sheet shows them as they were drawn.
   private static func places(_ asset: JsonObject, _ count: Int) -> (across: Int, places: [Cell])?
   {
      guard let block = asset.array("block")?.integers, block.count == 2, let width = asset.integer("width") else
      {
         return nil
      }

      let (w, h, across) = (block[0], block[1], width / Tile.SIZE)
      let in_row = max(1, across / w)
      return (across, (0..<count).map { number in
         let (cut, tile) = number.quotientAndRemainder(dividingBy: w * h)
         return Cell(cut % in_row * w + tile % w, cut / in_row * h + tile / w)
      })
   }

   /// Tiles across the sheet of a tiles asset.
   static func columns(_ asset: JsonObject, _ tiles: CompiledTiles) -> Int
   {
      if tiles.columns > 0
      {
         return tiles.columns
      }

      return asset.has("block") ? SHEET_COLUMNS : asset.integer("width").map { max(1, $0 / Tile.SIZE) } ?? SHEET_COLUMNS
   }

   private static func map(_ map: CompiledTilemap, _ tiles: [Tile], _ colors: [Int], bits: Int,
                           first: Int) -> PixelImage
   {
      let rows = max(1, (map.cells.count + map.columns - 1) / map.columns)
      var image = PixelImage(w: map.columns * Tile.SIZE, h: rows * Tile.SIZE)

      for (i, entry) in map.cells.enumerated()
      {
         let number = (map.is_affine ? entry : ScreenEntry.tile(entry)) - first

         if tiles.indices.contains(number)
         {
            draw(tiles[number], colors, bank: map.is_affine ? 0 : ScreenEntry.bank(entry),
                 bits: map.is_affine ? Tile.BITS_8BPP : bits, flips: map.is_affine ? 0 : ScreenEntry.flips(entry),
                 in: &image, i % map.columns * Tile.SIZE, i / map.columns * Tile.SIZE)
         }
      }

      return image
   }

   /// A palette's colors, a bank in each row.
   static func swatches(_ colors: [Int]) -> PixelImage
   {
      let rows = max(1, (colors.count + SWATCHES_ACROSS - 1) / SWATCHES_ACROSS)
      var image = PixelImage(w: SWATCHES_ACROSS * SWATCH, h: rows * SWATCH)

      for i in colors.indices
      {
         let area = CellArea(i % SWATCHES_ACROSS * SWATCH, i / SWATCHES_ACROSS * SWATCH, SWATCH, SWATCH)
         image.fill(area, shown(colors, i))
      }

      return image
   }

   /// An asset as a picture: tiles as a sheet, a map drawn with a block of tiles, or a palette's colors.
   static func picture(_ project: AssetProject, _ key: String, _ look: Look) throws -> PixelImage
   {
      let asset = try project.get(key)
      let compiled = try ScreenGraphics.check(project, asset)
      let colors = colors(project, look.palette)

      switch compiled
      {
         case .palette(let own):
            return swatches(own)

         case .tiles(let tiles):
            let drawn = self.tiles(tiles.data, bits: tiles.bits)
            let placed = places(asset, drawn.count)
            return sheet(drawn, colors, bank: look.bank, bits: tiles.bits,
                         columns: placed?.across ?? columns(asset, tiles), places: placed?.places)

         case .tilemap(let map):
            let used = try look.tiles.flatMap(project.find).map { try ScreenGraphics.check(project, $0) }

            guard case .tiles(let tiles) = used else
            {
               return self.map(map, [], colors, bits: Tile.BITS_4BPP, first: look.first_tile)
            }

            return self.map(map, self.tiles(tiles.data, bits: tiles.bits), colors, bits: tiles.bits,
                            first: look.first_tile)

         default:
            throw DocumentError("\(key) has no picture")
      }
   }

   /// All tiles of an asset in the order of their numbers, to pick one from.
   static func strip(_ project: AssetProject, _ key: String, palette: String?, bank: Int) -> PixelImage?
   {
      guard let asset = project.find(key), case .tiles(let tiles) = try? ScreenGraphics.check(project, asset) else
      {
         return nil
      }

      return sheet(self.tiles(tiles.data, bits: tiles.bits), colors(project, palette), bank: bank, bits: tiles.bits,
                   columns: SHEET_COLUMNS)
   }
}
