/// Reads and changes the assets a full-screen scene loads: blocks of tiles, tile maps and palettes. Every change is
/// compiled before it is kept. Run the changes inside an edit of the manifest.
enum ScreenGraphics
{
   private typealias Kind = AssetCompiler.Kind

   /// The kinds in the order they are listed.
   static let KINDS = [Kind.TILES, Kind.TILEMAP, Kind.PALETTE]
   static let BANK_COLORS = AssetValues.PALETTE_ENTRIES
   static let MOST_BANKS = ScreenCompiler.MAX_COLORS / BANK_COLORS

   /// Entries across a stored row unless the map says.
   static let ROW_CELLS = ScreenCompiler.DEFAULT_COLUMNS
   static let MAX_BGR555 = 0x7FFF

   private static let GRAY_STEP = 2
   private static let CHANNEL_MAX = 31
   private static let NEW_TILES = (w: 32, h: 8)
   private static let NEW_ROWS = 32
   private static let DATA = "data"
   private static let CELLS = "cells"
   private static let COLUMNS = "columns"
   private static let COLORS = "colors"
   private static let DATA_MAP = "reads a data file; turn it into cells first"

   /// What a color is called when it can't be read.
   private static let ANY = "color"

   // -- reading ------------------------------------------------------------------------------------------------------

   /// The assets of the three kinds.
   static func all(_ project: AssetProject) -> [JsonObject]
   {
      return project.assets().filter { KINDS.contains($0.text("kind") ?? "") }
   }

   /// A key with its kind in front.
   static func full_key(_ kind: String, _ name: String) -> String
   {
      return name.hasPrefix(kind + ":") ? name : "\(kind):\(name)"
   }

   /// Compiles an asset, which has to work.
   @discardableResult
   static func check(_ project: AssetProject, _ asset: JsonObject) throws -> CompiledAsset
   {
      let report = project.compile(asset)

      guard report.error == nil, let compiled = report.compiled else
      {
         throw DocumentError(report.error ?? "not a screen graphics asset")
      }

      return compiled
   }

   /// A map's entries across a stored row.
   static func columns(_ map: JsonObject) -> Int { map.integer(COLUMNS) ?? ROW_CELLS }

   /// Whether an asset's data lies in a file of its own.
   static func is_stored(_ asset: JsonObject) -> Bool { asset.has(DATA) }

   /// An asset in one line.
   static func describe(_ project: AssetProject, _ asset: JsonObject) -> String
   {
      let report = project.compile(asset)
      let key = asset["key"].words
      let stored = asset.text(DATA).map { "data \($0)" }

      switch report.error == nil ? report.compiled : nil
      {
         case .tiles(let tiles):
            let drawn = "shapes \(asset["width"].words) x \(asset["height"].words)"
            let block = asset.array("block")?.integers ?? []
            let cut = block.count > 1 ? ", blocks \(block[0]) x \(block[1])" : ""
            return "\(key): \(tiles.count) tiles \(tiles.bits)bpp (\(stored ?? drawn)\(cut))"

         case .tilemap(let map):
            let kind = map.is_affine ? "affine bytes" : "entries"
            return "\(key): \(map.cells.count) \(kind), \(map.columns) a row (\(stored ?? CELLS))"

         case .palette(let colors):
            let banks = (colors.count + BANK_COLORS - 1) / BANK_COLORS
            return "\(key): \(colors.count) colours (\(banks) bank\(colors.count > BANK_COLORS ? "s" : ""))"

         default:
            return "\(key): \(report.error ?? "None")"
      }
   }

   // -- new assets ---------------------------------------------------------------------------------------------------

   /// Banks of gray, black first.
   static func gray_ramp(_ banks: Int = 1) -> [String]
   {
      return (0..<max(0, banks) * BANK_COLORS).map { i in
         let gray = min(CHANNEL_MAX, i % BANK_COLORS * GRAY_STEP)
         return hex(Color5(gray, gray, gray).bgr555)
      }
   }

