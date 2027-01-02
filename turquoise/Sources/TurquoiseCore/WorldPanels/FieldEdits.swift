/// Changes of what field actions, dark maps, the flight menu and warps' fades use: the world's object kinds, map tags,
/// map kinds, darkness levels, fade rules and flight points, and what each map says of them. Call them inside the
/// changed document's `edit`; only `rename` makes its own undo step, across the maps that follow.
enum FieldEdits
{
   static let OBJECT_KINDS = "object_kinds"
   static let MAP_TAGS = "map_tags"
   static let MAP_KINDS = "map_kinds"

   static let LEVELS = "darkness_levels"
   static let LEVEL_FIELDS = ["lit", "brightness"]

   static let FADES = "fade_rules"
   static let FADE_SIDES = ["from", "to"]
   static let FADE_COLORS = ["out", "in"]

   static let FLIGHTS = "flight_points"
   private static let FLIGHT_FIELDS = ["label", "map", "x", "y", "facing"]

   /// The keys of a map and of an object.
   private static let DARKNESS = "darkness"
   private static let TAGS = "tags"
   private static let KIND = "kind"
   private static let ESCAPE = "escape_point"

   /// What messages call the map being changed.
   private static let WHERE = "map"

   private static let DEFAULT_FACING = Direction.down.rawValue

   // -- checks -------------------------------------------------------------------------------------------------------

   private static func map_names(_ world: JsonObject) -> [String] { world.child("maps")?.keys ?? [] }

   /// What the map compiler says about the world's lists, or nil.
   static func problem(_ world: JsonObject) -> String?
   {
      return Compiled {
         _ = try WorldRules.object_kinds(world)
         _ = try WorldRules.map_tags(world)
         _ = try WorldRules.fade_rules(world)
         _ = try WorldRules.darkness_levels(world)
         _ = try FlightPoint.read(world, map_names(world))
      }.error
   }

   /// Runs a change; refuses it when the lists compiled before it and don't after it.
   private static func guarded(_ world: JsonObject, _ change: () throws -> Void) throws
   {
      let was_broken = problem(world) != nil
      try change()

      if !was_broken, let problem = problem(world)
      {
         throw DocumentError(problem)
      }
   }

   /// A list of the world for editing, started when it states none.
   private static func live(_ world: JsonObject, _ key: String) -> JsonArray
   {
      if let list = world.array(key)
      {
         return list
      }

      let list = JsonArray()
      world[key] = .array(list)
      return list
   }

   // -- the lists of names -------------------------------------------------------------------------------------------

   /// The names of a list; none when it is damaged.
   static func names(_ world: JsonObject, _ key: String) -> [String]
   {
      switch key
      {
         case OBJECT_KINDS:
            return (try? WorldRules.object_kinds(world)) ?? []

         case MAP_TAGS:
            return (try? WorldRules.map_tags(world)) ?? []

         default:
            return (try? WorldRules.map_kinds(world)) ?? []
      }
   }

   static func add(_ world: JsonObject, _ key: String, _ name: String) throws
   {
      let name = name.trimmed

      guard !name.isEmpty else
      {
         throw DocumentError("a name is needed")
      }

      let list = live(world, key)

      guard !list.items.contains(.string(name)) else
      {
         throw DocumentError("there is already \(JsonText.repr(name)) in \(key)")
      }

      try guarded(world) { list.append(.string(name)) }
   }

   /// The maps' data; a map that cannot be read has none.
   private static func maps(_ world: World) -> [(name: String, file: Document)]
   {
      return world.map_names.compactMap { name in (try? world.map(name)).map { (name, $0) } }
   }

   private static func objects(_ map: JsonObject, of kind: String) -> [JsonObject]
   {
      return map.objects("objects").filter { $0.text(KIND) == kind }
   }

   /// The rules of the worlds tree that use the names of a list.
   private static let TREE_RULES = [MAP_TAGS: ["tags"], MAP_KINDS: ["kind", "fade_rules"]]

