/// Changes of a tileset's tile animations. Call them inside the document's `edit`.
enum TileAnimationEdits
{
   private static let KEEP = "keep"
   private static let ALONE = "tiles"
   private static let PLACED = "at"

   /// The key that names an animation's first tile: a sheet's tile, or in a fixed tileset one of its place.
   static func tile_key(_ data: JsonObject) -> String { FixedTilesetEdits.place(data) == nil ? ALONE : PLACED }

   static func all(_ data: JsonObject) -> [JsonObject] { data.objects("animations") }

   private static func one(_ data: JsonObject, _ index: Int) throws -> JsonObject
   {
      let items = all(data)

      guard items.indices.contains(index) else
      {
         throw DocumentError("no animation \(index)")
      }

      return items[index]
   }

   private static func check(_ data: JsonObject, _ animation: JsonObject) throws
   {
      let keys = TilesetCompiler.ANIMATION_KEYS.union([tile_key(data)])
      let unknown = animation.keys.filter { !keys.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("an animation of this tileset has no \(unknown.joined(separator: ", ")) (keys: " +
                             "\(keys.sorted().joined(separator: ", ")))")
      }

      let period = try TilesetEdits.whole(period(of: animation), 1...TilesetCompiler.MAX_ANIMATION_PERIOD, "period")
      try TilesetEdits.whole(animation.get("count", missing: 1), 1...TilesetCompiler.MAX_ANIMATION_TILES, "count")

      if !animation["phase"].is_null
      {
         try TilesetEdits.whole(animation["phase"], 0...period - 1, "phase (frames into the period)")
      }

      if animation.has(PLACED)
      {
         try TilesetEdits.whole(animation[PLACED], 0...MapFormat.MAX_TILES - 1,
                                "at (first tile, counted from the placement's)")
      }

      guard animation.get("from_sheet", missing: false).flag != nil else
      {
         throw DocumentError("from_sheet is true or false")
      }

      let words = TilesetCompiler.ON_SHIFT.map(\.word)

      guard let word = animation.get("on_shift", missing: .string(KEEP)).text, words.contains(word) else
      {
         throw DocumentError("on_shift is one of \(words.joined(separator: ", "))")
      }

      if !animation["frames"].is_null, !TilesetEdits.names(data, "sheets").contains(animation.text("frames"))
      {
         throw DocumentError("frames names a sheet of this tileset, not \(JsonText.repr(animation["frames"]))")
      }
   }

   static func period(of animation: JsonObject) -> Json
   {
      return animation.get("period", missing: .int(TilesetCompiler.DEFAULT_ANIMATION_PERIOD))
   }

   /// Adds an animation of one tile; its first tile is a sheet's, or the place's first one in a fixed tileset.
   static func add(_ data: JsonObject, _ name: String, frames: String, first: String) throws
   {
      let is_placed = tile_key(data) == PLACED
      let made = JsonObject([("name", .string(name)), ("frames", .string(frames)),
                             (tile_key(data), is_placed ? 0 : .string(first))])
      try check(data, made)
      data.array_or_new("animations").append(.object(made))
   }

   /// Changes fields of an animation; a null one is removed, and so are values the compiler takes anyway.
   static func set(_ data: JsonObject, _ index: Int, _ fields: [(String, Json)]) throws
   {
      let animation = try one(data, index)

      for (key, value) in fields
      {
         if value.is_null
         {
            animation.remove(key)
         }
         else
         {
            animation[key] = value
         }
      }

      if animation["from_sheet"].flag == false
      {
         animation.remove("from_sheet")
      }

      if animation.text("on_shift") == KEEP
      {
         animation.remove("on_shift")
      }

      try check(data, animation)
   }

   static func remove(_ data: JsonObject, _ index: Int) throws
   {
      let animation = try one(data, index)
      let list = data.array_or_new("animations")
      list.items.removeAll { $0.object === animation }

      if list.count == 0
      {
         data.remove("animations")
      }
   }

   // -- targets ------------------------------------------------------------------------------------------------------

   static func targets(_ animation: JsonObject) -> [JsonObject] { animation.objects("targets") }

