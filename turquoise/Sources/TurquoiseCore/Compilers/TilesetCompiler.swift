import Foundation

/// Compiles a tileset manifest (capsule.tileset/2): draws its sheets, resolves its metatiles and tile animations, and
/// refuses what the engine's map compiler refuses.
public struct TilesetCompiler
{
   /// Targets of an animation besides its first one, and of a whole map.
   static let MAX_ANIMATION_TARGETS = 64

   private static let MAX_SHEET_SIZE = 1024
   static let MAX_ANIMATION_TILES = 32
   static let ANIMATION_FRAMES = 2...255
   static let DEFAULT_ANIMATION_PERIOD = 16
   static let MAX_ANIMATION_PERIOD = 255
   static let BANK_COLORS = 16
   static let MAX_PIXEL_4BPP = BANK_COLORS - 1
   static let MAX_ENTRY = 0xFFFF

   /// Animation flag: no frame is loaded at map entry.
   private static let FROM_SHEET = 1

   /// Animation flag: a map shift loads the map's own tiles again.
   static let RELOAD_ON_SHIFT = 2

   /// Animation flag: a map shift starts it over.
   static let RESTART_ON_SHIFT = 4

   private static let AUTO_PALETTE = "auto"
   private static let SHARED_PALETTE_MARK = "@"

   /// What a map shift does to an animation, as flag bits.
   static let ON_SHIFT = [(word: "keep", bits: 0), (word: "reload", bits: RELOAD_ON_SHIFT),
                                  (word: "restart", bits: RELOAD_ON_SHIFT | RESTART_ON_SHIFT)]

   private static let TILESET_KEYS: Set = ["schema", "id", "sheets", "metatiles", "animations", "place", "palettes"]
   private static let PLACE_KEYS: Set = ["sheet", "tile", "tiles", "palette", "palettes"]
   private static let SHEET_KEYS: Set = ["name", "palette", "image", "size", "shapes", "transparent", "indexed"]
   private static let FIXED_SHEET_KEYS: Set = ["name", "image", "indexed"]
   private static let METATILE_KEYS: Set = ["name", "tiles"]
   private static let FIXED_METATILE_KEYS: Set = ["name", "entries"]
   static let TARGET_KEYS: Set = ["tiles", "offset", "phase"]
   static let FIXED_TARGET_KEYS: Set = ["at", "offset", "phase"]

   /// Keys of an animation besides the one naming its tiles.
   static let ANIMATION_KEYS: Set = ["name", "count", "frames", "period", "phase", "from_sheet", "on_shift",
                                             "targets"]

   private let tileset: Tileset
   private let manifest: JsonObject
   private let folder: String
   private let images: [String: PixelImage]

   /// The tileset, for messages.
   private let place_name: String

   /// Compiles a tileset.
   /// - Parameters:
   ///   - name: Its name in the world.
   ///   - path: Its manifest file (image paths are relative to it).
   ///   - source: The manifest.
   ///   - images: Imported images no file holds yet, by the path the manifest gives them.
   public static func compile(_ name: String, path: String, _ source: JsonObject,
                              images: [String: PixelImage] = [:]) throws -> Tileset
   {
      return try TilesetCompiler(name, path, source, images).run()
   }

   private init(_ name: String, _ path: String, _ source: JsonObject, _ images: [String: PixelImage]) throws
   {
      self.images = images
      place_name = "tileset \(JsonText.repr(name))"
      tileset = Tileset(name: name)
      manifest = Manifests.strip(source)
      folder = Files.folder(of: path)
      try Manifests.check_keys(.object(manifest), TilesetCompiler.TILESET_KEYS, place_name)
   }

   private func run() throws -> Tileset
   {
      guard manifest.text("schema") == MapFormat.TILESET_SCHEMA else
      {
         throw ManifestError("\(place_name): schema must be '\(MapFormat.TILESET_SCHEMA)'")
      }

      if manifest.has("place")
      {
         try compile_place()
         try compile_fixed_metatiles()
      }
      else if manifest.has("palettes")
      {
         throw ManifestError("\(place_name): palettes belong to a fixed tileset (one with \"place\")")
      }
      else
      {
         try compile_sheets()
         try compile_metatiles()
      }

      try compile_animations()
      return tileset
   }

