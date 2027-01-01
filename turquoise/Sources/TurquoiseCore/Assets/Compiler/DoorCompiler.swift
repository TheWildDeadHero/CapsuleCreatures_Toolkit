/// Compiles door animations.
enum DoorCompiler
{
   /// How a door's frames show.
   enum Show
   {
      static let TILES = "tiles"
      static let OVERRIDE = "override"
      static let ALL = [TILES, OVERRIDE]
   }

   /// The closed door in a manifest, the last tiles of the tile area, and closing as opening backwards.
   static let CLOSED = "closed"
   static let AT_END = "end"
   static let REVERSED = "reverse"

   /// Tiles of a map's tile area.
   static let MAP_TILES = 1024

   /// Most metatiles across or down.
   static let MAX_CELLS = 4

   /// Most tile layers.
   static let MAX_LAYERS = 4

   /// Map entries of a layer of a metatile.
   static let CELL_ENTRIES = 4
   static let MAX_ENTRY = 0xFFFF
   static let MAX_BANK = 15
   static let BANK_SHIFT = 12

   /// Map entry bits of an entry's "flip".
   static let FLIPS: [(word: String, bits: Int)] = [("", 0), ("h", Tile.FLIP_H), ("v", Tile.FLIP_V),
                                                    ("hv", Tile.FLIP_H | Tile.FLIP_V)]

   /// The sounds a door has.
   static let SOUNDS = ["open", "close"]

   /// The keys only a tiles door has.
   static let TILES_KEYS = ["sheet", "frame_tiles", "load_at", "entries"]

   private static let SHEET_KEYS: Set = ["image", "indexed", "size", "shapes"]
   private static let ENTRY_KEYS: Set = ["tile", "palette", "flip"]
   private static let PAIR = 2

   /// The map tiles a tiles door's frame loads into.
   typealias Loaded = (at: Int, count: Int)

   /// Compiles a door.
   static func compile(_ asset: JsonObject, _ source: AssetSource, _ where_: String) throws -> CompiledDoor
   {
      let cells = asset.get("cells", missing: [1, 1])

      guard let sides = AssetValues.numbers(cells, 1...MAX_CELLS, count: PAIR) else
      {
         throw ManifestError("\(where_): cells is [width, height], 1-\(MAX_CELLS) metatiles each")
      }

      guard let show = asset.get("show", missing: .string(Show.TILES)).text, Show.ALL.contains(show) else
      {
         throw ManifestError("\(where_): show is tiles or override")
      }

      guard let layers = AssetValues.strict(asset.get("layers", missing: 1), 1...MAX_LAYERS) else
      {
         throw ManifestError("\(where_): layers is 1-\(MAX_LAYERS)")
      }

      let (w, h) = (sides[0], sides[1])
      let look = try show == Show.TILES ? tiles_look(asset, source, w * h, layers, where_)
                                        : override_look(asset, w * h, layers, where_)
      let open = try steps(asset["open"], look.frames, "\(where_) open")
      let is_reversed = asset.get("close", missing: .string(REVERSED)).text == REVERSED
      let close = try is_reversed ? open.reversed() : steps(asset["close"], look.frames, "\(where_) close")
      let sounds = try sounds(asset.get("sounds", missing: [:]), where_)

      guard let exit = asset.get("exit", missing: .string(GridCompiler.DIRECTIONS[0])).text
         .flatMap({ GridCompiler.DIRECTIONS.firstIndex(of: $0) }) else
      {
         throw ManifestError("\(where_): exit is one of \(GridCompiler.DIRECTIONS.joined(separator: ", "))")
      }

      return CompiledDoor(w: w, h: h, layers: layers, is_override: show == Show.OVERRIDE, look: look, open: open,
                          close: close, sounds: sounds, exit: exit)
   }

   private static func sounds(_ value: Json, _ where_: String) throws -> [CompiledDoor.Sound]
   {
      guard let sounds = value.object else
      {
         throw ManifestError("\(where_): sounds is {\"open\", \"close\"}")
      }

      try Manifests.check_keys(value, Set(SOUNDS), "\(where_) sounds")

      return try SOUNDS.map { kind in
         let name = sounds[kind]
         return CompiledDoor.Sound(key: try name.is_null ? 0 : AssetValues.key(name, "\(where_) sounds \(kind)"),
                                   name: name.text)
      }
   }

