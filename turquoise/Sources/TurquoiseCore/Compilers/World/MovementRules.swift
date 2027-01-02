/// A way of moving, such as walking or surfing.
public struct VehicleClass
{
   static let MAX_CLASSES = 8
   static let SPEEDS = [1, 2, 4, 8]
   static let DEFAULT_WALK = 1
   static let DEFAULT_RUN = 2
   static let MAX_FIRST_ANIMATION = 255
   static let ANIMATION_SET = 4
   static let MAX_TURN_FRAMES = 255
   private static let KEYS: Set = ["name", "speeds", "can_run", "first_animation", "passable", "dismount",
                                   "turn_frames", "bumps", "keeps_moving"]
   private static let SPEED_KEYS: Set = ["walk", "run"]

   public let name: String

   /// Pixels per frame.
   public let walk: Int
   public let run: Int

   public let can_run: Bool

   /// The first of its four walking animations.
   public let first_animation: Int

   /// The behaviors it may enter, or nil for all.
   public let passable: [String]?

   /// Whether the walker leaves it on ground it can't enter.
   public let dismount: Bool

   /// Frames a turn on the spot takes.
   public let turn_frames: Int

   public let bumps: Bool
   public let keeps_moving: Bool

   /// The world's classes; the first is on foot.
   public static func read(_ world: JsonObject) throws -> [VehicleClass]
   {
      let listed = world.get("vehicle_classes", missing: ["foot"]).array
      let names = WorldRules.vehicle_names(world)

      guard let listed, (1...MAX_CLASSES).contains(listed.count), !names.contains(""),
            names.distinct().count == names.count else
      {
         throw ManifestError("world: vehicle_classes needs 1-\(MAX_CLASSES) distinct names (class 0 is on foot)")
      }

      return try zip(listed.items, names).enumerated().map { i, entry in
         let fields = entry.0.text == nil ? entry.0 : .object(JsonObject([("name", entry.0)]))
         return try VehicleClass(fields, entry.1, is_foot: i == 0, "world vehicle class \(i) (\(entry.1))")
      }
   }

   private init(_ value: Json, _ name: String, is_foot: Bool, _ where_: String) throws
   {
      let fields = try Manifests.check_keys(value, VehicleClass.KEYS, where_)
      let speeds = try Manifests.check_keys(fields.get("speeds", missing: .object(JsonObject())),
                                            VehicleClass.SPEED_KEYS, "\(where_) speeds")

      let speed = { (key: String, missing: Int) throws -> Int in
         guard let found = speeds.get(key, missing: .int(missing)).whole, VehicleClass.SPEEDS.contains(found) else
         {
            throw ManifestError("\(where_): speeds \(key) is pixels per frame, one of " +
                                VehicleClass.SPEEDS.map(String.init).joined(separator: ", "))
         }

         return found
      }

      let flag = { (key: String, missing: Bool) throws -> Bool in
         guard let found = fields.get(key, missing: .bool(missing)).flag else
         {
            throw ManifestError("\(where_): \(key) must be true or false")
         }

         return found
      }

      self.name = name
      walk = try speed("walk", VehicleClass.DEFAULT_WALK)
      run = try speed("run", VehicleClass.DEFAULT_RUN)
      can_run = try flag("can_run", true)
      first_animation = try Manifests.integer(fields.get("first_animation", missing: 0), 0,
                                              VehicleClass.MAX_FIRST_ANIMATION, "\(where_) first_animation")

      guard first_animation % VehicleClass.ANIMATION_SET == 0 else
      {
         throw ManifestError("\(where_): first_animation must be a multiple of \(VehicleClass.ANIMATION_SET) (sets " +
                             "go down, up, left, right)")
      }

      let behaviors = fields.array("passable")

      guard fields["passable"].is_null || (behaviors != nil && behaviors?.texts.count == behaviors?.count) else
      {
         throw ManifestError("\(where_): passable lists behavior names")
      }

      passable = behaviors?.texts

      guard let leaves = fields.get("dismount", missing: false).flag, !(leaves && is_foot) else
      {
         throw ManifestError("\(where_): dismount must be true or false (and class 0, on foot, has nothing to leave)")
      }

      dismount = leaves
      turn_frames = try Manifests.integer(fields.get("turn_frames", missing: 0), 0, VehicleClass.MAX_TURN_FRAMES,
                                          "\(where_) turn_frames")
      bumps = try flag("bumps", false)
      keeps_moving = try flag("keeps_moving", false)
   }
}