   /// Adds an asset once it compiles.
   @discardableResult
   static func add(_ project: AssetProject, _ asset: JsonObject) throws -> String
   {
      try check(project, asset)
      return try project.add(asset)["key"].words
   }

   /// Adds an empty canvas for tiles.
   static func add_tiles(_ project: AssetProject, _ name: String, width: Int = NEW_TILES.w, height: Int = NEW_TILES.h,
                         bits: Int = Tile.BITS_4BPP) throws
   {
      try add(project, JsonObject([("key", .string(full_key(Kind.TILES, name))), ("kind", .string(Kind.TILES)),
                                   ("bpp", .int(bits)), ("width", .int(width)), ("height", .int(height)), ("fill", 0),
                                   ("shapes", [])]))
   }

   /// Adds a map that shows the first tile everywhere.
   static func add_tilemap(_ project: AssetProject, _ name: String, rows: Int = NEW_ROWS, columns: Int = ROW_CELLS,
                           is_affine: Bool = false) throws
   {
      let cells = Array(repeating: 0, count: max(0, rows * columns))
      let map = JsonObject([("key", .string(full_key(Kind.TILEMAP, name))), ("kind", .string(Kind.TILEMAP)),
                            (CELLS, .integers(cells))])

      if columns != ROW_CELLS
      {
         map[COLUMNS] = .int(columns)
      }

      if is_affine
      {
         map["affine"] = true
      }

      try add(project, map)
   }

