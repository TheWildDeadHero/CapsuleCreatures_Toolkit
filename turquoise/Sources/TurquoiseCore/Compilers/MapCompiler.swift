/// Compiles a map manifest (capsule.map/2) against its tilesets: tiles without repeats, palette banks, chunks and the
/// border. It refuses what the engine's map compiler refuses.
public struct MapCompiler
{
   private static let CHUNK_POSITIONS = -2048...2047

   /// Chunk positions the rectangle around a map's chunks may hold (64 x 64).
   private static let MAX_CHUNK_POSITIONS = 4096

   private static let MAX_VIEW_CELLS = 127
   private static let VIEW_SIDES = 4
   private static let MAX_OVERRIDE_SETS = 32
   private static let MAX_ENTRY = 0xFFFF

   /// Coordinates and script values are 16 bits with a sign.
   private static let MIN_WORD = Int(Int16.min)
   private static let MAX_WORD = Int(Int16.max)

   /// Map flag: running is off.
   private static let NO_RUN = 1

   /// Map flag: an escape point.
   private static let ESCAPE_POINT = 2

   private static let MAP_KEYS: Set =
      ["schema", "id", "tilesets", "layers", "metatiles", "behaviors", "chunks", "border", "backdrop", "encounters",
       "area", "events", "objects", "location", "can_run", "darkness", "tags", "kind", "escape_point", "object_view",
       "stacked_objects", "unpainted_events", "override_sets"]

   /// Map keys only a world's worlds tree reads: it resolves them before the map compiler, which refuses them.
   private static let TREE_ONLY_MAP_KEYS = ["flight_menu", "rule_modules", "transition", "fade_rules"]

   private static let LAYER_KEYS: Set = ["bg", "priority", "content", "purpose"]
   private static let CHUNK_KEYS: Set = ["at", "cells", "layers"]
   private static let BORDER_KEYS: Set = ["size", "layers", "phase"]
   private static let OVERRIDE_SET_KEYS: Set = ["name", "persist", "cells"]
   private static let PERSIST_KEYS: Set = ["flag", "var", "value"]
   private static let OVERRIDE_CELL_KEYS: Set = ["cell", "layer", "metatile", "entries"]

   /// Layer purposes in the order the engine's message lists them.
   private static let PURPOSE_LIST =
      "unused, terrain, geometry, canopy, infrastructure, backdrop, environment_effect"

   private let place_name: String
   private let map: JsonObject
   private let tilesets: [String: Tileset]
   private let rules: WorldRules

   /// What the compile fills in.
   private let result: CompiledMap

   private var metatiles: [(tileset: Tileset, metatile: Metatile)] = []
   private var behaviors: [Int] = []
   private var banks = OrderedMap<String, Int>()

   /// Compiles a map.
   /// - Parameters:
   ///   - name: Its name in the world.
   ///   - source: The manifest.
   ///   - tilesets: The compiled tilesets it may use, by name.
   ///   - rules: What the world says about its maps.
   public static func compile(_ name: String, _ source: JsonObject, _ tilesets: [String: Tileset],
                              _ rules: WorldRules) throws -> CompiledMap
   {
      var compiler = try MapCompiler(name, source, tilesets, rules)
      try compiler.run()
      return compiler.result
   }

   private init(_ name: String, _ source: JsonObject, _ tilesets: [String: Tileset], _ rules: WorldRules) throws
   {
      place_name = "map \(JsonText.repr(name))"
      map = Manifests.map_without_extensions(Manifests.strip(source))
      self.tilesets = tilesets
      self.rules = rules
      result = CompiledMap(name: name, key: try Manifests.asset_key("map", name, place_name))

      for key in MapCompiler.TREE_ONLY_MAP_KEYS where map[key] != nil
      {
         throw ManifestError("\(place_name): \(key) needs the world's worlds tree")
      }

      try Manifests.check_keys(.object(map), MapCompiler.MAP_KEYS, place_name)
   }