   /// One of the manifest's lists, each entry with its place for messages.
   private func listed(_ key: String, _ what: String) throws -> [(place: String, value: Json)]
   {
      let list = try Manifests.list(manifest, key, "\(place_name): \(key) must be a list")
      return list.items.enumerated().map { ("\(place_name) \(what) \($0)", $1) }
   }

   // -- sheets -------------------------------------------------------------------------------------------------------

   private func compile_sheets() throws
   {
      var specs = OrderedMap<String, JsonObject>()

      for (at, value) in try listed("sheets", "sheet")
      {
         let spec = try Manifests.check_keys(value, TilesetCompiler.SHEET_KEYS, at)

         guard let name = spec.text("name"), !name.isEmpty, !name.contains(":"), !name.contains("/") else
         {
            throw ManifestError("\(at): needs a name without ':' or '/'")
         }

         guard !specs.contains(name) else
         {
            throw ManifestError("\(at): duplicate sheet \(JsonText.repr(name))")
         }

         specs[name] = spec
      }

      func place(_ sheet: String) -> String { "\(place_name) sheet \(JsonText.repr(sheet))" }

      var owner: [String: String] = [:]
      var loaded: [String: PixelImage] = [:]
      var color_count: [String: Int] = [:]

      for name in specs.keys
      {
         owner[name] = try palette_owner(specs, name, place(name))
      }

      for (name, spec) in specs.entries
      {
         loaded[name] = try load_sheet(spec, place(name))
      }

      for name in specs.keys.map({ owner[$0]! }).distinct()
      {
         let members = specs.keys.filter { owner[$0] == name }
         let colors = try sheet_palette(specs[name]!, members.map { loaded[$0] }, place(name))
         let unused = Array(repeating: Color5.BLACK, count: Quantizer.MAX_COLORS - colors.count)
         color_count[name] = colors.count
         tileset.palettes[group(of: name)] = colors + unused
      }

      for (name, spec) in specs.entries
      {
         let used = owner[name]!
         let count = color_count[used]!
         let drawn: IndexedImage

         if let image = loaded[name]
         {
            drawn = Quantizer.index_image(image, Array(tileset.palettes[group(of: used)]!.prefix(count)))
         }
         else
         {
            drawn = try draw_shapes(spec, palette_owner: specs[used]!, color_count: count, place(name))
         }

         tileset.sheets[name] = Sheet(name: name, group: group(of: used), image: drawn)
      }

      if let (name, _) = specs.entries.first(where: { _, spec in spec.has("indexed") })
      {
         throw ManifestError("\(place(name)): indexed sheets belong to a fixed tileset (\"place\")")
      }
   }

   private func group(of sheet: String) -> String { "\(tileset.name)/\(sheet)" }

   /// The sheet whose palette a sheet uses: its own, or the one "@other" names.
   private func palette_owner(_ specs: OrderedMap<String, JsonObject>, _ name: String, _ at: String) throws -> String
   {
      func shared(_ spec: JsonObject?) -> String?
      {
         guard let palette = spec?.text("palette"), palette.hasPrefix(TilesetCompiler.SHARED_PALETTE_MARK) else
         {
            return nil
         }

         return String(palette.dropFirst())
      }

      guard let target = shared(specs[name]) else
      {
         return name
      }

      guard let other = specs[target], shared(other) == nil else
      {
         throw ManifestError("\(at): '@\(target)' must name a sheet with its own palette")
      }

      return target
   }

   /// The image of an image sheet, or nil for a shape sheet.
   private func load_sheet(_ spec: JsonObject, _ at: String) throws -> PixelImage?
   {
      let transparent = spec["transparent"]

      guard spec.has("image") else
      {
         guard transparent.is_null else
         {
            throw ManifestError("\(at): only image sheets take a transparent color (shape sheets use entry 0)")
         }

         return nil
      }

      if spec.has("shapes") || spec.has("size")
      {
         throw ManifestError("\(at): an image sheet has no size or shapes")
      }

      guard let path = spec.text("image"), !Manifests.is_absolute(path) else
      {
         throw ManifestError("\(at): image paths are relative to the tileset")
      }

      let image = try images[path] ?? read(path, at, PngFile.read)
      try check_size(path, image.w, image.h, at)

      if transparent.is_null
      {
         return image
      }

      guard let key = Color8(manifest: transparent) else
      {
         throw ManifestError("\(at): transparent is a color like \"#ff00ff\", got \(JsonText.repr(transparent))")
      }

      return image.keyed_out(key)
   }

