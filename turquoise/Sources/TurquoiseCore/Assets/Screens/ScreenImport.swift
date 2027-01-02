import Foundation

/// Makes screen graphics of palette PNG files, and writes them back as such files for a paint program.
enum ScreenImport
{
   private typealias Kind = AssetCompiler.Kind

   /// The folder beside the manifest imported tiles go to.
   private static let FOLDER = "screen"
   private static let BLANK_NAME = "graphics"
   private static let MOST_TILES = ScreenEntry.MAX_TILE + 1
   private static let BANK_BITS = 4
   private static let PIXEL_MASK: UInt8 = 0xF
   private static let COLOR_BYTES = 3

   /// Screen blocks side by side in the widest map of a layer.
   private static let WIDE_BLOCKS = 2
   private static let BLOCK_CELLS = ScreenGraphics.ROW_CELLS

   /// What becomes of an image.
   struct Options
   {
      var bits = Tile.BITS_4BPP

      /// Whether a map of the image is made; without one every tile is kept, in reading order, as sprites need them.
      var has_map = true
      var has_palette = true

      /// Whether a tile that is there already is used again, and also when it is flipped.
      var shares = true
      var flips = true
   }

   /// Cuts an image into tiles and the map entries that show it. With 16 colors a tile's pixels have to lie in one
   /// bank.
   static func cut(_ image: IndexedImage, _ options: Options) throws -> (tiles: [Tile], entries: [Int])
   {
      guard image.w > 0, image.h > 0, image.w % Tile.SIZE == 0, image.h % Tile.SIZE == 0 else
      {
         throw DocumentError("\(image.w) x \(image.h): an image of tiles is a multiple of 8 pixels each way")
      }

      var tiles: [Tile] = []
      var entries: [Int] = []
      var seen: [Tile: Int] = [:]

      for row in 0..<image.h / Tile.SIZE
      {
         for column in 0..<image.w / Tile.SIZE
         {
            let (tile, bank) = try split(image.tile(column, row), options.bits, column, row)
            let looks = options.shares ? tile.orientations.prefix(options.flips ? tile.orientations.count : 1) : []

            if let known = looks.first(where: { seen[$0.tile] != nil }), let number = seen[known.tile]
            {
               entries.append(try ScreenEntry.make(number, bank: bank, flips: known.flips))
               continue
            }

            guard tiles.count < MOST_TILES else
            {
               throw DocumentError("more than \(MOST_TILES) tiles")
            }

            entries.append(try ScreenEntry.make(tiles.count, bank: bank))
            seen[tile] = seen[tile] ?? tiles.count
            tiles.append(tile)
         }
      }

      return (tiles, entries)
   }

   /// A tile's pixels within their bank, and the bank.
   private static func split(_ tile: Tile, _ bits: Int, _ column: Int, _ row: Int) throws -> (tile: Tile, bank: Int)
   {
      guard bits == Tile.BITS_4BPP else
      {
         return (tile, 0)
      }

      let pixels = (0..<Tile.PIXELS).map { UInt8(tile.pixel($0 % Tile.SIZE, $0 / Tile.SIZE, flips: 0)) }
      let banks = Set(pixels.filter { $0 & PIXEL_MASK > 0 }.map { Int($0) >> BANK_BITS }).sorted()

      guard banks.count < 2 else
      {
         let named = banks.map(String.init).joined(separator: ", ")
         throw DocumentError("tile \(column),\(row) mixes palette banks [\(named)]; a 4bpp tile uses one bank of 16")
      }

      return (Tile(pixels: pixels.map { $0 & PIXEL_MASK }), banks.first ?? 0)
   }

   /// An image's entries as a layer's map holds them: rows of 32 cells, and a wider image's right half behind its left.
   static func block_order(_ entries: [Int], columns: Int, rows: Int) throws -> [Int]
   {
      guard columns <= WIDE_BLOCKS * BLOCK_CELLS else
      {
         throw DocumentError("\(columns) tiles across: a layer's map is at most \(WIDE_BLOCKS * BLOCK_CELLS) cells " +
                             "wide")
      }

      if columns <= BLOCK_CELLS
      {
         let empty = Array(repeating: 0, count: BLOCK_CELLS - columns)
         return (0..<rows).flatMap { Array(entries[$0 * columns..<($0 + 1) * columns]) + empty }
      }

      return stride(from: 0, to: rows, by: BLOCK_CELLS).flatMap { top in
         [0, BLOCK_CELLS].flatMap { left in
            CellArea(left, top, BLOCK_CELLS, BLOCK_CELLS).cells.map { cell in
               cell.y < rows && cell.x < columns ? entries[cell.y * columns + cell.x] : 0
            }
         }
      }
   }

