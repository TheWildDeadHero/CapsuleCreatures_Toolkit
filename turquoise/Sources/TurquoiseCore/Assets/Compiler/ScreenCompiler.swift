import Foundation

/// A block of tiles as video memory holds it.
struct CompiledTiles
{
   let data: [UInt8]

   /// Its tiles.
   let count: Int

   /// Bits of each pixel: 4 or 8.
   let bits: Int

   /// Tiles across when it is shown as a picture; 0 when it doesn't say.
   let columns: Int
}

/// A map of tiles.
struct CompiledTilemap
{
   /// Its entries, rows first.
   let cells: [Int]

   /// Whether it is for a layer that turns and scales (entries are tile numbers).
   let is_affine: Bool

   /// Entries across.
   let columns: Int
}

/// Compiles what a full-screen scene loads: blocks of tiles, tile maps and palettes.
enum ScreenCompiler
{
   /// Entries across a map that doesn't say: the width of a screen block.
   static let DEFAULT_COLUMNS = 32

   /// Most colors of a palette: those of backgrounds and sprites together.
   static let MAX_COLORS = 512
   static let MAX_COUNT = 0xFFFF
   static let MAX_AFFINE_ENTRY = 0xFF
   static let MAX_COLUMNS = 255

   private static let MAX_INDEX_8BPP = 255
   private static let MAX_BGR555 = 0x7FFF
   private static let ENTRY_BYTES = 2
   private static let BYTE_BITS = 8
   private static let PAIR = 2
   private static let DATA_PATHS = "data paths are relative, with '/' separators"
   private static let SHAPE_KEYS = ["width", "height", "fill", "block"]

   /// Compiles a block of tiles, raw or drawn.
   static func tiles(_ asset: JsonObject, _ source: AssetSource, _ where_: String) throws -> CompiledTiles
   {
      guard let bits = asset.get("bpp", missing: .int(Tile.BITS_4BPP)).whole,
            bits == Tile.BITS_4BPP || bits == Tile.BITS_8BPP else
      {
         throw ManifestError("\(where_): bpp must be 4 or 8")
      }

      let tile_bytes = Tile.PIXELS * bits / BYTE_BITS
      let columns = try whole(asset, "columns", 0...MAX_COLUMNS, missing: 0, where_)

      guard asset.has("data") != asset.has("shapes") else
      {
         throw ManifestError("\(where_): tiles take \"data\" (raw tile bytes) or \"shapes\", one of them")
      }

      let data: [UInt8]

      if asset.has("data")
      {
         if let extra = SHAPE_KEYS.first(where: asset.has)
         {
            throw ManifestError("\(where_): \(extra) belongs to shapes")
         }

         data = try read_data(asset["data"], source, where_)

         guard !data.isEmpty, data.count % tile_bytes == 0 else
         {
            throw ManifestError("\(where_): \(asset["data"].words) is \(data.count) bytes, not whole \(bits)bpp tiles")
         }
      }
      else
      {
         data = try drawn_tiles(asset, bits, where_)
      }

      let count = data.count / tile_bytes

      guard count <= MAX_COUNT else
      {
         throw ManifestError("\(where_): \(count) tiles (at most \(MAX_COUNT))")
      }

      return CompiledTiles(data: data, count: count, bits: bits, columns: columns)
   }

   private static func drawn_tiles(_ asset: JsonObject, _ bits: Int, _ where_: String) throws -> [UInt8]
   {
      guard let w = AssetValues.loose(asset["width"], 1...Int(Int32.max)),
            let h = AssetValues.loose(asset["height"], 1...Int(Int32.max)), w % Tile.SIZE == 0,
            h % Tile.SIZE == 0 else
      {
         throw ManifestError("\(where_): width and height are positive multiples of 8 pixels")
      }

      let highest = bits == Tile.BITS_8BPP ? MAX_INDEX_8BPP : Quantizer.MAX_COLORS
      let fill = try whole(asset, "fill", 0...highest, missing: 0, where_)

      guard let shapes = asset.array("shapes") else
      {
         throw ManifestError("\(where_): shapes is a list")
      }

      let picture = try AssetValues.draw(w, h, fill: fill, shapes.items, color_count: highest, where_)
      let (across, down) = (w / Tile.SIZE, h / Tile.SIZE)

      guard let block = AssetValues.numbers(asset.get("block", missing: .integers([across, down])),
                                            1...Int(Int32.max), count: PAIR),
            across % block[0] == 0, down % block[1] == 0 else
      {
         throw ManifestError("\(where_): block is [columns, rows] of tiles that divide the canvas")
      }

      // The tiles of one block follow each other, then those of the next.
      return stride(from: 0, to: down, by: block[1]).flatMap { top in
         stride(from: 0, to: across, by: block[0]).flatMap { left in
            CellArea(left, top, block[0], block[1]).cells.flatMap { picture.tile($0.x, $0.y).bytes(bits: bits) }
         }
      }
   }