   /// What uses a name of a list.
   static func users(_ world: World, _ key: String, _ name: String) -> [String]
   {
      switch key
      {
         case MAP_KINDS:
            let rules = fades(world.file.data).enumerated().filter { _, rule in
               FADE_SIDES.contains { rule.text($0) == name }
            }

            return maps(world).filter { $0.file.data.text(KIND) == name }.map(\.name)
               + maps(world).filter { RegionEdits.own_fades($0.file.data, name: name) }.map { "\($0.name) fade rules" }
               + rules.map { "fade rule \($0.offset + 1)" } + RegionEdits.users(world.file.data, TREE_RULES[key] ?? [], name)

         case OBJECT_KINDS:
            return maps(world).flatMap { map in
               objects(map.file.data, of: name).map { "\(map.name): \($0["name"].words)" }
            } + BattleTargets.users(world.file.path, key, name, in: world.open_battle())

         default:
            return maps(world).filter { $0.file.data.array(TAGS)?.texts.contains(name) == true }.map(\.name)
               + RegionEdits.users(world.file.data, TREE_RULES[key] ?? [], name)
               + BattleTargets.users(world.file.path, key, name, in: world.open_battle())
      }
   }

   /// Removes a name nothing uses.
   static func remove(_ world: World, _ key: String, _ name: String) throws
   {
      let list = live(world.file.data, key)

      guard let index = list.items.firstIndex(of: .string(name)) else
      {
         throw DocumentError("no \(JsonText.repr(name)) in \(key)")
      }

      let users = users(world, key, name)

      guard users.isEmpty else
      {
         throw DocumentError("\(JsonText.repr(name)) is used by \(users.joined(separator: ", "))")
      }

      try guarded(world.file.data) { list.items.remove(at: index) }
   }

   /// Renames a name; the maps and fade rules that use it follow, in the same undo step. The battle data's field actions
   /// follow when the world is saved.
   static func rename(_ world: World, _ key: String, _ old: String, to new: String) throws
   {
      let (label, new, data) = ("Rename in \(key)", new.trimmed, world.file.data)

      try EditGroup.run(label)
      {
         try world.file.edit(label)
         {
            let list = live(data, key)

            guard let index = list.items.firstIndex(of: .string(old)) else
            {
               throw DocumentError("no \(JsonText.repr(old)) in \(key)")
            }

            guard !new.isEmpty, new == old || !list.items.contains(.string(new)) else
            {
               throw DocumentError("\(JsonText.repr(new)) is empty or taken")
            }

            try guarded(data)
            {
               list.items[index] = .string(new)
               RegionEdits.rename_in_rules(data, TREE_RULES[key] ?? [], old, to: new)

               if key == MAP_KINDS
               {
                  for rule in fades(data)
                  {
                     FADE_SIDES.filter { rule.text($0) == old }.forEach { rule[$0] = .string(new) }
                  }
               }
            }
         }

         for (_, map) in maps(world)
         {
            try map.edit(label) { rename_uses(map.data, key, old, to: new) }
         }
      }
   }

   /// Renames a name where a map uses it.
   private static func rename_uses(_ map: JsonObject, _ key: String, _ old: String, to new: String)
   {
      switch key
      {
         case MAP_KINDS:
            if map.text(KIND) == old
            {
               map[KIND] = .string(new)
            }

            // A map may have fade rules of its own in a world with a worlds tree.
            RegionEdits.rename_in_fades(map["fade_rules"], old, to: new)

         case OBJECT_KINDS:
            objects(map, of: old).forEach { $0[KIND] = .string(new) }

         default:
            if let tags = map.array(TAGS), let index = tags.items.firstIndex(of: .string(old))
            {
               tags.items[index] = .string(new)
            }
      }
   }

   // -- a map --------------------------------------------------------------------------------------------------------

   static func darkness(_ map: JsonObject) -> Int { map.integer(DARKNESS) ?? 0 }
   static func tags(_ map: JsonObject) -> [String] { map.array(TAGS)?.texts ?? [] }
   static func is_escape_point(_ map: JsonObject) -> Bool { map[ESCAPE].flag == true }
   static func kind(_ map: JsonObject) -> String? { map.text(KIND) }