   private func read<Image>(_ path: String, _ at: String, _ reader: (String) throws -> Image) throws -> Image
   {
      let full = Files.join(folder, path)
      tileset.files.append(full)

      do
      {
         return try reader(full)
      }
      catch let error as ManifestError
      {
         throw ManifestError("\(at): \(error.message)")
      }
   }

   private func check_size(_ path: String, _ w: Int, _ h: Int, _ at: String) throws
   {
      if w % Tile.SIZE != 0 || h % Tile.SIZE != 0 || w == 0 || h == 0
      {
         throw ManifestError("\(at): \(path) is \(w)x\(h); sizes are multiples of \(Tile.SIZE)")
      }
   }

   /// The colors of a palette's owner. `images` holds the image of every sheet sharing it, nil for a shape sheet.
   private func sheet_palette(_ spec: JsonObject, _ images: [PixelImage?], _ at: String) throws -> [Color5]
   {
      if let word = spec.text("palette")
      {
         guard word == TilesetCompiler.AUTO_PALETTE else
         {
            throw ManifestError("\(at): unknown palette \(JsonText.repr(word))")
         }

         let present = images.compactMap { $0 }

         guard present.count == images.count else
         {
            throw ManifestError("\(at): palette 'auto' needs every sheet sharing it to be an image")
         }

         return Quantizer.make_palette(present)
      }

      let most = Quantizer.MAX_COLORS

      guard let colors = spec.array("palette"), (1...most).contains(colors.count) else
      {
         throw ManifestError("\(at): palette needs 1-\(most) colors (entries 1-\(most))")
      }

      return try colors.items.map { try Color5(manifest: $0, at) }
   }

   private func draw_shapes(_ spec: JsonObject, palette_owner: JsonObject, color_count: Int,
                            _ at: String) throws -> IndexedImage
   {
      guard let size = spec.array("size")?.items, size.count == 2 else
      {
         throw ManifestError("\(at): a shape sheet needs \"size\": [w, h] in pixels")
      }

      let sides = try size.map { try Manifests.integer($0, Tile.SIZE, TilesetCompiler.MAX_SHEET_SIZE, at) }

      guard sides.allSatisfy({ $0 % Tile.SIZE == 0 }) else
      {
         throw ManifestError("\(at): size must be multiples of \(Tile.SIZE)")
      }

      guard palette_owner.text("palette") != TilesetCompiler.AUTO_PALETTE else
      {
         throw ManifestError("\(at): shape sheets use palette indices, so they need an explicit palette")
      }

      var canvas = ShapeCanvas(w: sides[0], h: sides[1])
      let shapes = try Manifests.list(spec, "shapes", "\(at): shapes must be a list")

      for (i, shape) in shapes.items.enumerated()
      {
         try canvas.draw(shape, color_count: color_count, "\(at) shape \(i)")
      }

      return canvas.image
   }

   // -- metatiles ----------------------------------------------------------------------------------------------------

   private func compile_metatiles() throws
   {
      for (at, value) in try listed("metatiles", "metatile")
      {
         let given = try Manifests.check_keys(value, TilesetCompiler.METATILE_KEYS, at)

         guard let name = given.text("name"), !name.isEmpty, !name.contains("/") else
         {
            throw ManifestError("\(at): needs a name without '/'")
         }

         guard !tileset.metatiles.contains(name) else
         {
            throw ManifestError("\(at): duplicate metatile \(JsonText.repr(name))")
         }

         let transparent = JsonArray(repeating: .null, count: MapFormat.METATILE_TILES)

         guard let tiles = given.get("tiles", missing: .array(transparent)).array,
               tiles.count == MapFormat.METATILE_TILES else
         {
            throw ManifestError("\(at): tiles needs 4 tile references (top-left, top-right, bottom-left, " +
                                "bottom-right)")
         }

         tileset.metatiles[name] = .tiles(try tiles.items.map { try parse_ref($0, "\(at) tiles") })
      }
   }

