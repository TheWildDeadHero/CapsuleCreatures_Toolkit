/// Changes of a fixed tileset: one whose sheet, palette banks and metatiles are used as they are, at a place in video
/// memory of its own. Call them inside the document's `edit`.
enum FixedTilesetEdits
{
   static let BLACK = "#000000"

   /// The highest palette bank a map entry names.
   static let MAX_BANK = TilesetCompiler.MAX_ENTRY >> CompiledMap.ENTRY_BANK_SHIFT

   /// A map entry in its parts.
   struct Entry: Equatable
   {
      var tile = 0
      var flips = 0
      var bank = 0

      init(tile: Int, flips: Int = 0, bank: Int = 0)
      {
         self.tile = tile
         self.flips = flips
         self.bank = bank
      }

      init(_ number: Int)
      {
         tile = number & CompiledMap.ENTRY_TILE_MASK
         flips = number & (Tile.FLIP_H | Tile.FLIP_V)
         bank = number >> CompiledMap.ENTRY_BANK_SHIFT
      }

      func number() throws -> Int
      {
         try TilesetEdits.whole(.int(tile), 0...CompiledMap.ENTRY_TILE_MASK, "tile")
         try TilesetEdits.whole(.int(bank), 0...MAX_BANK, "bank")
         return tile | flips | bank << CompiledMap.ENTRY_BANK_SHIFT
      }
   }

   /// Where a fixed tileset loads, or nil for another one.
   static func place(_ data: JsonObject) -> JsonObject? { data.child("place") }

   /// Changes where the tileset loads. An empty tileset, or one of indexed sheets, becomes a fixed one.
   static func set_place(_ data: JsonObject, _ fields: [(String, Json)]) throws
   {
      if place(data) == nil
      {
         let is_plain = data.objects("sheets").contains { $0["indexed"].flag != true } ||
            data.objects("metatiles").contains { $0.has("tiles") }

         if is_plain
         {
            throw DocumentError("only an empty tileset (or one of indexed sheets) becomes a fixed one: its sheets " +
                                "are indexed images and its metatiles raw tilemap entries")
         }

         data["place"] = ["sheet": nil, "tile": 0, "tiles": 1, "palette": 0, "palettes": 1]
      }

      let place = data.child_or_new("place")
      fields.forEach { place[$0] = $1 }

      if !place["sheet"].is_null, !TilesetEdits.names(data, "sheets").contains(place.text("sheet"))
      {
         throw DocumentError("the tileset has no sheet \(JsonText.repr(place["sheet"]))")
      }

      let (tiles, banks) = (MapFormat.MAX_TILES, MapFormat.MAX_PALETTES)
      let tile = try TilesetEdits.whole(place["tile"], 0...tiles - 1, "tile (the first VRAM tile)")
      try TilesetEdits.whole(place["tiles"], 1...tiles - tile, "tiles (VRAM tiles it owns)")
      let bank = try TilesetEdits.whole(place["palette"], 0...banks - 1, "palette (the first palette bank)")
      let owned = try TilesetEdits.whole(place["palettes"], 0...banks - bank, "palettes (banks it owns)")
      let listed = data.array("palettes")?.count ?? 0

      if listed > owned
      {
         throw DocumentError("the tileset lists \(listed) banks; remove some before owning fewer")
      }
   }

   /// The colors of the banks the tileset lists.
   static func banks(_ data: JsonObject) -> [[String]] { data.array("palettes")?.arrays.map(\.texts) ?? [] }

   /// Changes a color. Banks up to its own are added when they are missing.
   static func set_color(_ data: JsonObject, bank: Int, entry: Int, _ color: String) throws
   {
      guard let place = place(data) else
      {
         throw DocumentError("only a fixed tileset (one with a placement) lists palette banks")
      }

      let count = TilesetCompiler.BANK_COLORS
      try TilesetEdits.whole(.int(bank), 0...max(0, (place.integer("palettes") ?? 0) - 1), "bank (the placement's " +
                                                                                           "banks)")
      try TilesetEdits.whole(.int(entry), 0...count - 1, "entry")

      guard Color8(manifest: .string(color)) != nil else
      {
         throw DocumentError("a color looks like #208020, not \(JsonText.repr(color))")
      }

      let banks = data.array_or_new("palettes")

      while banks.count <= bank
      {
         banks.append(.array(JsonArray(repeating: .string(BLACK), count: count)))
      }

      banks[bank].array?[entry] = .string(color.lowercased())
   }

   static func remove_last_bank(_ data: JsonObject) throws
   {
      guard let banks = data.array("palettes"), banks.count > 0 else
      {
         throw DocumentError("the tileset lists no banks")
      }

      banks.items.removeLast()

      if banks.count == 0
      {
         data.remove("palettes")
      }
   }

   /// Adds a metatile of four entries of the place's first tile.
   /// - Returns: its name.
   static func add_metatile(_ data: JsonObject, _ wanted: String) throws -> String
   {
      guard let place = place(data) else
      {
         throw DocumentError("raw entries belong to a fixed tileset (one with a placement)")
      }

      let entry = try Entry(tile: place.integer("tile") ?? 0, bank: place.integer("palette") ?? 0).number()
      let name = TilesetEdits.unique_name(TilesetEdits.names(data, "metatiles"), wanted)
      data.array_or_new("metatiles").append(["name": .string(name),
                                             "entries": .integers(Array(repeating: entry, count: TilesetEdits.SLOTS))])
      return name
   }

   static func set_entry(_ data: JsonObject, _ name: String, slot: Int, _ entry: Entry?) throws
   {
      guard let entries = try TilesetEdits.metatile(data, name).array("entries") else
      {
         throw DocumentError("metatile \(JsonText.repr(name)) has tile references, not raw entries")
      }

      entries[slot] = .int(try entry?.number() ?? 0)
   }

   /// The bank the metatiles draw a tile of the place in, or nil.
   static func bank(_ data: JsonObject, of_tile at: Int) -> Int?
   {
      let tile = (place(data)?.integer("tile") ?? 0) + at
      return data.objects("metatiles").flatMap { $0.array("entries")?.integers ?? [] }.map(Entry.init)
         .first { $0.tile == tile }?.bank
   }
}