   /// Makes assets of a palette PNG. The tiles go to a file beside the manifest, at once.
   /// - Returns: the keys of the assets, the tiles first.
   static func run(_ project: AssetProject, _ name: String, _ path: String, _ options: Options = Options()) throws
      -> [String]
   {
      let image = try PngFile.read_indices(path)
      var used = options
      used.shares = options.shares && options.has_map
      let (tiles, entries) = try cut(image, used)
      let stem = name.firstIndex(of: ":").map { String(name[name.index(after: $0)...]) } ?? name
      let file = "\(FOLDER)/\(file_name(stem)).\(options.bits)bpp"
      let kinds = [Kind.TILES] + (options.has_map ? [Kind.TILEMAP] : []) + (options.has_palette ? [Kind.PALETTE] : [])
      try kinds.forEach { try project.check_new_key(.string(ScreenGraphics.full_key($0, stem))) }
      try Files.write(Files.join(project.folder, file), tiles.flatMap { $0.bytes(bits: options.bits) })

      let block = asset(Kind.TILES, stem, [("data", .string(file)), ("bpp", .int(options.bits))])

      if !options.has_map
      {
         block["columns"] = .int(image.w / Tile.SIZE)
      }

      var added = [try ScreenGraphics.add(project, block)]

      if options.has_map
      {
         let cells = try block_order(entries, columns: image.w / Tile.SIZE, rows: image.h / Tile.SIZE)
         added.append(try ScreenGraphics.add(project, asset(Kind.TILEMAP, stem, [("cells", .integers(cells))])))
      }

      if options.has_palette
      {
         let colors = try colors(of: path, used: Int(image.indices.max() ?? 0) + 1)
         added.append(try ScreenGraphics.add(project, asset(Kind.PALETTE, stem, [("colors", .strings(colors))])))
      }

      return added
   }

   private static func asset(_ kind: String, _ stem: String, _ more: [(String, Json)]) -> JsonObject
   {
      return JsonObject([("key", .string(ScreenGraphics.full_key(kind, stem))), ("kind", .string(kind))] + more)
   }

   private static func file_name(_ stem: String) -> String
   {
      let parts = stem.lowercased().split { !($0.isASCII && ($0.isLetter || $0.isNumber || $0 == "_")) }
      let name = parts.joined(separator: "_").drop { $0 == "_" }
      let end = name.lastIndex { $0 != "_" }
      return end.map { String(name[...$0]) } ?? BLANK_NAME
   }

   /// The file's palette in whole banks, as far as the image uses it.
   private static func colors(of path: String, used: Int) throws -> [String]
   {
      let stored = try PngFile.read_palette(path).colors
      let bank = ScreenGraphics.BANK_COLORS
      let count = min(ScreenCompiler.MAX_COLORS, (used + bank - 1) / bank * bank)

      return (0..<count).map { i in
         let at = i * COLOR_BYTES
         let color = at + COLOR_BYTES <= stored.count ? Array(stored[at..<at + COLOR_BYTES]) : [0, 0, 0]
         return Color8(color[0], color[1], color[2]).manifest_text
      }
   }

   /// Writes a block of tiles as a palette PNG that can be imported again: its pixels are the places in the palette.
   static func export(_ project: AssetProject, _ key: String, to path: String, _ look: ScreenPictures.Look) throws
   {
      let asset = try project.get(key)

      guard asset.text("kind") == Kind.TILES, case .tiles(let tiles) = try ScreenGraphics.check(project, asset) else
      {
         throw DocumentError("\(key) is not tiles")
      }

      let columns = ScreenPictures.columns(asset, tiles)
      let rows = max(1, (tiles.count + columns - 1) / columns)
      let first = tiles.bits == Tile.BITS_8BPP ? 0 : look.bank * ScreenGraphics.BANK_COLORS
      let drawn = ScreenPictures.tiles(tiles.data, bits: tiles.bits)
      var image = IndexedImage(w: columns * Tile.SIZE, h: rows * Tile.SIZE,
                               indices: Array(repeating: 0, count: columns * rows * Tile.PIXELS))

      for (number, tile) in drawn.enumerated()
      {
         for pixel in CellArea(0, 0, Tile.SIZE, Tile.SIZE).cells
         {
            let (x, y) = (number % columns * Tile.SIZE + pixel.x, number / columns * Tile.SIZE + pixel.y)
            image.indices[y * image.w + x] = UInt8(first + tile.pixel(pixel.x, pixel.y, flips: 0))
         }
      }

      let colors = ScreenPictures.colors(project, look.palette)
      let count = max(colors.count, Int(image.indices.max() ?? 0) + 1)
      let palette = (0..<count).flatMap { i in
         let color = ScreenPictures.shown(colors, i)
         return [color.r, color.g, color.b]
      }
      try PngFile.write_indices(path, image, (palette, []))
   }
}