   /// A "sheet:index" reference, with an optional h, v or hv ending (null: transparent).
   private func parse_ref(_ value: Json, _ at: String) throws -> TileRef?
   {
      if value.is_null
      {
         return nil
      }

      guard let text = value.text, let colon = text.firstIndex(of: ":") else
      {
         throw ManifestError("\(at): tile references look like 'sheet:12' or 'sheet:12hv', got " +
                             JsonText.repr(value))
      }

      let name = String(text[..<colon])
      var number = text[text.index(after: colon)...]
      var flips = 0

      while let last = number.last, last == "h" || last == "v"
      {
         flips |= last == "h" ? Tile.FLIP_H : Tile.FLIP_V
         number.removeLast()
      }

      guard let sheet = tileset.sheets[name] else
      {
         throw ManifestError("\(at): unknown sheet \(JsonText.repr(name)) in \(JsonText.repr(text))")
      }

      guard number.allSatisfy({ $0.isASCII && $0.isNumber }), let index = Int(number) else
      {
         throw ManifestError("\(at): bad tile number in \(JsonText.repr(text))")
      }

      _ = try sheet.tile(index, at)
      return TileRef(sheet: name, index: index, flips: flips)
   }

   // -- fixed tilesets -----------------------------------------------------------------------------------------------

   private func compile_place() throws
   {
      let at = "\(place_name) place"
      let place = try Manifests.check_keys(manifest["place"], TilesetCompiler.PLACE_KEYS, at)
      let tile = try Manifests.integer(place["tile"], 0, MapFormat.MAX_TILES - 1, "\(at) tile")
      let tiles = try Manifests.integer(place["tiles"], 1, MapFormat.MAX_TILES - tile, "\(at) tiles")
      let bank = try Manifests.integer(place["palette"], 0, MapFormat.MAX_PALETTES - 1, "\(at) palette")
      let banks = try Manifests.integer(place["palettes"], 0, MapFormat.MAX_PALETTES - bank, "\(at) palettes")
      try compile_fixed_sheets()

      guard let name = place.text("sheet"), let sheet = tileset.sheets[name] else
      {
         throw ManifestError("\(at): sheet must name one of the tileset's sheets")
      }

      guard sheet.tile_count <= tiles else
      {
         throw ManifestError("\(at): sheet \(JsonText.repr(name)) holds \(sheet.tile_count) tiles; the place owns " +
                             "\(tiles)")
      }

      tileset.place = FixedPlace(sheet: name, tile: tile, tiles: tiles, palette: bank, palettes: banks)

      guard let colors = manifest.get("palettes", missing: []).array, colors.count <= banks else
      {
         throw ManifestError("\(place_name): palettes lists up to \(banks) banks (the place's)")
      }

      for (i, value) in colors.items.enumerated()
      {
         guard let row = value.array, row.count == TilesetCompiler.BANK_COLORS else
         {
            throw ManifestError("\(place_name) palettes \(i): needs \(TilesetCompiler.BANK_COLORS) colors (entry 0 " +
                                "included)")
         }

         // Entry 0 is transparent: it is checked, not kept.
         let bank = try row.items.map { try Color5(manifest: $0, "\(place_name) palettes \(i)") }
         tileset.bank_colors.append(Array(bank.dropFirst()))
      }
   }

   private func compile_fixed_sheets() throws
   {
      for (at, value) in try listed("sheets", "sheet")
      {
         let spec = try Manifests.check_keys(value, TilesetCompiler.FIXED_SHEET_KEYS, at)

         guard let name = spec.text("name"), !name.isEmpty, !name.contains(":"), !name.contains("/"),
               tileset.sheets[name] == nil else
         {
            throw ManifestError("\(at): needs a unique name without ':' or '/'")
         }

         guard spec["indexed"].flag == true, let path = spec.text("image"), !Manifests.is_absolute(path) else
         {
            throw ManifestError("\(at): a fixed tileset's sheets are indexed images (\"indexed\": true, " +
                                "\"image\": a path relative to the tileset)")
         }

         let image = try read(path, at, PngFile.read_indices)
         try check_size(path, image.w, image.h, at)

         if let highest = image.indices.max(), highest > TilesetCompiler.MAX_PIXEL_4BPP
         {
            throw ManifestError("\(at): \(path) uses palette index \(highest); 4bpp tiles use " +
                                "0-\(TilesetCompiler.MAX_PIXEL_4BPP)")
         }

         tileset.sheets[name] = Sheet(name: name, group: group(of: "fixed"), image: image)
      }
   }