   private mutating func run() throws
   {
      guard map.text("schema") == MapFormat.MAP_SCHEMA else
      {
         throw ManifestError("\(place_name): schema must be '\(MapFormat.MAP_SCHEMA)'")
      }

      let uses = try read_tilesets()
      try read_layers()
      try read_dictionary(uses)
      try read_behaviors()

      let is_fixed = (uses ?? []).contains { tilesets[$0]?.place != nil }
         || metatiles.contains { $0.tileset.place != nil }

      if is_fixed
      {
         try load_fixed(uses)
         try check_animations()
      }
      else
      {
         try pack_tiles()
      }

      guard result.tiles.count <= MapFormat.MAX_TILES else
      {
         throw ManifestError("\(place_name): \(result.tiles.count) unique tiles; the map's VRAM holds " +
                             "\(MapFormat.MAX_TILES)")
      }

      try read_chunks()
      try read_border()
      result.backdrop = try Color5(manifest: map.get("backdrop", missing: .string(MapFormat.DEFAULT_BACKDROP)),
                                   "\(place_name) backdrop")
      let can_run = try read_flag("can_run", missing: true)
      result.darkness = try Manifests.integer(map.get("darkness", missing: 0), 0, rules.darkest,
                                              "\(place_name) darkness")
      try read_tags()
      let is_escape_point = try read_flag("escape_point", missing: false)
      result.flags = (can_run ? 0 : MapCompiler.NO_RUN) | (is_escape_point ? MapCompiler.ESCAPE_POINT : 0)
      try check_kind()
      try read_object_view()
      try read_override_sets()
   }

   // -- what the map uses --------------------------------------------------------------------------------------------

   private func read_tilesets() throws -> [String]?
   {
      if map["tilesets"].is_null
      {
         return nil
      }

      guard let listed = map.array("tilesets"), listed.texts.distinct().count == listed.count else
      {
         throw ManifestError("\(place_name): tilesets lists tileset names, each once")
      }

      if let unknown = listed.texts.first(where: { tilesets[$0] == nil })
      {
         throw ManifestError("\(place_name): tilesets: unknown tileset \(JsonText.repr(unknown))")
      }

      return listed.texts
   }

   private func read_layers() throws
   {
      guard let listed = map.get("layers", missing: []).array, listed.count <= MapFormat.MAX_LAYERS else
      {
         throw ManifestError("\(place_name): layers lists up to \(MapFormat.MAX_LAYERS) tile layers")
      }

      for (i, value) in listed.items.enumerated()
      {
         let at = "\(place_name) layer \(i)"
         let layer = try Manifests.check_keys(value, MapCompiler.LAYER_KEYS, at)
         let bg = try Manifests.integer(layer["bg"], 0, MapFormat.MAX_BG, "\(at) bg")

         if result.layers.contains(where: { $0.bg == bg })
         {
            throw ManifestError("\(at): BG\(bg) already holds another layer")
         }

         let content = MapFormat.LAYER_CONTENT

         guard layer.get("content", missing: .string(content)).text == content else
         {
            throw ManifestError("\(at): content must be one of \(content) (other kinds come later)")
         }

         let purpose = layer.get("purpose", missing: .string(MapFormat.DEFAULT_PURPOSE)).text

         guard let purpose, MapFormat.PURPOSES.contains(purpose) else
         {
            throw ManifestError("\(at): purpose must be one of \(MapCompiler.PURPOSE_LIST)")
         }

         let priority = try Manifests.integer(layer.get("priority", missing: .int(bg)), 0, MapFormat.MAX_PRIORITY,
                                              "\(at) priority")
         result.layers.append((bg, priority))
      }
   }