/// What a cell's ground does to the walker.
public struct Behavior: Equatable
{
   /// What ground may do, in the engine's order.
   public static let KINDS = ["none", "slide", "ledge", "push", "counter"]

   /// The kinds that go one way.
   static let DIRECTED: Set = ["ledge", "push"]

   private static let KEYS: Set = ["name", "solid", "passable", "slide", "ledge", "push", "walls", "counter"]

   public let name: String

   /// A bit per vehicle class that may enter.
   public internal(set) var classes: Int

   /// Its place in `KINDS`.
   public let kind: Int

   /// The way a ledge or push goes.
   public let direction: Int

   /// A bit per direction that is walled.
   public let walls: Int

   /// The world's behaviors; the first is "normal".
   public static func read(_ world: JsonObject, _ vehicles: [VehicleClass]) throws -> [Behavior]
   {
      let normal: Json = .object(JsonObject([("name", .string(MapFormat.DEFAULT_BEHAVIOR))]))

      guard let listed = world.get("behaviors", missing: [normal]).array,
            (1...MapFormat.MAX_BEHAVIORS).contains(listed.count) else
      {
         throw ManifestError("world: behaviors needs 1-\(MapFormat.MAX_BEHAVIORS) entries")
      }

      let classes = vehicles.map(\.name)
      var behaviors: [Behavior] = []

      for (i, value) in listed.items.enumerated()
      {
         let where_ = "world behavior \(i)"
         let fields = try Manifests.check_keys(value, KEYS, where_)

         guard let name = fields.text("name"), !name.isEmpty, !behaviors.contains(where: { $0.name == name }) else
         {
            throw ManifestError("\(where_): needs a unique name")
         }

         guard i > 0 || name == MapFormat.DEFAULT_BEHAVIOR else
         {
            throw ManifestError("world: behavior 0 must be \"\(MapFormat.DEFAULT_BEHAVIOR)\" (cells without a " +
                                "behavior use it)")
         }

         behaviors.append(try Behavior(fields, name, classes, where_))
      }

      // A class with its own list enters only those behaviors, and only where they let it.
      for (k, vehicle) in vehicles.enumerated()
      {
         guard let passable = vehicle.passable else
         {
            continue
         }

         if let unknown = passable.first(where: { name in !behaviors.contains { $0.name == name } })
         {
            throw ManifestError("world vehicle class \(k) (\(vehicle.name)): passable: unknown behavior " +
                                JsonText.repr(unknown))
         }

         for i in behaviors.indices where !passable.contains(behaviors[i].name)
         {
            behaviors[i].classes &= ~(1 << k)
         }
      }

      return behaviors
   }

   private init(_ fields: JsonObject, _ name: String, _ vehicles: [String], _ where_: String) throws
   {
      let moves = Behavior.KINDS.dropFirst().filter { fields[$0].is_truthy }

      guard moves.count <= 1 else
      {
         throw ManifestError("\(where_): slide, ledge, push and counter exclude each other")
      }

      guard let passable = NameMask.read(fields.get("passable", missing: .strings(vehicles)), vehicles) else
      {
         throw ManifestError("\(where_): passable lists vehicle classes (\(vehicles.joined(separator: ", ")))")
      }

      self.name = name
      classes = fields["solid"].is_truthy ? 0 : passable
      kind = moves.first.flatMap(Behavior.KINDS.firstIndex) ?? 0

      if let move = moves.first, Behavior.DIRECTED.contains(move)
      {
         guard let found = Direction(fields[move]) else
         {
            throw ManifestError("\(where_): \(move) needs a direction (\(Direction.LISTED))")
         }

         direction = found.number
      }
      else
      {
         direction = 0
      }

      let sides = fields.get("walls", missing: []).array
      let directions = sides?.items.compactMap(Direction.init) ?? []

      guard let sides, directions.count == sides.count, Set(directions).count == sides.count else
      {
         throw ManifestError("\(where_): walls lists directions (\(Direction.LISTED)), each once")
      }

      walls = directions.reduce(0) { $0 | 1 << $1.number }
   }
}

/// One of the world's sixteen levels.
public struct Elevation: Equatable
{
   /// How many there are.
   public static let COUNT = 16