   /// Sets a key of a map, or takes it away (nil), and checks the map's rules.
   private static func set(_ map: JsonObject, _ world: JsonObject, _ key: String, _ value: Json?) throws
   {
      if let value
      {
         map[key] = value
      }
      else
      {
         map.remove(key)
      }

      _ = try MapFieldRules(map, tags: names(world, MAP_TAGS), darkest: levels(world).count, WHERE)
   }

   /// Sets how dark a map is on entering it (0: lit).
   static func set_darkness(_ map: JsonObject, _ world: JsonObject, _ level: Int) throws
   {
      try set(map, world, DARKNESS, level == 0 ? nil : .int(level))
   }

   static func set_tags(_ map: JsonObject, _ world: JsonObject, _ tags: [String]) throws
   {
      try set(map, world, TAGS, tags.isEmpty ? nil : .strings(tags))
   }

   static func set_escape_point(_ map: JsonObject, _ world: JsonObject, _ is_one: Bool) throws
   {
      try set(map, world, ESCAPE, is_one ? .bool(true) : nil)
   }

   /// Sets the kind the fade rules know a map by; nil: none.
   static func set_kind(_ map: JsonObject, _ world: JsonObject, _ kind: String?) throws
   {
      if let kind
      {
         map[KIND] = .string(kind)
      }
      else
      {
         map.remove(KIND)
      }

      try MapFieldRules.check_kind(map, names(world, MAP_KINDS), WHERE)
   }

   // -- darkness levels ----------------------------------------------------------------------------------------------

   /// The world's levels, the engine's when it states none; none when they are damaged.
   static func levels(_ world: JsonObject) -> [WorldRules.DarknessLevel]
   {
      return (try? WorldRules.darkness_levels(world)) ?? []
   }

   private static func level(_ lit: Int, _ brightness: Int) -> Json
   {
      return .object(JsonObject(zip(LEVEL_FIELDS, [.int(lit), .int(brightness)]).map { ($0, $1) }))
   }

   /// The levels for editing: the engine's are written out when the world states none.
   private static func live_levels(_ world: JsonObject) -> JsonArray
   {
      if let list = world.array(LEVELS)
      {
         return list
      }

      let list = JsonArray(levels(world).map { level($0.lit, $0.brightness) })
      world[LEVELS] = .array(list)
      return list
   }

   /// Adds a level after the others: the darkest.
   static func add_level(_ world: JsonObject, lit: Int, brightness: Int) throws
   {
      let list = live_levels(world)
      try guarded(world) { list.append(level(lit, brightness)) }
   }

   /// Changes a field of a level; the first is 1.
   static func set_level(_ world: JsonObject, _ level: Int, _ field: String, _ value: Int) throws
   {
      let list = live_levels(world)

      guard list.items.indices.contains(level - 1) else
      {
         throw DocumentError("no darkness level \(level) (1 to \(list.items.count))")
      }

      try guarded(world) { list.items[level - 1].object?[field] = .int(value) }
   }

   /// Removes the darkest level, unless a map is that dark.
   static func remove_level(_ world: World) throws
   {
      let list = live_levels(world.file.data)
      let darkest = list.items.count

      guard darkest > 0 else
      {
         throw DocumentError("the world has no darkness levels")
      }

      let users = maps(world).filter { darkness($0.file.data) >= darkest }.map(\.name)

      guard users.isEmpty else
      {
         throw DocumentError("darkness level \(darkest) is used by \(users.joined(separator: ", "))")
      }

      try guarded(world.file.data) { list.items.removeLast() }
   }

   // -- fade rules ---------------------------------------------------------------------------------------------------

   static func fades(_ world: JsonObject) -> [JsonObject] { world.objects(FADES) }

   private static func fade(_ world: JsonObject, _ index: Int) throws -> JsonObject
   {
      let list = live(world, FADES)

      guard list.items.indices.contains(index), let rule = list.items[index].object else
      {
         throw DocumentError("no fade rule \(index + 1)")
      }

      return rule
   }