   /// Adds a palette of grays.
   static func add_palette(_ project: AssetProject, _ name: String, banks: Int = 1) throws
   {
      try add(project, JsonObject([("key", .string(full_key(Kind.PALETTE, name))), ("kind", .string(Kind.PALETTE)),
                                   (COLORS, .strings(gray_ramp(banks)))]))
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Changes a copy of an asset, and keeps it once it compiles.
   private static func edit(_ project: AssetProject, _ key: String, _ change: (JsonObject) throws -> Void) throws
   {
      let asset = try project.get(key)

      guard KINDS.contains(asset.text("kind") ?? "") else
      {
         throw DocumentError("\(JsonText.repr(.string(key))) is a \(asset["kind"].words), not tiles, a tilemap or a " +
                             "palette")
      }

      let changed = asset.copy()
      try change(changed)
      try check(project, changed)
      asset.keys.forEach { asset.remove($0) }
      changed.entries.forEach { asset[$0] = $1 }
   }

   /// Sets fields of an asset; null takes one out.
   static func set(_ project: AssetProject, _ key: String, _ fields: [(String, Json)]) throws
   {
      try edit(project, key)
      { asset in
         for (name, value) in fields
         {
            if value.is_null
            {
               asset.remove(name)
            }
            else
            {
               asset[name] = value
            }
         }
      }
   }

   /// Sets the shapes tiles are drawn with.
   static func set_shapes(_ project: AssetProject, _ key: String, _ shapes: Json) throws
   {
      guard shapes.array != nil else
      {
         throw DocumentError("shapes is a list of shape objects")
      }

      guard try !is_stored(project.get(key)) else
      {
         throw DocumentError("\(key) is a data file; its tiles have no shapes")
      }

      try set(project, key, [("shapes", shapes)])
   }

   // -- colors -------------------------------------------------------------------------------------------------------

   /// A palette entry as BGR555, from "#rrggbb" or such a number.
   static func color(_ value: Json) throws -> Int
   {
      if let number = value.integer
      {
         guard (0...MAX_BGR555).contains(number) else
         {
            throw DocumentError("\(number) is not a BGR555 colour (0-\(MAX_BGR555))")
         }

         return number
      }

      guard let color = Color8(manifest: value) else
      {
         throw DocumentError("colours are '#rrggbb' or a BGR555 number, got \(JsonText.repr(value))")
      }

      return Color5(color).bgr555
   }

   /// A BGR555 color as "#rrggbb" that reads back as the same color.
   static func hex(_ entry: Int) -> String
   {
      let channels = AssetValues.color(entry).channels.map { UInt8($0 << Color5.DROPPED_BITS) }
      return Color8(channels[0], channels[1], channels[2]).manifest_text
   }

   /// Sets a color of a palette; the place after the last one adds it.
   static func set_color(_ project: AssetProject, _ key: String, _ index: Int, _ value: Json) throws
   {
      _ = try color(value)
      try edit(project, key)
      { palette in
         let colors = palette.array_or_new(COLORS)

         guard (0...colors.count).contains(index) else
         {
            throw DocumentError("entry \(index): the palette has \(colors.count) colours")
         }

         colors.items.replaceSubrange(index..<min(index + 1, colors.count), with: [value])
      }
   }

   /// Sets how many banks a palette has: new ones are gray, and the last ones go.
   static func set_banks(_ project: AssetProject, _ key: String, _ banks: Int) throws
   {
      guard (1...ScreenCompiler.MAX_COLORS).contains(banks * BANK_COLORS) else
      {
         throw DocumentError("a palette has 1-\(MOST_BANKS) banks")
      }

      try edit(project, key)
      { palette in
         let kept = (palette.array(COLORS)?.items ?? []).prefix(banks * BANK_COLORS)
         palette[COLORS] = .array(JsonArray(kept + gray_ramp(banks).dropFirst(kept.count).map { .string($0) }))
      }
   }

   // -- maps ---------------------------------------------------------------------------------------------------------

   /// Takes a map's entries from its file into the manifest, so they can be painted. The file stays.
   static func to_cells(_ project: AssetProject, _ key: String) throws
   {
      guard case .tilemap(let map) = try check(project, project.get(key)) else
      {
         throw DocumentError("\(key) is not a tilemap")
      }

      try set(project, key, [(DATA, .null), (CELLS, .integers(map.cells))])
   }

   private static func painted(_ project: AssetProject, _ key: String) throws -> JsonObject
   {
      let map = try project.get(key)

      guard map.has(CELLS) else
      {
         throw DocumentError("\(key) \(DATA_MAP)")
      }

      return map
   }

   /// Writes an entry into a rectangle of a map. With a step each next cell's tile is that much higher, for tiles that
   /// follow each other.
   static func paint(_ project: AssetProject, _ key: String, _ area: CellArea, _ entry: Int, step: Int = 0) throws
   {
      let map = try painted(project, key)
      let across = columns(map)
      let is_affine = map["affine"].is_truthy

      try edit(project, key)
      { map in
         let cells = map.array_or_new(CELLS)

         for (n, cell) in area.cells.enumerated()
         {
            let at = cell.y * across + cell.x

            guard (0..<across).contains(cell.x), (0..<cells.count).contains(at) else
            {
               throw DocumentError("cell \(cell.x),\(cell.y) is outside the map (\(across) x \(cells.count / across))")
            }

            let tile = ((entry & ScreenEntry.TILE_MASK) + n * step) & ScreenEntry.TILE_MASK
            cells.items[at] = .int(is_affine ? (entry + n * step) & ScreenEntry.MAX_AFFINE
                                             : entry & ~ScreenEntry.TILE_MASK | tile)
         }
      }
   }

   /// Sets a map's stored rows; new ones show the first tile.
   static func set_rows(_ project: AssetProject, _ key: String, _ rows: Int) throws
   {
      let wanted = rows * columns(try painted(project, key))

      try edit(project, key)
      { map in
         let cells = map.array(CELLS)?.items ?? []
         let kept = cells.prefix(max(0, wanted))
         map[CELLS] = .array(JsonArray(kept + Array(repeating: 0, count: max(0, wanted - cells.count))))
      }
   }
}