   private mutating func read_dictionary(_ uses: [String]?) throws
   {
      var given = map.get("metatiles", missing: [])

      if given.text == MapFormat.ALL_METATILES
      {
         guard let uses else
         {
            throw ManifestError("\(place_name): metatiles \"all\" needs the map's tilesets")
         }

         given = .strings(uses.flatMap { use in tilesets[use]!.metatiles.keys.map { "\(use)/\($0)" } })
      }

      guard let listed = given.array, listed.count <= MapFormat.MAX_METATILES else
      {
         throw ManifestError("\(place_name): metatiles needs up to \(MapFormat.MAX_METATILES) \"tileset/metatile\" " +
                             "names")
      }

      for (i, value) in listed.items.enumerated()
      {
         let at = "\(place_name) metatiles \(i)"
         let parts = (value.text ?? "").split(separator: "/", omittingEmptySubsequences: false).map(String.init)

         guard let full = value.text, parts.count == 2 else
         {
            throw ManifestError("\(at): expected \"tileset/metatile\", got \(JsonText.repr(value))")
         }

         let from = parts[0]

         guard let tileset = tilesets[from] else
         {
            throw ManifestError("\(at): unknown tileset \(JsonText.repr(from))")
         }

         if let uses, !uses.contains(from)
         {
            let offered = uses.isEmpty ? "none" : uses.joined(separator: ", ")
            throw ManifestError("\(at): \(JsonText.repr(full)) is from tileset \(JsonText.repr(from)), which the " +
                                "map's tilesets (\(offered)) leave out")
         }

         guard let metatile = tileset.metatiles[parts[1]] else
         {
            throw ManifestError("\(at): tileset \(JsonText.repr(from)) has no metatile \(JsonText.repr(parts[1]))")
         }

         result.dictionary.append(full)
         metatiles.append((tileset, metatile))
      }
   }

   private mutating func read_behaviors() throws
   {
      let given = map.get("behaviors", missing: .strings([rules.behaviors[0]])).array

      guard let given, (1...MapFormat.MAX_BEHAVIORS).contains(given.count) else
      {
         throw ManifestError("\(place_name): behaviors lists 1-\(MapFormat.MAX_BEHAVIORS) world behavior names")
      }

      behaviors = try given.items.enumerated().map { i, value in
         guard let name = value.text, let index = rules.behaviors.firstIndex(of: name) else
         {
            throw ManifestError("\(place_name) behaviors \(i): unknown behavior \(JsonText.repr(value)) (the " +
                                "world's: \(rules.behaviors.joined(separator: ", ")))")
         }

         return index
      }
   }

   // -- tiles and palettes -------------------------------------------------------------------------------------------

   /// A tile of a sheet that an animation replaces.
   private struct AnimatedTile: Hashable
   {
      let tileset: String
      let sheet: String
      let index: Int
   }

   /// Gives every tile the map's metatiles draw a place in VRAM, equal tiles (also flipped ones) only once, and every
   /// palette a bank in order of first use.
   private mutating func pack_tiles() throws
   {
      var lookup: [Tile: (index: Int, flips: Int)] = [:]
      var animated: [AnimatedTile: Int] = [:]
      var tiles: [Tile] = []

      func add(_ tile: Tile)
      {
         for (flips, turned) in tile.orientations where lookup[turned] == nil
         {
            lookup[turned] = (tiles.count, flips)
         }

         tiles.append(tile)
      }

      // Tile 0 is transparent.
      add(.BLANK)

      for name in metatiles.map(\.tileset.name).distinct()
      {
         let tileset = tilesets[name]!

         for animation in tileset.animations
         {
            var first: [Int] = []

            // Each target's tiles get places of their own: the animation overwrites them.
            for target in animation.targets
            {
               let sheet = tileset.sheets[target.sheet!]!
               first.append(tiles.count)

               for index in target.first..<target.first + animation.count
               {
                  animated[AnimatedTile(tileset: name, sheet: sheet.name, index: index)] = tiles.count
                  tiles.append(try sheet.tile(index, place_name))
               }

               _ = try bank(of: sheet)
            }

            result.animations.append(MapAnimation(name: "\(name)/\(animation.name)", source: animation, first: first))
         }
      }

      try check_animations()

      for (tileset, metatile) in metatiles
      {
         guard case .tiles(let refs) = metatile else
         {
            continue
         }

         result.metatiles.append(try refs.map { wanted in
            guard let wanted else
            {
               return 0
            }

            let sheet = tileset.sheets[wanted.sheet]!
            let bank = try bank(of: sheet) << CompiledMap.ENTRY_BANK_SHIFT
            let source = AnimatedTile(tileset: tileset.name, sheet: sheet.name, index: wanted.index)

            if let moving = animated[source]
            {
               return moving | wanted.flips | bank
            }

            let tile = try sheet.tile(wanted.index, place_name)

            if lookup[tile] == nil
            {
               add(tile)
            }

            // The stored tile may be a flipped copy: combining both flips gives the one to draw.
            let (index, flips) = lookup[tile]!
            return index | (flips ^ wanted.flips) | bank
         })
      }

      result.tiles = tiles
      result.palettes = banks.keys.map { group in
         tilesets.values.lazy.compactMap { $0.palettes[group] }.first ?? []
      }
   }

