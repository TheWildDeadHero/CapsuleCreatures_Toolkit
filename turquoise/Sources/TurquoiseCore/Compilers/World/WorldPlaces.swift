/// Where the game begins.
public struct WorldStart: Equatable
{
   static let COORDINATES = -32768...32767
   private static let KEYS: Set = ["map", "x", "y", "facing"]

   /// The map's index.
   public let map: Int
   public let cell: Cell
   public let facing: Int

   /// The world's start.
   public init(_ world: JsonObject, _ map_names: [String]) throws
   {
      let where_ = "world start"
      let start = try Manifests.check_keys(world["start"], WorldStart.KEYS, where_)

      guard let index = start.text("map").flatMap(map_names.firstIndex) else
      {
         throw ManifestError("\(where_): unknown map \(JsonText.repr(start["map"]))")
      }

      guard let direction = Direction(start.get("facing", missing: "down")) else
      {
         throw ManifestError("\(where_): facing must be one of \(Direction.LISTED)")
      }

      map = index
      cell = try WorldStart.cell(start, where_)
      facing = direction.number
   }

   /// The cell in the keys "x" and "y".
   static func cell(_ fields: JsonObject, _ where_: String) throws -> Cell
   {
      let read = { key in
         try Manifests.integer(fields[key], COORDINATES.lowerBound, COORDINATES.upperBound, "\(where_) \(key)")
      }

      return Cell(try read("x"), try read("y"))
   }
}

/// A place the player can fly to.
public struct FlightPoint: Equatable
{
   static let MAX_POINTS = 32
   private static let MAX_LABEL = 16
   private static let KEYS: Set = ["name", "label", "map", "x", "y", "facing"]

   public let name: String

   /// The name the player sees.
   public let label: String
   public let map: String
   public let cell: Cell
   public let facing: Int

   /// The world's flight points.
   public static func read(_ world: JsonObject, _ map_names: [String]) throws -> [FlightPoint]
   {
      guard let listed = world.get("flight_points", missing: []).array, listed.count <= MAX_POINTS else
      {
         throw ManifestError("world: flight_points must be a list of at most \(MAX_POINTS)")
      }

      var points: [FlightPoint] = []

      for (i, value) in listed.items.enumerated()
      {
         let where_ = "world flight point \(i)"
         let fields = try Manifests.check_keys(value, KEYS, where_)

         guard let name = fields.text("name"), StepHook.is_identifier(name),
               !points.contains(where: { $0.name == name }) else
         {
            throw ManifestError("\(where_): needs a name of its own (an identifier)")
         }

         let place = "\(where_) (\(name))"

         guard let label = fields.get("label", missing: .string(name)).text,
               (1...MAX_LABEL).contains(label.unicodeScalars.count) else
         {
            throw ManifestError("\(place): label: 1 to \(MAX_LABEL) letters")
         }

         guard let map = fields.text("map"), map_names.contains(map) else
         {
            throw ManifestError("\(place): unknown map \(JsonText.repr(fields["map"]))")
         }

         guard let facing = Direction(fields.get("facing", missing: "down")) else
         {
            throw ManifestError("\(place): facing must be one of \(Direction.LISTED)")
         }

         points.append(FlightPoint(name: name, label: label, map: map, cell: try WorldStart.cell(fields, where_),
                                   facing: facing.number))
      }

      return points
   }
}

extension MapGroups
{
   private static let GROUP_KEYS: Set = ["name", "maps", "groups"]

   /// Checks the world's map groups: their names, and that every map is in one group at most.
   public static func check(_ world: JsonObject, _ map_names: [String]) throws
   {
      var group_of: [String: String] = [:]
      try check(world.get("map_groups", missing: []), "world map_groups", depth: 1, map_names, &group_of)
   }

   private static func check(_ value: Json, _ where_: String, depth: Int, _ map_names: [String],
                             _ group_of: inout [String: String]) throws
   {
      guard let groups = value.array else
      {
         throw ManifestError("\(where_): groups must be a list")
      }

      guard depth <= MAX_DEPTH else
      {
         throw ManifestError("\(where_): map groups nest at most \(MAX_DEPTH) deep")
      }

      var names: Set<String> = []

      for (i, value) in groups.items.enumerated()
      {
         let fields = try Manifests.check_keys(value, GROUP_KEYS, "\(where_) \(i)")

         guard let name = fields.text("name"), !name.is_blank, !name.contains("/") else
         {
            throw ManifestError("\(where_) \(i): needs a name without '/'")
         }

         let shown = JsonText.repr(name)

         guard names.insert(name).inserted else
         {
            throw ManifestError("\(where_) \(i): two groups named \(shown) side by side")
         }

         let place = "\(where_) \(shown)"

         for value in try Manifests.list(fields, "maps", "\(place): maps must be a list of map names").items
         {
            guard let map = value.text, map_names.contains(map) else
            {
               throw ManifestError("\(place): unknown map \(JsonText.repr(value))")
            }

            if let other = group_of[map]
            {
               throw ManifestError("\(place): map \(JsonText.repr(map)) is already in group \(JsonText.repr(other))")
            }

            group_of[map] = name
         }

         try check(fields.get("groups", missing: []), "\(place) group", depth: depth + 1, map_names, &group_of)
      }
   }
}