   private func compile_fixed_metatiles() throws
   {
      for (at, value) in try listed("metatiles", "metatile")
      {
         let given = try Manifests.check_keys(value, TilesetCompiler.FIXED_METATILE_KEYS, at)

         guard let name = given.text("name"), !name.isEmpty, !name.contains("/"),
               !tileset.metatiles.contains(name) else
         {
            throw ManifestError("\(at): needs a unique name without '/'")
         }

         guard let entries = given.array("entries"), entries.count == MapFormat.METATILE_TILES else
         {
            throw ManifestError("\(at): entries needs 4 tilemap entries (top-left, top-right, bottom-left, " +
                                "bottom-right)")
         }

         tileset.metatiles[name] = .entries(try entries.items.map {
            try Manifests.integer($0, 0, TilesetCompiler.MAX_ENTRY, "\(at) entries")
         })
      }
   }

   // -- animations ---------------------------------------------------------------------------------------------------

   /// Tiles an animation target replaces, for the overlap check.
   private struct Span
   {
      let target: AnimationTarget
      let count: Int
      let name: String
   }

   /// Key of an animation or target that names its tiles.
   private var tiles_key: String { tileset.place == nil ? "tiles" : "at" }

   private func compile_animations() throws
   {
      var spans: [Span] = []

      for (i, (at, value)) in try listed("animations", "animation").enumerated()
      {
         let given = try Manifests.check_keys(value, TilesetCompiler.ANIMATION_KEYS.union([tiles_key]), at)
         let count = try Manifests.integer(given.get("count", missing: 1), 1, TilesetCompiler.MAX_ANIMATION_TILES,
                                           "\(at) count")

         guard let frames = given.text("frames"), let sheet = tileset.sheets[frames] else
         {
            throw ManifestError("\(at): frames must name a sheet of this tileset")
         }

         try check_frame_count(tiles: sheet.tile_count, count: count, at)
         let frame_count = sheet.tile_count / count
         let period = try Manifests.integer(given.get("period", missing: .int(TilesetCompiler.DEFAULT_ANIMATION_PERIOD)),
                                            1, TilesetCompiler.MAX_ANIMATION_PERIOD, "\(at) period")
         var targets = try compile_targets(given, sheet, count: count, frame_count: frame_count, period: period, at)

         // Frames are stored from the first target's offset on, so its offset is 0 and the others' are relative.
         let turn = targets[0].offset

         for k in targets.indices
         {
            targets[k].offset = (targets[k].offset - turn + frame_count) % frame_count
         }

         let tiles = try (0..<frame_count).map { k in
            let first = (k + turn) % frame_count * count
            return try (first..<first + count).map { try sheet.tile($0, at) }
         }

         let name = try Manifests.text(given, "name", missing: "animation \(i)", at)
         spans += targets.enumerated().map { k, target in
            Span(target: target, count: count, name: "\(JsonText.repr(name)) target \(k)")
         }

         tileset.animations.append(TileAnimation(name: name, count: count, period: period,
                                                 flags: try animation_flags(given, at), frames: tiles,
                                                 targets: targets))
      }

      try check_overlap(spans)
   }

   private func check_frame_count(tiles: Int, count: Int, _ at: String) throws
   {
      let allowed = TilesetCompiler.ANIMATION_FRAMES
      let range = "\(allowed.lowerBound)-\(allowed.upperBound)"
      let in_range = allowed.contains(tiles / count)

      if tileset.place != nil && (!in_range || tiles % count != 0)
      {
         let frames = String(format: "%g", Double(tiles) / Double(count))
         throw ManifestError("\(at): frame sheet holds \(tiles) tiles, so \(frames) frames of \(count); needs a " +
                             "whole \(range)")
      }

      if !in_range
      {
         throw ManifestError("\(at): frame sheet holds \(tiles) tiles, so \(tiles / count) frames; needs \(range)")
      }
   }