   private static func check_targets(_ data: JsonObject, _ animation: JsonObject, _ targets: [JsonObject]) throws
   {
      let most = TilesetCompiler.MAX_ANIMATION_TARGETS + 1

      guard 1...most ~= targets.count else
      {
         throw DocumentError("an animation has 1-\(most) targets")
      }

      let key = tile_key(data)
      let keys = key == PLACED ? TilesetCompiler.FIXED_TARGET_KEYS : TilesetCompiler.TARGET_KEYS
      let period = period(of: animation).integer ?? TilesetCompiler.DEFAULT_ANIMATION_PERIOD

      for (k, target) in targets.enumerated()
      {
         let unknown = target.keys.filter { !keys.contains($0) }.sorted()

         guard unknown.isEmpty else
         {
            throw DocumentError("target \(k) has no \(unknown.joined(separator: ", ")) (keys: " +
                                "\(keys.sorted().joined(separator: ", ")))")
         }

         guard target.has(key) else
         {
            throw DocumentError("target \(k) names its first tile (\(JsonText.repr(key)))")
         }

         try TilesetEdits.whole(target.get("offset", missing: 0), 0...TilesetCompiler.ANIMATION_FRAMES.upperBound - 1,
                                "target \(k) offset (a frame index)")

         if !target["phase"].is_null
         {
            try TilesetEdits.whole(target["phase"], 0...period - 1, "target \(k) phase (frames into the period)")
         }
      }
   }

   /// Gives an animation a list of targets.
   static func set_targets(_ data: JsonObject, _ index: Int, _ targets: [JsonObject]) throws
   {
      let animation = try one(data, index)
      let clean = targets.map { target in
         JsonObject(target.entries.filter { !$1.is_null && !($0 == "offset" && $1.integer == 0) })
      }

      try check_targets(data, animation, clean)
      animation.remove(tile_key(data))
      animation.remove("phase")
      animation["targets"] = .array(JsonArray(clean.map(Json.object)))
      try check(data, animation)
   }

   /// Goes back to an animation of one tile range, its first target's.
   static func drop_targets(_ data: JsonObject, _ index: Int) throws
   {
      let animation = try one(data, index)

      guard let first = targets(animation).first else
      {
         return
      }

      guard (first.integer("offset") ?? 0) == 0 else
      {
         throw DocumentError("the first target shows the frames from another offset; keep the targets form")
      }

      let key = tile_key(data)
      animation.remove("targets")
      animation[key] = first[key]

      if !first["phase"].is_null
      {
         animation["phase"] = first["phase"]
      }

      try check(data, animation)
   }

   /// Turns an animation's own first tile and phase into its first target.
   static func use_targets(_ data: JsonObject, _ index: Int) throws
   {
      let animation = try one(data, index)

      if targets(animation).isEmpty
      {
         let key = tile_key(data)
         let first = JsonObject([(key, animation.get(key, missing: key == PLACED ? 0 : .null)),
                                 ("phase", animation["phase"])])
         try set_targets(data, index, [first])
      }
   }

   static func add_target(_ data: JsonObject, _ index: Int, first: Json) throws
   {
      try use_targets(data, index)
      let next = JsonObject([(tile_key(data), first)])
      try set_targets(data, index, targets(one(data, index)) + [next])
   }

   static func remove_target(_ data: JsonObject, _ index: Int, _ k: Int) throws
   {
      var left = try targets(one(data, index))

      guard left.count != 1 else
      {
         throw DocumentError("an animation keeps one target")
      }

      guard left.indices.contains(k) else
      {
         throw DocumentError("no target \(k)")
      }

      left.remove(at: k)
      try set_targets(data, index, left)

      if left.count == 1, (left[0].integer("offset") ?? 0) == 0
      {
         try drop_targets(data, index)
      }
   }

   /// The tiles right after an animation's last target, for a new one.
   static func next_range(_ data: JsonObject, _ animation: JsonObject) -> Json
   {
      let key = tile_key(data)
      let last = targets(animation).last?[key] ?? animation[key]
      let count = animation.integer("count") ?? 1

      if key == PLACED
      {
         return .int((last.integer ?? 0) + count)
      }

      return TilesetEdits.parse(last).map {
         .string(TilesetEdits.text(TileRef(sheet: $0.sheet, index: $0.index + count, flips: 0)))
      } ?? last
   }
}