   /// Adds a rule at the end: any map to any map, white both ways, as a black one would change nothing.
   static func add_fade(_ world: JsonObject) throws
   {
      let list = live(world, FADES)

      guard list.items.count < FadeRule.MAX_RULES else
      {
         throw DocumentError("a world has at most \(FadeRule.MAX_RULES) fade rules")
      }

      let white = Json.optional(FadeRule.COLORS.last)
      try guarded(world) { list.append(.object(JsonObject(FADE_COLORS.map { ($0, white) }))) }
   }

   /// Sets a side (nil: any map) or a color of a rule. What equals the default isn't written.
   static func set_fade(_ world: JsonObject, _ index: Int, _ key: String, _ value: String?) throws
   {
      guard (FADE_SIDES + FADE_COLORS).contains(key) else
      {
         throw DocumentError("a fade rule has no \(JsonText.repr(key))")
      }

      let rule = try fade(world, index)
      let standard = FADE_SIDES.contains(key) ? nil : FadeRule.COLORS.first

      try guarded(world)
      {
         if let value, value != standard
         {
            rule[key] = .string(value)
         }
         else
         {
            rule.remove(key)
         }
      }
   }

   static func remove_fade(_ world: JsonObject, _ index: Int) throws
   {
      _ = try fade(world, index)
      let list = live(world, FADES)
      try guarded(world) { list.items.remove(at: index) }

      if list.items.isEmpty
      {
         world.remove(FADES)
      }
   }

   /// Moves a rule: the first that matches wins.
   /// - Returns: where it is now.
   static func move_fade(_ world: JsonObject, _ index: Int, by step: Int) throws -> Int
   {
      _ = try fade(world, index)
      let list = live(world, FADES)
      let place = index + step

      guard list.items.indices.contains(place) else
      {
         return index
      }

      list.items.swapAt(index, place)
      return place
   }

   // -- flight points ------------------------------------------------------------------------------------------------

   /// The world's flight points; none when they are damaged.
   static func flights(_ world: JsonObject) -> [FlightPoint]
   {
      return (try? FlightPoint.read(world, map_names(world))) ?? []
   }

   private static func flight(_ world: JsonObject, _ name: String) throws -> (index: Int, point: JsonObject)
   {
      let items = live(world, FLIGHTS).items

      guard let index = items.firstIndex(where: { $0.object?.text("name") == name }),
            let point = items[index].object else
      {
         throw DocumentError("no flight point \(JsonText.repr(name))")
      }

      return (index, point)
   }

   private static func check(_ world: JsonObject) throws
   {
      if let problem = problem(world)
      {
         throw DocumentError(problem)
      }
   }

   static func add_flight(_ world: JsonObject, _ name: String, map: String, _ cell: Cell) throws
   {
      let list = live(world, FLIGHTS)

      guard !list.items.contains(where: { $0.object?.text("name") == name }) else
      {
         throw DocumentError("there is already a flight point \(JsonText.repr(name))")
      }

      guard list.items.count < FlightPoint.MAX_POINTS else
      {
         throw DocumentError("at most \(FlightPoint.MAX_POINTS) flight points")
      }

      list.append(.object(JsonObject([("name", .string(name)), ("map", .string(map)), ("x", .int(cell.x)),
                                      ("y", .int(cell.y))])))
      try check(world)
   }

   /// Changes a field of a flight point. A label like its name and the default facing aren't written.
   static func set_flight(_ world: JsonObject, _ name: String, _ field: String, _ value: Json) throws
   {
      guard FLIGHT_FIELDS.contains(field) else
      {
         throw DocumentError("a flight point's fields are \(FLIGHT_FIELDS.joined(separator: ", "))")
      }

      let point = try flight(world, name).point
      let is_default = field == "label" ? [.null, "", .string(name)].contains(value)
                                        : field == "facing" && value == .string(DEFAULT_FACING)

      if is_default
      {
         point.remove(field)
      }
      else
      {
         point[field] = value
      }

      try check(world)
   }

   static func remove_flight(_ world: JsonObject, _ name: String) throws
   {
      let index = try flight(world, name).index
      let list = live(world, FLIGHTS)
      try guarded(world) { list.items.remove(at: index) }
   }
}