   private mutating func bank(of sheet: Sheet) throws -> Int
   {
      if let bank = banks[sheet.group]
      {
         return bank
      }

      let bank = banks.count
      banks[sheet.group] = bank

      guard banks.count <= MapFormat.MAX_PALETTES else
      {
         throw ManifestError("\(place_name): uses \(banks.count) palettes; a map has \(MapFormat.MAX_PALETTES) " +
                             "(fixed palettes for now; per-chunk palette streaming comes later)")
      }

      return bank
   }

   private func check_animations() throws
   {
      let count = result.animations.count

      guard count <= MapFormat.MAX_ANIMATIONS else
      {
         throw ManifestError("\(place_name): \(count) tile animations; at most \(MapFormat.MAX_ANIMATIONS)")
      }

      let more = result.animations.reduce(0) { $0 + $1.first.count - 1 }

      guard more <= TilesetCompiler.MAX_ANIMATION_TARGETS else
      {
         throw ManifestError("\(place_name): its animations have \(more) more targets; at most " +
                             "\(TilesetCompiler.MAX_ANIMATION_TARGETS)")
      }
   }

   /// Loads each fixed tileset at its place: no renumbering and no removal of equal tiles.
   private func load_fixed(_ uses: [String]?) throws
   {
      let loaded = (uses ?? []).compactMap { use in tilesets[use]!.place.map { (tilesets[use]!, $0) } }

      guard let uses, loaded.count == uses.count else
      {
         throw ManifestError("\(place_name): a map drawing from fixed tilesets lists its tilesets, all of them fixed")
      }

      var tile_owner = [String?](repeating: nil, count: loaded.map { $0.1.tile + $0.1.tiles }.max() ?? 0)
      var bank_owner = [String?](repeating: nil, count: loaded.map { $0.1.palette + $0.1.palettes }.max() ?? 0)
      result.tiles = Array(repeating: .BLANK, count: tile_owner.count)
      result.palettes = Array(repeating: Array(repeating: .BLACK, count: Quantizer.MAX_COLORS),
                              count: bank_owner.count)

      for (tileset, place) in loaded
      {
         try claim(&tile_owner, first: place.tile, count: place.tiles, tileset.name, "VRAM tile")
         try claim(&bank_owner, first: place.palette, count: place.palettes, tileset.name, "palette bank")
         let sheet = tileset.sheets[place.sheet]!

         for i in 0..<sheet.tile_count
         {
            result.tiles[place.tile + i] = try sheet.tile(i, place_name)
         }

         for (i, colors) in tileset.bank_colors.enumerated()
         {
            result.palettes[place.palette + i] = colors
         }

         result.animations += tileset.animations.map { animation in
            MapAnimation(name: "\(tileset.name)/\(animation.name)", source: animation,
                         first: animation.targets.map { place.tile + $0.first })
         }
      }

      result.metatiles = metatiles.compactMap { _, metatile in
         guard case .entries(let entries) = metatile else
         {
            return nil
         }

         return entries
      }
   }

   private func claim(_ owner: inout [String?], first: Int, count: Int, _ tileset: String, _ what: String) throws
   {
      for i in first..<first + count
      {
         if let other = owner[i]
         {
            throw ManifestError("\(place_name): tilesets \(JsonText.repr(other)) and \(JsonText.repr(tileset)) both " +
                                "place \(what) \(i)")
         }

         owner[i] = tileset
      }
   }

   // -- chunks and border --------------------------------------------------------------------------------------------