   static let DEFAULT_PRIORITY = 2
   private static let MEETS_ALL = 1 << COUNT - 1
   static let ALL = "all"
   static let SAME = "same"
   static let TAKE = "take"
   static let KEEP = "keep"
   private static let KEYS: Set = ["name", "meets", "on_arrive", "priority"]

   public let name: String

   /// A bit per level it meets.
   public let meets: Int

   /// Whether arriving on it keeps the walker's own level.
   public let keeps: Bool

   /// The background priority its sprites get.
   public let priority: Int

   /// The levels of a world that names none, as its manifest would: the first meets all, the last is a bridge.
   /// - Parameter priorities: their sprite priorities, or nil for the usual one.
   public static func defaults(_ priorities: [Int]? = nil) -> JsonArray
   {
      return JsonArray((0..<COUNT).map { level in
         let (is_any, is_bridge) = (level == 0, level == COUNT - 1)
         return .object(JsonObject([("name", .string(is_any ? "any" : is_bridge ? "bridge" : "level \(level)")),
                                    ("meets", .string(is_any || is_bridge ? ALL : SAME)),
                                    ("on_arrive", .string(is_bridge ? KEEP : TAKE)),
                                    ("priority", .int(priorities?[level] ?? DEFAULT_PRIORITY))]))
      })
   }

   /// The world's levels.
   public static func read(_ world: JsonObject) throws -> [Elevation]
   {
      let given = world["elevations"].is_null ? .array(try from_priorities(world)) : world["elevations"]

      guard world["elevations"].is_null || !world.has("elevation_priority") else
      {
         throw ManifestError("world: elevations holds the sprite priorities; leave out elevation_priority")
      }

      guard let listed = given.array, listed.count == COUNT else
      {
         throw ManifestError("world: elevations needs \(COUNT) levels (a cell's 4 elevation bits)")
      }

      var names: [String] = []

      let levels = try listed.items.enumerated().map { i, value in
         let fields = try Manifests.check_keys(value, KEYS, "world elevation \(i)")

         guard let name = fields.text("name"), !name.is_blank, !names.contains(name), name != ALL, name != SAME else
         {
            throw ManifestError("world elevation \(i): needs a unique name (not 'all' or 'same')")
         }

         names.append(name)
         return fields
      }

      return try levels.enumerated().map { try Elevation($1, level: $0, names) }
   }

   private static func from_priorities(_ world: JsonObject) throws -> JsonArray
   {
      let missing = Json.integers(Array(repeating: DEFAULT_PRIORITY, count: COUNT))

      guard let given = world.get("elevation_priority", missing: missing).array, given.count == COUNT else
      {
         throw ManifestError("world: elevation_priority needs 16 sprite priorities (0-3)")
      }

      return defaults(try given.items.map {
         try Manifests.integer($0, 0, MapFormat.MAX_PRIORITY, "world elevation_priority")
      })
   }

   private init(_ fields: JsonObject, level: Int, _ names: [String]) throws
   {
      let where_ = "world elevation \(level) (\(names[level]))"
      let given = fields.get("meets", missing: .string(Elevation.SAME))
      name = names[level]

      if let word = given.text, word == Elevation.ALL || word == Elevation.SAME
      {
         meets = word == Elevation.ALL ? Elevation.MEETS_ALL : 1 << level
      }
      else if let listed = given.array
      {
         // A level always meets itself.
         meets = try listed.items.reduce(1 << level) { mask, value in
            guard let other = value.text.flatMap(names.firstIndex) ?? value.integer,
                  (0..<Elevation.COUNT).contains(other) else
            {
               throw ManifestError("\(where_): meets lists levels 0-\(Elevation.COUNT - 1) or level names, got " +
                                   JsonText.repr(value))
            }

            return mask | 1 << other
         }
      }
      else
      {
         throw ManifestError("\(where_): meets is \"all\", \"same\" or a list of levels")
      }

      let arrive = fields.get("on_arrive", missing: .string(Elevation.TAKE)).text

      guard arrive == Elevation.TAKE || arrive == Elevation.KEEP else
      {
         throw ManifestError("\(where_): on_arrive is \"take\" or \"keep\"")
      }

      keeps = arrive == Elevation.KEEP
      priority = try Manifests.integer(fields.get("priority", missing: .int(Elevation.DEFAULT_PRIORITY)), 0,
                                       MapFormat.MAX_PRIORITY, "\(where_) priority")
   }
}