   // -- the sheet ----------------------------------------------------------------------------------------------------

   /// The picture of a door's sheet: a palette PNG, or shapes.
   static func sheet(_ value: Json, _ source: AssetSource, _ where_: String) throws -> IndexedImage
   {
      guard let sheet = value.object else
      {
         throw ManifestError("\(where_): sheet is an indexed image or shapes")
      }

      try Manifests.check_keys(value, SHEET_KEYS, where_)
      return try sheet.has("image") ? sheet_image(sheet, source, where_) : sheet_drawing(sheet, where_)
   }

   private static func sheet_image(_ sheet: JsonObject, _ source: AssetSource,
                                   _ where_: String) throws -> IndexedImage
   {
      guard sheet["indexed"].flag == true, !sheet.has("shapes"), !sheet.has("size") else
      {
         throw ManifestError("\(where_): an image sheet is indexed (\"indexed\": true) and has no size or shapes")
      }

      let picture = try source.indices(sheet["image"], where_)

      guard picture.w % Tile.SIZE == 0, picture.h % Tile.SIZE == 0, picture.has_16_colors else
      {
         throw ManifestError("\(where_): \(sheet["image"].words) must be multiples of 8 pixels with palette " +
                             "indices 0-15")
      }

      return picture
   }

   private static func sheet_drawing(_ sheet: JsonObject, _ where_: String) throws -> IndexedImage
   {
      let size = sheet.array("size")?.items.compactMap { AssetValues.loose($0, 1...Int(Int32.max)) } ?? []

      guard sheet.array("size")?.count == PAIR, size.count == PAIR, size.allSatisfy({ $0 % Tile.SIZE == 0 }) else
      {
         throw ManifestError("\(where_): a shapes sheet needs \"size\": [w, h], multiples of 8 pixels")
      }

      return try AssetValues.draw(size[0], size[1], AssetValues.list(sheet, "shapes", where_),
                                  color_count: Quantizer.MAX_COLORS, where_)
   }

   // -- what the frames show -----------------------------------------------------------------------------------------

   private static func tiles_look(_ asset: JsonObject, _ source: AssetSource, _ cells: Int, _ layers: Int,
                                  _ where_: String) throws -> CompiledDoor.Look
   {
      guard !asset.has("frames") else
      {
         throw ManifestError("\(where_): a tiles door gives a sheet and entries (frames are an override door's)")
      }

      let tiles = try sheet(asset["sheet"], source, "\(where_) sheet").tiles

      guard let frame_tiles = AssetValues.strict(asset["frame_tiles"], 1...MAP_TILES) else
      {
         throw ManifestError("\(where_): frame_tiles is the tiles of one frame")
      }

      guard tiles.count % frame_tiles == 0, tiles.count / frame_tiles <= SpriteCompiler.MAX_BYTE else
      {
         throw ManifestError("\(where_): the sheet's \(tiles.count) tiles are not whole frames of \(frame_tiles)")
      }

      let last = MAP_TILES - frame_tiles
      let given = asset.get("load_at", missing: .string(AT_END))

      guard let load_at = given.text == AT_END ? last : AssetValues.strict(given, 0...last) else
      {
         throw ManifestError("\(where_): load_at is \"end\" or a map tile 0-\(last)")
      }

      let entries = try read_cells(asset["entries"], cells, layers, (load_at, frame_tiles), "\(where_) entries")
      return CompiledDoor.Look(tiles: tiles, frames: tiles.count / frame_tiles, frame_tiles: frame_tiles,
                               load_at: load_at, entries: entries)
   }

