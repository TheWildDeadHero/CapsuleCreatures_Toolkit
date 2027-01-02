/// What a game's scripts take from its world: the names of its maps, levels and lists, and what the world itself uses.
public struct ScriptWorld
{
   /// The maps' names, by index.
   public private(set) var maps: [String] = []
   public private(set) var vehicles: [String] = []

   /// The names field actions can be used on, by the world's list.
   public private(set) var lists: [String: [String]] = [:]
   public private(set) var flight_points: [FlightPoint] = []

   /// The number of the darkest level.
   public private(set) var darkest = 0

   /// Whether a map starts dark, and whether one records where to escape to.
   public private(set) var is_dark = false
   public private(set) var has_escape = false

   /// The override sets of all maps, in the world's order.
   public private(set) var override_sets: [String] = []
   public private(set) var plots: [String] = []
   public private(set) var crops: [String] = []

   /// The levels of the worlds tree: the names of each kind, with their index.
   public private(set) var levels: [String: [(name: String, index: Int)]] = [:]

   /// The flags and variables the maps use.
   public private(set) var uses: Set<ScriptName> = []

   private static let DEFAULT_VEHICLE = "foot"
   private static let DEFAULT_BEHAVIOR = "normal"
   private static let ROUTE_FLAG_WORDS = 2

   /// Reads a world.
   /// - Parameter load: a map's manifest by its path in the world, or nil when it can't be read; checking the map says so.
   public init(_ world: JsonObject, _ load: (String) -> Json?) throws
   {
      let given = world.child("maps") ?? JsonObject()
      maps = given.keys
      vehicles = (world.has("vehicle_classes") ? world.array("vehicle_classes")?.items ?? []
                                               : [.string(ScriptWorld.DEFAULT_VEHICLE)]).map {
         SequenceValue.shown($0.object?["name"] ?? $0)
      }

      let default_behaviors: Json = [["name": .string(ScriptWorld.DEFAULT_BEHAVIOR)]]
      lists["behaviors"] = ScriptWorld.names(world.get("behaviors", missing: default_behaviors), "name")
      lists["object_kinds"] = try WorldRules.object_kinds(world)
      lists["map_tags"] = try WorldRules.map_tags(world)
      flight_points = try FlightPoint.read(world, maps)
      darkest = try WorldRules.darkness_levels(world).count

      let plots = world.child("plots") ?? JsonObject()
      self.plots = ScriptWorld.names(plots["places"], "name")
      crops = ScriptWorld.names(plots["crops"], "id")

      for (_, path) in given.entries
      {
         if let map = load(SequenceValue.shown(path))?.object
         {
            read_map(map)
         }
      }

      read_tree(world)
   }

   private static func names(_ value: Json, _ key: String) -> [String]
   {
      return value.array?.objects.map { SequenceValue.shown($0[key]) } ?? []
   }

   private mutating func note_field(_ fields: JsonObject)
   {
      has_escape = has_escape || fields["escape_point"].flag == true
      is_dark = is_dark || (fields.integer("darkness") ?? 0) > 0
   }

   private mutating func read_map(_ map: JsonObject)
   {
      note_field(map)
      let sets = map.objects("override_sets")
      override_sets += sets.map { SequenceValue.shown($0["name"]) }

      for persist in sets.compactMap({ $0.child("persist") })
      {
         for kind in [ScriptName.Kind.flag, .variable] where persist.has(kind.rawValue)
         {
            uses.insert(ScriptName(kind, SequenceValue.shown(persist[kind.rawValue])))
         }
      }

      let events = map.child("events") ?? JsonObject()
      let objects = map.objects("objects")
      let conditions = objects.flatMap { $0.objects("pages") }.compactMap { $0.child("when") }

      for user in events.objects("triggers") + events.objects("signs") + objects + conditions
      {
         note(.flag, user["flag"])
         note(.variable, user["var"])
      }

      for object in objects
      {
         note(.flag, object.child("spotter")?["until"] ?? .null)

         for step in object.child("route")?.texts("steps") ?? []
         {
            let words = step.split(whereSeparator: \.isWhitespace)

            if words.count == ScriptWorld.ROUTE_FLAG_WORDS, words[0] == "set" || words[0] == "clear"
            {
               note(.flag, .string(String(words[1])))
            }
         }
      }
   }

   private mutating func note(_ kind: ScriptName.Kind, _ name: Json)
   {
      if let name = name.text
      {
         uses.insert(ScriptName(kind, name))
      }
   }

   private mutating func read_tree(_ world: JsonObject)
   {
      let worlds = world.objects(WorldTree.KEY)
      let regions = worlds.flatMap { $0.objects("regions") }
      let subregions = regions.flatMap { $0.objects("subregions") }

      for (kind, found) in [("world", worlds), ("region", regions), ("subregion", subregions)]
      {
         var named: [(name: String, index: Int)] = []

         for level in found
         {
            let name = SequenceValue.shown(level["name"])

            if !named.contains(where: { $0.name == name })
            {
               named.append((name, named.count))
            }

            if let field = level.child("rules")?.child("field")
            {
               note_field(field)
            }
         }

         levels[kind] = named
      }
   }
}
