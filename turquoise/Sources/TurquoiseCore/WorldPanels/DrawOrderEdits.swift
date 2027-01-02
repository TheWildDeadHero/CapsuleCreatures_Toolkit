/// Changes of the rule that says which of two sprites covers the other. Call them inside the world document's `edit`.
enum DrawOrderEdits
{
   static let KEY = "draw_order"
   static let BASE = "elevation_base"
   static let POWERS = ["row_pixels", "wrap"]

   /// The rule's numbers with their ranges, in the order the editor shows them.
   static let NUMBERS: [(field: String, range: ClosedRange<Int>, tip: String)] = [
      ("bias", DrawOrder.BIAS, "Pixels added to the bottom edge first"),
      ("rows", 0...DrawOrder.MAX_BYTE, "Rows counted from (the row is subtracted)"),
      ("row_step", 0...DrawOrder.MAX_BYTE, "Sub-priority steps per row"),
      ("add", 0...DrawOrder.MAX_BYTE, "Added last")]

   private static let FIELDS = [BASE, "bias", "row_pixels", "rows", "row_step", "add", "wrap"]
   private static let PRIORITY_SHIFT = 8

   /// A sprite of the preview: where it stands, and its place in the order.
   struct Sprite
   {
      let name: String

      /// Its bottom edge on the screen, in pixels.
      let bottom: Int
      let elevation: Int

      /// Its priority against the background, and against other sprites of the same priority.
      var priority = 0
      var sub_priority = 0

      /// What sprites are ordered by; the lowest is in front.
      var key: Int { priority << DrawOrderEdits.PRIORITY_SHIFT | sub_priority }
   }

   static func is_set(_ world: JsonObject) -> Bool { world.child(KEY) != nil }

   private static func missing(_ field: String) -> Json
   {
      return DrawOrder.DEFAULTS[field].map(Json.int) ?? .integers(Array(repeating: 0, count: Elevation.COUNT))
   }

   static func number(_ world: JsonObject, _ field: String) -> Int
   {
      return world.child(KEY)?.integer(field) ?? DrawOrder.DEFAULTS[field] ?? 0
   }

   static func bases(_ world: JsonObject) -> [Int]
   {
      return world.child(KEY)?.array(BASE)?.integers ?? Array(repeating: 0, count: Elevation.COUNT)
   }

   /// Sets a field. What equals the default isn't written; without other fields the rule goes.
   static func set(_ world: JsonObject, _ field: String, _ value: Json) throws
   {
      guard FIELDS.contains(field) else
      {
         throw DocumentError("the draw order rule has \(FIELDS.joined(separator: ", ")), not \(JsonText.repr(field))")
      }

      let rule = world.child(KEY)?.copy() ?? JsonObject()
      rule[field] = value
      _ = try DrawOrder(JsonObject([(KEY, .object(rule))]))
      let kept = rule.entries.filter { $1 != missing($0) }

      if kept.isEmpty
      {
         world.remove(KEY)
      }
      else
      {
         world[KEY] = .object(JsonObject(kept.map { ($0, $1) }))
      }
   }

   static func set_base(_ world: JsonObject, _ elevation: Int, _ value: Int) throws
   {
      var bases = bases(world)

      guard bases.indices.contains(elevation) else
      {
         throw DocumentError("elevation is 0-\(bases.count - 1)")
      }

      bases[elevation] = value
      try set(world, BASE, .integers(bases))
   }

   /// Sprites from front to back, as the engine sorts them: at the same place in the order, the lower one is in front.
   static func order(_ world: JsonObject, _ sprites: [Sprite]) throws -> [Sprite]
   {
      let given = JsonObject([(KEY, .object(world.child(KEY) ?? JsonObject()))])

      guard let rule = try DrawOrder(given) else
      {
         return sprites
      }

      let levels = LevelEdits.rows(world)

      let placed = sprites.map { sprite in
         let row = ((sprite.bottom + rule.bias) & rule.mask) >> rule.row_shift
         let sum = rule.base[sprite.elevation % rule.base.count] + (rule.rows - row) * rule.row_step + rule.add
         var placed = sprite
         placed.priority = levels.indices.contains(sprite.elevation) ? levels[sprite.elevation].priority : 0
         placed.sub_priority = sum & DrawOrder.MAX_BYTE
         return placed
      }

      return placed.enumerated().sorted {
         ($0.element.key, -$0.element.bottom, $0.offset) < ($1.element.key, -$1.element.bottom, $1.offset)
      }.map(\.element)
   }
}