   private func compile_targets(_ given: JsonObject, _ frames: Sheet, count: Int, frame_count: Int, period: Int,
                                _ at: String) throws -> [AnimationTarget]
   {
      if given["targets"].is_null
      {
         var target = try resolve_target(given[tiles_key], frames, count: count, at)
         target.phase = try phase(of: given, period: period, at)
         return [target]
      }

      if given.has(tiles_key)
      {
         throw ManifestError("\(at): an animation with targets names its tiles in them (no '\(tiles_key)')")
      }

      let most = TilesetCompiler.MAX_ANIMATION_TARGETS + 1

      guard let listed = given.array("targets"), (1...most).contains(listed.count) else
      {
         throw ManifestError("\(at): targets lists 1-\(most) targets")
      }

      let keys = tileset.place == nil ? TilesetCompiler.TARGET_KEYS : TilesetCompiler.FIXED_TARGET_KEYS

      return try listed.items.enumerated().map { k, value in
         let here = "\(at) target \(k)"
         let target = try Manifests.check_keys(value, keys, here)
         var resolved = try resolve_target(target[tiles_key], frames, count: count, here)
         resolved.offset = try Manifests.integer(target.get("offset", missing: 0), 0, frame_count - 1,
                                                 "\(here) offset (a frame index)")
         resolved.phase = try target.has("phase") ? phase(of: target, period: period, here)
                                                  : phase(of: given, period: period, at)
         return resolved
      }
   }

   private func resolve_target(_ value: Json, _ frames: Sheet, count: Int, _ at: String) throws -> AnimationTarget
   {
      if let place = tileset.place
      {
         let first = try Manifests.integer(value, 0, place.tiles - count,
                                           "\(at) at (the place owns \(place.tiles) tiles)")
         return AnimationTarget(sheet: nil, first: first)
      }

      guard let target = try parse_ref(value, "\(at) tiles"), target.flips == 0,
            let sheet = tileset.sheets[target.sheet] else
      {
         throw ManifestError("\(at): tiles must be an unflipped 'sheet:index'")
      }

      guard target.index + count <= sheet.tile_count else
      {
         throw ManifestError("\(at): \(count) tiles from \(value.text ?? "") run past the sheet (the frames' tiles " +
                             "must fit)")
      }

      guard frames.group == sheet.group else
      {
         let owner = sheet.group.dropFirst(tileset.name.count + 1)
         throw ManifestError("\(at): frame sheet \(JsonText.repr(frames.name)) must share the palette of " +
                             "\(JsonText.repr(sheet.name)) (\"palette\": \"@\(owner)\")")
      }

      return AnimationTarget(sheet: sheet.name, first: target.index)
   }

   private func phase(of given: JsonObject, period: Int, _ at: String) throws -> Int?
   {
      return given["phase"].is_null ? nil : try Manifests.integer(given["phase"], 0, period - 1, "\(at) phase")
   }

   private func animation_flags(_ given: JsonObject, _ at: String) throws -> Int
   {
      guard let from_sheet = given.get("from_sheet", missing: false).flag else
      {
         throw ManifestError("\(at): from_sheet must be true or false")
      }

      let word = given.get("on_shift", missing: "keep").text

      guard let shift = TilesetCompiler.ON_SHIFT.first(where: { $0.word == word }) else
      {
         let words = TilesetCompiler.ON_SHIFT.map(\.word).joined(separator: ", ")
         throw ManifestError("\(at): on_shift must be one of \(words)")
      }

      return shift.bits | (from_sheet ? TilesetCompiler.FROM_SHEET : 0)
   }

   /// Refuses two animation targets that replace the same tile.
   private func check_overlap(_ spans: [Span]) throws
   {
      let sorted = spans.enumerated().sorted { a, b in
         let (left, right) = (a.element.target, b.element.target)
         return (left.sheet ?? "", left.first, a.offset) < (right.sheet ?? "", right.first, b.offset)
      }.map(\.element)

      for (a, b) in zip(sorted, sorted.dropFirst())
      {
         if a.target.sheet == b.target.sheet && b.target.first < a.target.first + a.count
         {
            throw ManifestError("\(place_name): animation targets \(a.name) and \(b.name) both replace tile " +
                                "\(b.target.first)")
         }
      }
   }
}