   private func read_chunks() throws
   {
      let listed = try Manifests.list(map, "chunks", "\(place_name): chunks must be a list")
      let layer_count = result.layers.count
      let positions = MapCompiler.CHUNK_POSITIONS
      let side = MapFormat.CHUNK
      var seen: [Cell: Int] = [:]
      var chunks: [CompiledChunk] = []

      for (i, value) in listed.items.enumerated()
      {
         let at = "\(place_name) chunk \(i)"
         let chunk = try Manifests.check_keys(value, MapCompiler.CHUNK_KEYS, at)

         guard let position = chunk.array("at"), position.count == 2 else
         {
            throw ManifestError("\(at): at must be [chunk x, chunk y]")
         }

         let pair = try position.items.map {
            try Manifests.integer($0, positions.lowerBound, positions.upperBound, at)
         }

         let cell = Cell(pair[0], pair[1])

         if let other = seen.updateValue(i, forKey: cell)
         {
            throw ManifestError("\(at): chunk \(cell.x),\(cell.y) appears twice (also chunk \(other))")
         }

         let cells = try grid_values(chunk["cells"], at, attribute,
                                     "\(at): cells must be \(side) rows of \(side) attribute cells or null")

         guard let grids = chunk.get("layers", missing: []).array, grids.count <= layer_count else
         {
            throw ManifestError("\(at): layers holds one grid per tile layer (\(layer_count))")
         }

         let layers = try (0..<layer_count).map { k in
            try tile_grid(k < grids.count ? grids[k] : .null, "\(at) layer \(k)")
         }

         chunks.append(CompiledChunk(at: cell, cells: cells, layers: layers))
      }

      if chunks.isEmpty
      {
         // A blank map is one unpainted chunk.
         let nothing = Array(repeating: CompiledMap.NO_METATILE, count: MapFormat.CHUNK_CELLS)
         chunks.append(CompiledChunk(at: Cell(0, 0),
                                     cells: Array(repeating: CompiledMap.UNPAINTED, count: MapFormat.CHUNK_CELLS),
                                     layers: Array(repeating: nothing, count: layer_count)))
      }

      let span = CellArea.around(chunks.map(\.at))!

      guard span.w * span.h <= MapCompiler.MAX_CHUNK_POSITIONS else
      {
         throw ManifestError("\(place_name): chunks span \(span.w)x\(span.h); at most " +
                             "\(MapCompiler.MAX_CHUNK_POSITIONS) chunk positions (64x64)")
      }

      result.chunks = chunks.sorted { ($0.at.y, $0.at.x) < ($1.at.y, $1.at.x) }
      result.grid = span
   }

   private func grid_values(_ value: Json, _ at: String, _ convert: (Json, String) throws -> Int,
                            _ message: String) throws -> [Int]
   {
      let side = MapFormat.CHUNK

      guard let rows = value.array, rows.count == side, rows.arrays.count == side,
            rows.arrays.allSatisfy({ $0.count == side }) else
      {
         throw ManifestError(message)
      }

      return try rows.arrays.enumerated().flatMap { y, row in
         try row.items.enumerated().map { x, entry in try convert(entry, "\(at) cell \(x),\(y)") }
      }
   }

   /// An attribute cell with the map's behavior number replaced by the world's.
   private func attribute(_ value: Json, _ at: String) throws -> Int
   {
      if value.is_null
      {
         return CompiledMap.UNPAINTED
      }

      let cell = try Manifests.integer(value, 0, AttributeCell.CELL_BITS, at)
      let behavior = AttributeCell.get(cell, .behavior)

      guard behavior < behaviors.count else
      {
         throw ManifestError("\(at): behavior index \(behavior) is past the map's behaviors (\(behaviors.count))")
      }

      return try AttributeCell.with(cell, .behavior, behaviors[behavior])
   }

   private func tile_grid(_ value: Json, _ at: String) throws -> [Int]
   {
      if value.is_null
      {
         return Array(repeating: CompiledMap.NO_METATILE, count: MapFormat.CHUNK_CELLS)
      }

      let note = result.dictionary.isEmpty ? " (the map has no metatiles)" : ""
      return try grid_values(value, at, { try metatile($0, $1 + note) },
                             "\(at): needs \(MapFormat.CHUNK) rows of \(MapFormat.CHUNK) dictionary indices or null")
   }

   private func metatile(_ value: Json, _ at: String) throws -> Int
   {
      return value.is_null ? CompiledMap.NO_METATILE
                           : try Manifests.integer(value, 0, result.dictionary.count - 1, at)
   }