   private static func override_look(_ asset: JsonObject, _ cells: Int, _ layers: Int,
                                     _ where_: String) throws -> CompiledDoor.Look
   {
      if let extra = TILES_KEYS.first(where: asset.has)
      {
         throw ManifestError("\(where_): \(extra) is a tiles door's (an override door lists frames)")
      }

      guard let frames = asset.array("frames")?.items, (1...SpriteCompiler.MAX_BYTE).contains(frames.count) else
      {
         throw ManifestError("\(where_): frames lists 1-\(SpriteCompiler.MAX_BYTE) frames of the cells' map entries")
      }

      let entries = try frames.enumerated().flatMap { try read_cells($1, cells, layers, nil, "\(where_) frame \($0)") }
      return CompiledDoor.Look(frames: frames.count, entries: entries)
   }

   /// The entries of a door's cells, top row first: each layer's four.
   private static func read_cells(_ value: Json, _ cells: Int, _ layers: Int, _ loaded: Loaded?,
                                  _ where_: String) throws -> [Int]
   {
      guard let listed = value.array?.items, listed.count == cells else
      {
         throw ManifestError("\(where_): needs \(cells) cells (top row first, left to right)")
      }

      var entries: [Int] = []

      for (c, cell) in listed.enumerated()
      {
         guard let cell = cell.array?.items, cell.count == layers else
         {
            throw ManifestError("\(where_) cell \(c): needs \(layers) layers of \(CELL_ENTRIES) entries")
         }

         for (k, layer) in cell.enumerated()
         {
            let at = "\(where_) cell \(c) layer \(k)"

            guard let layer = layer.array?.items, layer.count == CELL_ENTRIES else
            {
               throw ManifestError("\(at): needs \(CELL_ENTRIES) entries (top-left, top-right, bottom-left, " +
                                   "bottom-right)")
            }

            entries += try layer.map { try read_entry($0, loaded, at) }
         }
      }

      return entries
   }

   /// A map entry: a number, or in a tiles door one of the frame's tiles.
   private static func read_entry(_ value: Json, _ loaded: Loaded?, _ where_: String) throws -> Int
   {
      if value.integer != nil
      {
         guard let entry = AssetValues.strict(value, 0...MAX_ENTRY) else
         {
            throw ManifestError("\(where_): a map entry is 0-\(MAX_ENTRY)")
         }

         return entry
      }

      guard let loaded, let given = value.object else
      {
         throw ManifestError("\(where_): an entry is a map entry" +
                             (loaded == nil ? "" : " or {\"tile\", \"palette\", \"flip\"}"))
      }

      try Manifests.check_keys(value, ENTRY_KEYS, where_)

      guard let tile = AssetValues.strict(given["tile"], 0...loaded.count - 1) else
      {
         throw ManifestError("\(where_): tile is one of the frame's tiles, 0-\(loaded.count - 1)")
      }

      guard let bank = AssetValues.strict(given.get("palette", missing: 0), 0...MAX_BANK) else
      {
         throw ManifestError("\(where_): palette is a map palette bank 0-\(MAX_BANK)")
      }

      let word = given.get("flip", missing: "").text

      guard let flips = FLIPS.first(where: { $0.word == word })?.bits else
      {
         throw ManifestError("\(where_): flip is h, v or hv")
      }

      return (loaded.at + tile) | flips | bank << BANK_SHIFT
   }

   private static func steps(_ value: Json, _ frames: Int, _ where_: String) throws -> [DoorStep]
   {
      let most = SpriteCompiler.MAX_BYTE

      guard let listed = value.array?.items, (1...most).contains(listed.count) else
      {
         throw ManifestError("\(where_): needs 1-\(most) steps [frame or \"closed\", ticks]")
      }

      return try listed.enumerated().map { i, step in
         guard let step = step.array?.items, step.count == PAIR else
         {
            throw ManifestError("\(where_) step \(i): a step is [frame or \"closed\", ticks]")
         }

         let is_frame = step[0].integer.map { (0..<frames).contains($0) } == true

         guard let frame = step[0].text == CLOSED ? DoorStep.CLOSED : is_frame ? step[0].integer : nil else
         {
            throw ManifestError("\(where_) step \(i): frame is 0-\(frames - 1) or \"closed\"")
         }

         guard let ticks = AssetValues.strict(step[1], 1...most) else
         {
            throw ManifestError("\(where_) step \(i): ticks is 1-\(most) display frames")
         }

         return DoorStep(frame: frame, ticks: ticks)
      }
   }
}