   /// Compiles a tile map, raw or listed.
   static func tilemap(_ asset: JsonObject, _ source: AssetSource, _ where_: String) throws -> CompiledTilemap
   {
      guard let is_affine = asset.get("affine", missing: false).flag else
      {
         throw ManifestError("\(where_): affine is true or false")
      }

      let columns = try whole(asset, "columns", 1...MAX_COLUMNS, missing: DEFAULT_COLUMNS, where_)

      guard asset.has("data") != asset.has("cells") else
      {
         throw ManifestError("\(where_): a tilemap takes \"data\" (a raw file) or \"cells\", one of them")
      }

      let cells: [Int]

      if asset.has("data")
      {
         cells = try stored_cells(asset["data"], is_affine, source, where_)
      }
      else
      {
         let highest = is_affine ? MAX_AFFINE_ENTRY : MAX_COUNT

         guard let listed = AssetValues.numbers(asset["cells"], 0...highest) else
         {
            throw ManifestError("\(where_): cells are entries 0-\(highest)")
         }

         cells = listed
      }

      guard (1...MAX_COUNT).contains(cells.count) else
      {
         throw ManifestError("\(where_): a tilemap has 1-\(MAX_COUNT) entries")
      }

      return CompiledTilemap(cells: cells, is_affine: is_affine, columns: columns)
   }

   private static func stored_cells(_ path: Json, _ is_affine: Bool, _ source: AssetSource,
                                    _ where_: String) throws -> [Int]
   {
      let data = try read_data(path, source, where_)

      if is_affine
      {
         return data.map(Int.init)
      }

      guard data.count % ENTRY_BYTES == 0 else
      {
         throw ManifestError("\(where_): \(path.words) is \(data.count) bytes, not whole 16-bit entries")
      }

      return stride(from: 0, to: data.count, by: ENTRY_BYTES).map { Int(data[$0]) | Int(data[$0 + 1]) << BYTE_BITS }
   }

   /// Compiles a palette.
   /// - Returns: its colors as BGR555.
   static func palette(_ asset: JsonObject, _ where_: String) throws -> [Int]
   {
      guard let colors = asset.array("colors")?.items, (1...MAX_COLORS).contains(colors.count) else
      {
         throw ManifestError("\(where_): colors lists 1-\(MAX_COLORS) colours")
      }

      return try colors.enumerated().map { i, color in
         guard color.integer != nil else
         {
            return try Color5(manifest: color, "\(where_) colour \(i)").bgr555
         }

         guard let entry = AssetValues.strict(color, 0...MAX_BGR555) else
         {
            throw ManifestError("\(where_): colour \(i) is a BGR555 value 0-\(MAX_BGR555)")
         }

         return entry
      }
   }

   private static func whole(_ asset: JsonObject, _ key: String, _ range: ClosedRange<Int>, missing: Int,
                             _ where_: String) throws -> Int
   {
      guard let value = AssetValues.strict(asset.get(key, missing: .int(missing)), range) else
      {
         throw ManifestError("\(where_): \(key) must be \(range.lowerBound)-\(range.upperBound)")
      }

      return value
   }

   private static func read_data(_ path: Json, _ source: AssetSource, _ where_: String) throws -> [UInt8]
   {
      let file = try AssetValues.file(path, in: source.folder, where_, rule: DATA_PATHS)

      do
      {
         return try Files.read(file)
      }
      catch
      {
         let reason = Files.exists(file) ? error.localizedDescription : "No such file or directory"
         throw ManifestError("\(where_): \(path.words): \(reason)")
      }
   }
}