   private func read_border() throws
   {
      let at = "\(place_name) border"
      let layer_count = result.layers.count
      let border = try Manifests.check_keys(map.get("border", missing: [:]), MapCompiler.BORDER_KEYS, at)
      let (w, h) = try read_pair(border, "size", missing: 1, at, lowest: 1,
                                 highest: (MapFormat.MAX_BORDER_SIZE, MapFormat.MAX_BORDER_SIZE))

      guard let listed = border.get("layers", missing: []).array, listed.count <= layer_count else
      {
         throw ManifestError("\(at): layers holds one pattern per tile layer (\(layer_count))")
      }

      result.border = try (0..<layer_count).map { k in
         let nothing = Json.array(JsonArray(repeating: .null, count: w * h))

         guard let pattern = (k < listed.count ? listed[k] : nothing).array, pattern.count == w * h else
         {
            throw ManifestError("\(at) layer \(k): needs \(w * h) dictionary indices or null")
         }

         return try pattern.items.map { try metatile($0, "\(at) layer \(k)") }
      }

      let (x, y) = try read_pair(border, "phase", missing: 0, at, lowest: 0, highest: (w - 1, h - 1))
      result.border_area = CellArea(x, y, w, h)
   }

   private func read_pair(_ from: JsonObject, _ key: String, missing: Int, _ at: String, lowest: Int,
                          highest: (Int, Int)) throws -> (Int, Int)
   {
      guard let values = from.get(key, missing: .integers([missing, missing])).array, values.count >= 2 else
      {
         throw ManifestError("\(at): \(key) must be two whole numbers")
      }

      return (try Manifests.integer(values[0], lowest, highest.0, at),
              try Manifests.integer(values[1], lowest, highest.1, at))
   }

   // -- the map's rules ----------------------------------------------------------------------------------------------

   private func read_flag(_ key: String, missing: Bool) throws -> Bool
   {
      guard let flag = map.get(key, missing: .bool(missing)).flag else
      {
         throw ManifestError("\(place_name): \(key) must be true or false")
      }

      return flag
   }

   private func read_tags() throws
   {
      let listed = map.get("tags", missing: []).array
      let positions = listed?.texts.distinct().compactMap(rules.tags.firstIndex) ?? []

      guard let listed, positions.count == listed.count else
      {
         let offered = rules.tags.isEmpty ? "none declared" : rules.tags.joined(separator: ", ")
         throw ManifestError("\(place_name): tags lists the world's map_tags (\(offered)), each once")
      }

      result.tags = positions.reduce(0) { $0 | 1 << $1 }
   }

   private func check_kind() throws
   {
      let kind = map["kind"]

      if !kind.is_null && !rules.kinds.contains(where: { $0 == kind.text })
      {
         let offered = rules.kinds.isEmpty ? "none declared" : rules.kinds.joined(separator: ", ")
         throw ManifestError("\(place_name): kind \(JsonText.repr(kind)) is not one of the world's map_kinds " +
                             "(\(offered))")
      }
   }

   private func read_object_view() throws
   {
      if map["object_view"].is_null
      {
         result.object_view = Array(repeating: 0, count: MapCompiler.VIEW_SIDES)
         return
      }

      guard let listed = map.array("object_view"), listed.count == MapCompiler.VIEW_SIDES else
      {
         throw ManifestError("\(place_name): object_view must be [left, right, up, down]")
      }

      result.object_view = try listed.items.map {
         try Manifests.integer($0, 0, MapCompiler.MAX_VIEW_CELLS, "\(place_name) object_view")
      }

      guard result.object_view.contains(where: { $0 > 0 }) else
      {
         throw ManifestError("\(place_name): object_view needs a cell on some side (leave it out to spawn every " +
                             "object)")
      }
   }

   // -- override sets ------------------------------------------------------------------------------------------------

