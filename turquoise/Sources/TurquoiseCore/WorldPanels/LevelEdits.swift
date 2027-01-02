/// Changes of the world's elevation levels. Call them inside the world document's `edit`.
enum LevelEdits
{
   static let KEY = "elevations"
   static let MEETS_WORDS = [Elevation.ALL, Elevation.SAME]
   static let ARRIVE_WORDS = [Elevation.TAKE, Elevation.KEEP]

   private static let PRIORITIES = "elevation_priority"
   private static let FIELDS = ["meets", "on_arrive", "priority"]

   /// A level as the editor shows it.
   struct Row
   {
      let name: String

      /// The levels it meets, as written.
      let meets: Json
      let on_arrive: String
      let priority: Int

      /// The numbers of the levels it meets, or none when the levels don't compile.
      let met: [Int]
   }

   /// What the engine says about the levels and movement modes, or nil when they fit.
   static func problem(_ world: JsonObject) -> String?
   {
      do
      {
         _ = try VehicleClass.read(world)
         _ = try Elevation.read(world)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   /// Runs a change of the levels or modes, and refuses it when they fit before and don't after.
   static func guarded<Result>(_ world: JsonObject, _ change: () throws -> Result) throws -> Result
   {
      let had_problem = problem(world) != nil
      let result = try change()

      if !had_problem, let problem = problem(world)
      {
         throw DocumentError(problem)
      }

      return result
   }

   /// Whether the world leaves its levels to the engine's rule.
   static func are_default(_ world: JsonObject) -> Bool { world.array(KEY) == nil }

   /// The engine's rule as levels, with the sprite priorities older worlds give.
   private static func defaults(_ world: JsonObject) -> JsonArray
   {
      let given = world.array(PRIORITIES)
      let priorities = given?.integers ?? []
      return Elevation.defaults(given?.count == Elevation.COUNT && priorities.count == Elevation.COUNT ? priorities : nil)
   }

   static func rows(_ world: JsonObject) -> [Row]
   {
      let levels = (world.array(KEY) ?? defaults(world)).items
      let compiled = try? Elevation.read(world)

      return (0..<Elevation.COUNT).map { index in
         let level = (levels.indices.contains(index) ? levels[index].object : nil) ?? JsonObject()
         let met = compiled.map { levels in (0..<Elevation.COUNT).filter { levels[index].meets >> $0 & 1 != 0 } } ?? []
         return Row(name: level["name"].words, meets: level.get("meets", missing: .string(Elevation.SAME)),
                    on_arrive: level.text("on_arrive") ?? Elevation.TAKE,
                    priority: level.integer("priority") ?? Elevation.DEFAULT_PRIORITY, met: met)
      }
   }

   /// The world's levels, written out when it had none of its own.
   private static func levels(_ world: JsonObject) -> JsonArray
   {
      if let own = world.array(KEY)
      {
         return own
      }

      let made = defaults(world)
      world[KEY] = .array(made)
      world.remove(PRIORITIES)
      return made
   }

   private static func level(_ world: JsonObject, _ index: Int) throws -> JsonObject
   {
      guard (0..<Elevation.COUNT).contains(index) else
      {
         throw DocumentError("levels are 0-\(Elevation.COUNT - 1), got \(index)")
      }

      let all = levels(world).items

      guard all.indices.contains(index), let level = all[index].object else
      {
         throw DocumentError("level \(index) is not an object")
      }

      return level
   }

   /// Sets a field: which levels it meets, what arriving does, or its sprite priority.
   static func set(_ world: JsonObject, _ index: Int, _ field: String, _ value: Json) throws
   {
      guard FIELDS.contains(field) else
      {
         throw DocumentError("a level's fields are \(FIELDS.joined(separator: ", ")) (its name: rename_level())")
      }

      try guarded(world) { try level(world, index)[field] = value }
   }

   /// Renames a level; the other levels' lists follow.
   static func rename(_ world: JsonObject, _ index: Int, to new: String) throws
   {
      let name = new.trimmed

      guard !name.isEmpty else
      {
         throw DocumentError("level names can't be empty")
      }

      let old = try level(world, index)["name"]

      guard old != .string(name) else
      {
         return
      }

      try guarded(world)
      {
         for level in levels(world).objects
         {
            if let meets = level.array("meets"), meets.items.contains(old)
            {
               level["meets"] = .array(JsonArray(meets.items.map { $0 == old ? .string(name) : $0 }))
            }
         }

         try level(world, index)["name"] = .string(name)
      }
   }

   /// What was typed for the levels one meets: a word, or a list such as "1, bridge".
   static func meets(_ text: String) -> Json
   {
      let text = text.trimmed

      if MEETS_WORDS.contains(text)
      {
         return .string(text)
      }

      let parts = text.split(separator: ",").map { Json.string(String($0).trimmed) }.filter { $0 != "" }
      let value = (try? JsonText.parse(text)) ?? .array(JsonArray(parts))

      guard let listed = value.array else
      {
         return value
      }

      return .array(JsonArray(listed.items.map { item in item.text.flatMap(Int.init).map(Json.int) ?? item }))
   }
}