   private func read_override_sets() throws
   {
      let chunk_positions = Set(result.chunks.map(\.at))

      guard let listed = map.get("override_sets", missing: []).array,
            listed.count <= MapCompiler.MAX_OVERRIDE_SETS else
      {
         throw ManifestError("\(place_name): override_sets lists up to \(MapCompiler.MAX_OVERRIDE_SETS) sets")
      }

      for (i, value) in listed.items.enumerated()
      {
         let at = "\(place_name) override set \(i)"
         let given = try Manifests.check_keys(value, MapCompiler.OVERRIDE_SET_KEYS, at)

         guard let name = given.text("name"), MapCompiler.is_identifier(name),
               !result.override_sets.contains(where: { $0.name == name }) else
         {
            throw ManifestError("\(at): needs a unique name (letters, digits, '_')")
         }

         let (persist, persist_name, number) = try read_persist(given, "\(at) persist")

         guard let cells = given.array("cells"), cells.count > 0 else
         {
            throw ManifestError("\(at): cells lists the cells it changes")
         }

         var changes: [OverrideCell] = []

         for (k, entry) in cells.items.enumerated()
         {
            let change = try read_override_cell(entry, chunk_positions, "\(at) cell \(k)")

            if changes.contains(where: { $0.cell == change.cell && $0.layer == change.layer })
            {
               throw ManifestError("\(at) cell \(k): the set changes \(change.cell.x),\(change.cell.y) layer " +
                                   "\(change.layer) twice")
            }

            changes.append(change)
         }

         result.override_sets.append(OverrideSet(name: name, persist: persist, persist_name: persist_name,
                                                 value: number, cells: changes))
      }
   }

   private static func is_identifier(_ text: String) -> Bool
   {
      guard let first = text.first, !first.isNumber else
      {
         return false
      }

      return text.allSatisfy { $0.isLetter || $0.isNumber || $0 == "_" }
   }

   private func read_persist(_ set: JsonObject, _ at: String) throws -> (String, String?, Int)
   {
      guard set.has("persist") else
      {
         return ("map", nil, 0)
      }

      let given = try Manifests.check_keys(set["persist"], MapCompiler.PERSIST_KEYS, at)
      let (is_flag, is_var) = (given.has("flag"), given.has("var"))

      if is_flag == is_var || given.has("value") != is_var
      {
         throw ManifestError("\(at): needs a flag, or a var and a value")
      }

      if is_flag
      {
         return ("flag", try Manifests.text(given, "flag", at), 0)
      }

      let value = try Manifests.integer(given["value"], MapCompiler.MIN_WORD, MapCompiler.MAX_WORD, "\(at) value")

      guard value != 0 else
      {
         throw ManifestError("\(at): the value must not be 0 (clearing the set writes 0)")
      }

      return ("var", try Manifests.text(given, "var", at), value)
   }

   private func read_override_cell(_ value: Json, _ chunk_positions: Set<Cell>, _ at: String) throws -> OverrideCell
   {
      let given = try Manifests.check_keys(value, MapCompiler.OVERRIDE_CELL_KEYS, at)

      guard let position = given.array("cell"), position.count == 2 else
      {
         throw ManifestError("\(at): cell must be [x, y]")
      }

      let pair = try position.items.map {
         try Manifests.integer($0, MapCompiler.MIN_WORD, MapCompiler.MAX_WORD, at)
      }

      let cell = Cell(pair[0], pair[1])

      guard chunk_positions.contains(MapCells.chunk_of(cell)) else
      {
         throw ManifestError("\(at): \(cell.x),\(cell.y) is outside the map's chunks")
      }

      let count = result.layers.count
      let note = count > 0 ? "(the map has \(count) layers)" : "(the map has no layers)"
      let layer = try Manifests.integer(given.get("layer", missing: count > 0 ? 0 : nil), 0, count - 1,
                                        "\(at) layer \(note)")

      if given.has("metatile") == given.has("entries")
      {
         throw ManifestError("\(at): needs a metatile (or null) or four entries")
      }

      if given.has("entries")
      {
         guard let entries = given.array("entries"), entries.count == MapFormat.METATILE_TILES else
         {
            throw ManifestError("\(at): entries are \(MapFormat.METATILE_TILES) map entries")
         }

         let shown = try entries.items.map {
            try Manifests.integer($0, 0, MapCompiler.MAX_ENTRY, "\(at) entries")
         }

         return OverrideCell(cell: cell, layer: layer, entries: shown, metatile: 0)
      }

      let wanted = given["metatile"]

      if wanted.is_null
      {
         return OverrideCell(cell: cell, layer: layer, entries: nil, metatile: CompiledMap.NO_METATILE)
      }

      guard let name = wanted.text, let index = result.dictionary.firstIndex(of: name) else
      {
         throw ManifestError("\(at): metatile \(JsonText.repr(wanted)) is not in the map's metatiles")
      }

      return OverrideCell(cell: cell, layer: layer, entries: nil, metatile: index)
   }
}
