/// A map object's movement: its type, range, route and settings.
public struct ObjectMovement: Equatable
{
   public var movement = 0
   public var range = ObjectCompiler.DEFAULT_RANGE
   public var route = ObjectCompiler.NO_ROUTE
   public var argument = 0
   public var flags = 0
}

/// A page of a map object: what it replaces while its conditions hold.
public struct ObjectPage: Equatable
{
   /// The parts of an object a page may replace.
   public struct Fields: OptionSet
   {
      public let rawValue: Int
      public init(rawValue: Int) { self.rawValue = rawValue }

      public static let sprite = Fields(rawValue: 1)
      public static let script = Fields(rawValue: 2)
      public static let movement = Fields(rawValue: 4)
      public static let facing = Fields(rawValue: 8)
      public static let trigger = Fields(rawValue: 16)
      public static let motion = Fields(rawValue: 32)
      public static let options = Fields(rawValue: 64)
      public static let hidden = Fields(rawValue: 128)
   }

   public var flag = ObjectCompiler.NONE
   public var variable = ObjectCompiler.NONE
   public var value = 0
   public var needs_equal = false

   /// The self switches it needs: A is bit 0.
   public var self_mask = 0

   public var fields: Fields = []
   public var sprite: UInt32 = 0
   public var script = ObjectCompiler.NONE
   public var movement = ObjectMovement()
   public var facing = 0
   public var trigger = 0
   public var motion = ObjectCompiler.DEFAULT_MOTION
   public var options = RouteCompiler.DEFAULT_OPTIONS
}

/// A compiled map object.
public struct ObjectRecord
{
   public var name = ""
   public var sprite: UInt32 = 0
   public var cell = Cell(0, 0)
   public var elevation = 0
   public var facing = 0
   public var movement = ObjectMovement()
   public var motion = 0
   public var options = 0
   public var trigger = 0
   public var script = ObjectCompiler.NONE

   /// The flag that hides it.
   public var flag = ObjectCompiler.NONE

   /// Its kind's number; 0 is none.
   public var kind = 0

   /// How far a spotter sees, 0 when it is none, and the flag that ends that.
   public var sight = 0
   public var until = ObjectCompiler.NONE
   public var is_pair = false

   /// The first of its self switches among the world's, or `ObjectCompiler.NO_SELF`.
   public var self_base = ObjectCompiler.NO_SELF

   /// Its pages in the map's list.
   public var first_page = 0
   public var page_count = 0
}

/// One map's compiled objects.
public struct MapObjects
{
   public var objects: [ObjectRecord] = []
   public var pages: [ObjectPage] = []

   /// The move routes, equal ones once.
   public var routes: [[UInt8]] = []
}

/// Compiles the maps' objects (the engine's tools/object_compiler.py).
public struct ObjectCompiler
{
   /// No script, flag or variable.
   public static let NONE = EventCompiler.NO_CONDITION

   /// No route.
   public static let NO_ROUTE = 0xFFFF

   /// No self switches.
   public static let NO_SELF = 0xFFFF

   /// The movement types, in the engine's order.
   public static let MOVEMENTS =
      ["static", "look_around", "wander", "pace_vertical", "pace_horizontal", "schedule", "approach", "custom",
       "turn", "roam", "rotate", "patrol", "circuit", "mirror", "in_place", "invisible"]

   /// What sets an object's script off, in the engine's order.
   public static let TRIGGERS = ["action", "player_touch", "event_touch", "autorun", "parallel"]

   /// Settings of the movements that take some.
   public static let MOVEMENT_ARGUMENTS: [String: Set<String>] =
      ["static": ["keep_facing"], "turn": ["choices", "delays", "watch_runner"], "roam": ["choices", "delays"],
       "rotate": ["clockwise", "watch_runner"], "patrol": [], "circuit": ["legs"], "mirror": ["facing", "keep_to"],
       "in_place": ["pace"], "invisible": []]

   static let DELAYS = ["medium", "short"]
   static let PACES = ["slow", "walk", "jog", "run"]
   private static let TWO_CHOICES_FLAG = 1
   private static let CLOCKWISE_FLAG = 1
   private static let WATCH_RUNNER_FLAG = 0x40
   private static let KEEP_FACING_FLAG = 0x80
   private static let DELAYS_SHIFT = 4
   private static let LEG_SHIFT = 2
   static let LEGS = 4
   static let TWO_CHOICES = 2
   private static let MIRROR_CLASS_SHIFT = 2
   private static let MAX_MIRROR_CLASS = 6

   static let MAX_OBJECTS = 15
   static let MAX_VIEW_OBJECTS = 64
   static let MAX_SIGHT = 8
   static let MAX_RANGE = 15
   private static let MAX_PARALLEL = 4
   private static let MAX_PAGES = 0xFFFF
   private static let MAX_OBJECT_PAGES = 254
   private static let MAX_ROUTES = 0xFFFE
   static let DEFAULT_SPEED = 2
   static let DEFAULT_FREQUENCY = 3
   private static let RANGE_Y_SHIFT = 4
   private static let FREQUENCY_SHIFT = 4
   private static let ELEVATION_ANY = 0
   private static let ELEVATION_MULTI = 15
   static let SELF_SWITCHES = ["A", "B", "C", "D"]
   private static let MAX_SELF_BITS = 0xFFFE
   static let CUSTOM = "custom"
   static let SCHEDULE = "schedule"

   /// The triggers that run a script on their own.
   private static let RUNNING = [3, 4]
   private static let PARALLEL = 4

   /// One cell each way.
   static let DEFAULT_RANGE = 1 | 1 << RANGE_Y_SHIFT
   static let DEFAULT_MOTION = DEFAULT_SPEED | DEFAULT_FREQUENCY << FREQUENCY_SHIFT

   private static let OBJECT_KEYS: Set =
      ["name", "at", "elevation", "sprite", "facing", "movement", "range", "route", "speed", "frequency", "options",
       "script", "trigger", "flag", "self_switches", "spotter", "pages", "kind", "movement_args"]
   private static let SPOTTER_KEYS: Set = ["sight", "until", "pair"]
   private static let PAGE_KEYS: Set =
      ["when", "sprite", "facing", "movement", "range", "route", "speed", "frequency", "options", "script", "trigger",
       "hidden", "movement_args"]
   private static let WHEN_KEYS: Set = ["flag", "var", "value", "equal", "self"]
   private static let ROUTE_KEYS: Set = ["steps", "repeat", "skip"]

   /// An object as its map gives it, its names not looked up yet.
   struct Source
   {
      let fields: JsonObject
      let name: String
      let cell: Cell
      let place: String
      let is_stacked: Bool
   }

   private let names: WorldNames
   private let kinds: [String]
   private let vehicles: [String]

   /// Self switches given out so far, in the whole world.
   private var self_bits = 0

   private var result = MapObjects()
   private var route_index: [[UInt8]: Int] = [:]

   // -- the world ----------------------------------------------------------------------------------------------------

   /// Compiles every map's objects.
   /// - Parameters:
   ///   - maps: the maps' stripped manifests, in the world's order.
   ///   - sources: their objects, from `read`.
   ///   - kinds: the world's object kinds.
   ///   - vehicles: the world's vehicle class names.
   /// - Returns: the objects by map, and the number of self switches they use.
   static func compile(_ maps: [(name: String, map: JsonObject)], _ sources: [[Source]], _ names: WorldNames,
                       kinds: [String], vehicles: [String]) throws -> (maps: [String: MapObjects], self_bits: Int)
   {
      var compiler = ObjectCompiler(names: names, kinds: kinds, vehicles: vehicles)
      var compiled: [String: MapObjects] = [:]

      for ((name, map), source) in zip(maps, sources)
      {
         compiled[name] = try compiler.compile_map(name, source, EventGround(map))
      }

      return (compiled, compiler.self_bits)
   }

   private init(names: WorldNames, kinds: [String], vehicles: [String])
   {
      self.names = names
      self.kinds = kinds
      self.vehicles = vehicles
   }

   /// Reads every map's objects.
   static func read(_ maps: [(name: String, map: JsonObject)]) throws -> [[Source]]
   {
      return try maps.map { try read($0.name, $0.map) }
   }

   private static func read(_ name: String, _ map: JsonObject) throws -> [Source]
   {
      let where_ = "map \(JsonText.repr(name))"
      let listed = try Manifests.list(map, "objects", "\(where_): objects must be a list")
      let is_stacked = try flag(map, "stacked_objects", where_)

      // With an object view, objects appear near the player and more of them fit.
      let has_view = !map["object_view"].is_null
      let most = has_view ? MAX_VIEW_OBJECTS : MAX_OBJECTS

      guard listed.count <= most else
      {
         throw ManifestError("\(where_): \(listed.count) objects; at most \(most)" +
                             (has_view ? "" : " (sprite slots 1-15; an object_view allows 64)"))
      }

      var seen: Set<String> = []

      return try listed.items.enumerated().map { i, value in
         let place = "\(where_) object \(i)"
         let fields = try Manifests.check_keys(value, OBJECT_KEYS, place)

         guard let own = fields.text("name"), StepHook.is_identifier(own),
               own.unicodeScalars.allSatisfy(\.isASCII) else
         {
            throw ManifestError("\(place): needs a name that is an identifier")
         }

         guard seen.insert(own).inserted else
         {
            throw ManifestError("\(place): another object is named \(JsonText.repr(own))")
         }

         let named_place = "\(where_) object \(JsonText.repr(own))"
         return Source(fields: fields, name: own, cell: try EventCompiler.cell(fields, named_place),
                       place: named_place, is_stacked: is_stacked)
      }
   }

   private static func flag(_ from: JsonObject, _ key: String, _ where_: String) throws -> Bool
   {
      guard let value = from.get(key, missing: false).flag else
      {
         throw ManifestError("\(where_): \(key) must be true or false")
      }

      return value
   }

   // -- one map ------------------------------------------------------------------------------------------------------

   private mutating func compile_map(_ name: String, _ sources: [Source], _ ground: EventGround) throws -> MapObjects
   {
      result = MapObjects()
      route_index = [:]
      let chunks = Set(ground.chunks)
      var standing: [(cell: Cell, elevation: Int, name: String)] = []
      var parallel = 0

      for source in sources
      {
         let (cell, place) = (source.cell, source.place)
         let is_painted = try ground.allows(cell)

         guard is_painted else
         {
            throw ManifestError("\(place): cell \(cell.x),\(cell.y) is " +
                                (chunks.contains(MapCells.chunk_of(cell)) ? "not painted"
                                                                          : "outside the map's chunks"))
         }

         let elevation = try Manifests.integer(source.fields.get("elevation", missing: 0), 0,
                                               EventCompiler.MAX_ELEVATION, "\(place) elevation")

         // Levels meet when they are equal, or one of them is every level.
         let is_everywhere = { [ObjectCompiler.ELEVATION_ANY, ObjectCompiler.ELEVATION_MULTI].contains($0) }

         if !source.is_stacked, let other = standing.first(where: {
            $0.cell == cell && ($0.elevation == elevation || is_everywhere($0.elevation) || is_everywhere(elevation))
         })
         {
            throw ManifestError("\(place): object \(JsonText.repr(other.name)) stands on \(cell.x),\(cell.y) on a " +
                                "level that meets this one")
         }

         standing.append((cell, elevation, source.name))
         var object = try compile_object(source, elevation)
         object.first_page = result.pages.count
         let page_triggers = try compile_pages(source, &object)
         object.page_count = result.pages.count - object.first_page

         if page_triggers.contains(ObjectCompiler.PARALLEL) || object.trigger == ObjectCompiler.PARALLEL
         {
            parallel += 1

            guard parallel <= ObjectCompiler.MAX_PARALLEL else
            {
               throw ManifestError("\(place): map \(JsonText.repr(name)) has more than " +
                                   "\(ObjectCompiler.MAX_PARALLEL) objects that can be parallel " +
                                   "(overworld::kMaxParallel)")
            }
         }

         guard result.pages.count <= ObjectCompiler.MAX_PAGES else
         {
            throw ManifestError("map \(JsonText.repr(name)): \(result.pages.count) object pages; at most " +
                                "\(ObjectCompiler.MAX_PAGES)")
         }

         // A base of 0 marks that the object uses self switches; its real one is the world's next.
         if object.self_base != ObjectCompiler.NO_SELF
         {
            object.self_base = self_bits
            self_bits += ObjectCompiler.SELF_SWITCHES.count

            guard self_bits <= ObjectCompiler.MAX_SELF_BITS else
            {
               throw ManifestError("too many objects with self switches in the world")
            }
         }

         result.objects.append(object)
      }

      return result
   }

   private mutating func compile_object(_ source: Source, _ elevation: Int) throws -> ObjectRecord
   {
      let (fields, place) = (source.fields, source.place)
      var object = ObjectRecord()
      object.name = source.name
      object.cell = source.cell
      object.elevation = elevation
      object.sprite = try ObjectCompiler.sprite(fields["sprite"], place)
      object.facing = try ObjectCompiler.facing(fields.get("facing", missing: "down"), "\(place) facing")
      object.movement = try movement(fields, place, base: ObjectMovement())
      object.motion = try ObjectCompiler.motion(fields, place)
      object.options = try ObjectCompiler.options(fields.get("options", missing: .object(JsonObject())), place)
      object.trigger = try ObjectCompiler.trigger(fields.get("trigger", missing: "action"), "\(place) trigger")
      object.script = fields.has("script") ? try names.script(fields["script"], "\(place) script") : ObjectCompiler.NONE
      try ObjectCompiler.check_running(object.trigger, object.script, place)
      object.flag = fields.has("flag") ? try names.flag(fields["flag"], "\(place) flag") : ObjectCompiler.NONE

      if fields.has("kind")
      {
         guard let index = fields.text("kind").flatMap(kinds.firstIndex) else
         {
            throw ManifestError("\(place): kind must be one of the world's object_kinds " +
                                "(\(kinds.isEmpty ? "none declared" : kinds.joined(separator: ", "))), got " +
                                JsonText.repr(fields["kind"]))
         }

         object.kind = index + 1
      }

      try read_spotter(fields, place, &object)
      let uses_self = try ObjectCompiler.flag(fields, "self_switches", place)

      if uses_self || fields.text("script").map(names.self_scripts.contains) == true
      {
         object.self_base = 0
      }

      return object
   }

   private func read_spotter(_ fields: JsonObject, _ place: String, _ object: inout ObjectRecord) throws
   {
      guard fields.has("spotter") else
      {
         return
      }

      let spotter = try Manifests.check_keys(fields["spotter"], ObjectCompiler.SPOTTER_KEYS, "\(place) spotter")
      object.sight = try Manifests.integer(spotter["sight"], 1, ObjectCompiler.MAX_SIGHT, "\(place) spotter sight")

      guard spotter.has("until") else
      {
         throw ManifestError("\(place): a spotter needs its until flag (its sight stays on until the flag is set, so " +
                             "without one it would spot the player again and again)")
      }

      object.until = try names.flag(spotter["until"], "\(place) spotter until")

      guard let is_pair = spotter.get("pair", missing: false).flag else
      {
         throw ManifestError("\(place): spotter pair must be true or false")
      }

      object.is_pair = is_pair

      guard object.script != ObjectCompiler.NONE else
      {
         throw ManifestError("\(place): a spotter needs a script (it runs when the spotter sees the player)")
      }
   }

   // -- pages --------------------------------------------------------------------------------------------------------

   /// Compiles an object's pages.
   /// - Returns: the triggers they set.
   private mutating func compile_pages(_ source: Source, _ object: inout ObjectRecord) throws -> [Int]
   {
      guard let pages = source.fields.get("pages", missing: []).array,
            pages.count <= ObjectCompiler.MAX_OBJECT_PAGES else
      {
         throw ManifestError("\(source.place): pages must be a list of at most \(ObjectCompiler.MAX_OBJECT_PAGES)")
      }

      var triggers: [Int] = []

      for (i, value) in pages.items.enumerated()
      {
         let place = "\(source.place) page \(i + 1)"
         let fields = try Manifests.check_keys(value, ObjectCompiler.PAGE_KEYS, place)
         let page = try compile_page(fields, place, base: object.movement)
         result.pages.append(page)

         if page.self_mask != 0 || (!page.fields.contains(.hidden) &&
                                    fields.text("script").map(names.self_scripts.contains) == true)
         {
            object.self_base = 0
         }

         if page.fields.contains(.trigger)
         {
            triggers.append(page.trigger)
         }

         if !page.fields.contains(.hidden)
         {
            try ObjectCompiler.check_running(page.fields.contains(.trigger) ? page.trigger : object.trigger,
                                             page.fields.contains(.script) ? page.script : object.script, place)
         }
      }

      return triggers
   }

   private mutating func compile_page(_ fields: JsonObject, _ place: String,
                                      base: ObjectMovement) throws -> ObjectPage
   {
      var page = try read_conditions(fields["when"], place)

      if try ObjectCompiler.flag(fields, "hidden", place)
      {
         let extra = fields.keys.filter { !["when", "hidden"].contains($0) }.sorted()

         guard extra.isEmpty else
         {
            throw ManifestError("\(place): a hidden page sets nothing else (\(extra.joined(separator: ", ")))")
         }

         page.fields = .hidden
         return page
      }

      if fields.has("sprite")
      {
         page.sprite = try ObjectCompiler.sprite(fields["sprite"], place)
         page.fields.insert(.sprite)
      }

      if fields.has("script")
      {
         page.script = try names.script(fields["script"], "\(place) script")
         page.fields.insert(.script)
      }

      if ["movement", "range", "route", "movement_args"].contains(where: fields.has)
      {
         let source = fields.shallow_copy()

         // A route alone means the movement that follows it.
         if fields.has("route") && !fields.has("movement")
         {
            source["movement"] = .string(ObjectCompiler.CUSTOM)
         }

         page.movement = try movement(source, place, base: base)
         page.fields.insert(.movement)
      }

      if fields.has("facing")
      {
         page.facing = try ObjectCompiler.facing(fields["facing"], "\(place) facing")
         page.fields.insert(.facing)
      }

      if fields.has("trigger")
      {
         page.trigger = try ObjectCompiler.trigger(fields["trigger"], "\(place) trigger")
         page.fields.insert(.trigger)
      }

      if fields.has("speed") || fields.has("frequency")
      {
         page.motion = try ObjectCompiler.motion(fields, place)
         page.fields.insert(.motion)
      }

      if fields.has("options")
      {
         page.options = try ObjectCompiler.options(fields["options"], place)
         page.fields.insert(.options)
      }

      guard !page.fields.isEmpty else
      {
         throw ManifestError("\(place): changes nothing (give a field to replace, or hidden)")
      }

      return page
   }

   private func read_conditions(_ value: Json, _ place: String) throws -> ObjectPage
   {
      guard !value.is_null else
      {
         throw ManifestError("\(place): needs conditions (\"when\"); the object's own fields are the page without any")
      }

      let when = try Manifests.check_keys(value, ObjectCompiler.WHEN_KEYS, "\(place) when")
      var page = ObjectPage()

      if when.has("flag")
      {
         page.flag = try names.flag(when["flag"], "\(place) when flag")
      }

      if when.has("var")
      {
         let variable = try names.variable(when["var"], "\(place) when var")
         page.variable = variable.id
         page.value = try Manifests.integer(when["value"], EventCompiler.VALUES.lowerBound,
                                            EventCompiler.VALUES.upperBound, "\(place) when value")
         page.needs_equal = try ObjectCompiler.flag(when, "equal", "\(place) when")
         let (lowest, highest) = (variable.range.lowerBound, variable.range.upperBound)

         guard page.needs_equal ? variable.range.contains(page.value) : page.value <= highest else
         {
            throw ManifestError("\(place) when: \(when.text("var") ?? "") (\(lowest)..\(highest)) can never " +
                                "\(page.needs_equal ? "equal" : "reach") \(page.value)")
         }
      }
      else if when.has("value") || when.has("equal")
      {
         throw ManifestError("\(place) when: value and equal need var")
      }

      let given = when.get("self", missing: [])
      let letters = given.text.map { JsonArray([.string($0)]) } ?? given.array
      let bits = letters?.texts.compactMap(ObjectCompiler.SELF_SWITCHES.firstIndex) ?? []

      guard let letters, bits.count == letters.count else
      {
         throw ManifestError("\(place) when: self takes A, B, C or D (or a list of them)")
      }

      page.self_mask = bits.reduce(0) { $0 | 1 << $1 }

      guard page.flag != ObjectCompiler.NONE || page.variable != ObjectCompiler.NONE || page.self_mask != 0 else
      {
         throw ManifestError("\(place) when: give a flag, a var or self switches")
      }

      return page
   }

   // -- fields -------------------------------------------------------------------------------------------------------

   private static func check_running(_ trigger: Int, _ script: Int, _ place: String) throws
   {
      guard !RUNNING.contains(trigger) || script != NONE else
      {
         throw ManifestError("\(place): \(TRIGGERS[trigger]) objects need a script")
      }
   }

   private static func trigger(_ value: Json, _ where_: String) throws -> Int
   {
      guard let index = value.text.flatMap(TRIGGERS.firstIndex) else
      {
         throw ManifestError("\(where_): trigger must be one of \(TRIGGERS.joined(separator: ", ")), got " +
                             JsonText.repr(value))
      }

      return index
   }

   private static func facing(_ value: Json, _ where_: String) throws -> Int
   {
      guard let direction = Direction(value) else
      {
         throw ManifestError("\(where_): facing must be one of \(Direction.LISTED), got \(JsonText.repr(value))")
      }

      return direction.number
   }

   private static func sprite(_ value: Json, _ where_: String) throws -> UInt32
   {
      let prefix = "sprite:"

      guard let name = value.text, name.hasPrefix(prefix) else
      {
         throw ManifestError("\(where_): sprite must be a sprite asset reference, 'sprite:NAME'")
      }

      return try Manifests.asset_key("sprite", String(name.dropFirst(prefix.count)), "\(where_) sprite")
   }

   private static func options(_ value: Json, _ where_: String) throws -> Int
   {
      guard let given = value.object else
      {
         throw ManifestError("\(where_): options must be an object")
      }

      var bits = RouteCompiler.DEFAULT_OPTIONS

      for (key, value) in given.entries
      {
         guard let (_, bit) = RouteCompiler.OPTIONS.first(where: { $0.0 == key }) else
         {
            throw ManifestError("\(where_) options: unknown option \(JsonText.repr(key)) " +
                                "(\(RouteCompiler.OPTIONS.map(\.0).joined(separator: ", ")))")
         }

         guard let is_on = value.flag else
         {
            throw ManifestError("\(where_) options: \(key) must be true or false")
         }

         bits = is_on ? bits | bit : bits & ~bit
      }

      return bits
   }

   private static func motion(_ fields: JsonObject, _ where_: String) throws -> Int
   {
      let speed = try Manifests.integer(fields.get("speed", missing: .int(DEFAULT_SPEED)), 1, RouteCompiler.MAX_SPEED,
                                        "\(where_) speed")
      let frequency = try Manifests.integer(fields.get("frequency", missing: .int(DEFAULT_FREQUENCY)), 1,
                                            RouteCompiler.MAX_FREQUENCY, "\(where_) frequency")
      return speed | frequency << FREQUENCY_SHIFT
   }

   private static func range(_ value: Json, _ where_: String) throws -> Int
   {
      guard let sides = value.array, sides.count == 2 else
      {
         throw ManifestError("\(where_): range must be [x, y]")
      }

      let x = try Manifests.integer(sides[0], 0, MAX_RANGE, "\(where_) range")
      let y = try Manifests.integer(sides[1], 0, MAX_RANGE, "\(where_) range")
      return x | y << RANGE_Y_SHIFT
   }

   private static func movement_type(_ value: Json, _ where_: String) throws -> Int
   {
      guard value.text != SCHEDULE else
      {
         throw ManifestError("\(where_): movement 'schedule' needs the world clock (C-05), which is not built yet")
      }

      guard let index = value.text.flatMap(MOVEMENTS.firstIndex) else
      {
         let known = MOVEMENTS.filter { $0 != SCHEDULE }.joined(separator: ", ")
         throw ManifestError("\(where_): movement must be one of \(known), got \(JsonText.repr(value))")
      }

      return index
   }

   /// The movement of an object or page; what it leaves out comes from the base.
   private mutating func movement(_ fields: JsonObject, _ where_: String, base: ObjectMovement) throws -> ObjectMovement
   {
      var found = base
      found.route = ObjectCompiler.NO_ROUTE

      if fields.has("movement")
      {
         found.movement = try ObjectCompiler.movement_type(fields["movement"], "\(where_) movement")
      }

      if fields.has("range")
      {
         found.range = try ObjectCompiler.range(fields["range"], where_)
      }

      let is_custom = ObjectCompiler.MOVEMENTS[found.movement] == ObjectCompiler.CUSTOM

      if fields.has("route")
      {
         guard is_custom else
         {
            throw ManifestError("\(where_): a route needs movement 'custom'")
         }

         found.route = try add_route(try route(fields["route"], where_))
      }
      else if is_custom
      {
         guard base.route != ObjectCompiler.NO_ROUTE else
         {
            throw ManifestError("\(where_): movement 'custom' needs a route")
         }

         found.route = base.route
      }

      if fields.has("movement") || fields.has("movement_args")
      {
         (found.argument, found.flags) = try settings(ObjectCompiler.MOVEMENTS[found.movement],
                                                      fields["movement_args"], where_)
      }

      return found
   }

   private mutating func add_route(_ code: [UInt8]) throws -> Int
   {
      if let known = route_index[code]
      {
         return known
      }

      guard result.routes.count < ObjectCompiler.MAX_ROUTES else
      {
         throw ManifestError("more than \(ObjectCompiler.MAX_ROUTES) move routes in one map")
      }

      route_index[code] = result.routes.count
      result.routes.append(code)
      return result.routes.count - 1
   }

   private func route(_ value: Json, _ where_: String) throws -> [UInt8]
   {
      let place = "\(where_) route"
      let fields = try Manifests.check_keys(value, ObjectCompiler.ROUTE_KEYS, place)

      guard let steps = fields.array("steps"), steps.count > 0 else
      {
         throw ManifestError("\(place): steps must be a non-empty list")
      }

      let read = { (key: String, missing: Bool) throws -> Bool in
         guard let flag = fields.get(key, missing: .bool(missing)).flag else
         {
            throw ManifestError("\(place): \(key) must be true or false")
         }

         return flag
      }

      let (repeats, skips) = (try read("repeat", true), try read("skip", false))
      let lookup = RouteCompiler.Lookup(
         flag: { name in
            do
            {
               return try names.flag(.string(name), place)
            }
            catch
            {
               throw NameError(message: words(for: error))
            }
         },
         sprite: { name in
            do
            {
               return try ObjectCompiler.sprite(.string(name), place)
            }
            catch
            {
               throw NameError(message: words(for: error))
            }
         })

      do
      {
         return try RouteCompiler.compile(try steps.items.map(RouteCompiler.words), repeats: repeats, skips: skips,
                                          lookup)
      }
      catch let error as ManifestError
      {
         throw ManifestError("\(place): \(error.message)")
      }
      catch let error as NameError
      {
         throw ManifestError(error.message)
      }
   }

   /// A name a route uses is unknown; the message says where already.
   private struct NameError: Error
   {
      let message: String
   }

   /// A movement's settings as the engine's argument and flags.
   private func settings(_ movement: String, _ value: Json, _ where_: String) throws -> (argument: Int, flags: Int)
   {
      guard let given = value.is_null ? JsonObject() : value.object else
      {
         throw ManifestError("\(where_): movement_args must be an object")
      }

      let place = "\(where_) movement_args"
      let allowed = ObjectCompiler.MOVEMENT_ARGUMENTS[movement]

      guard given.count == 0 || allowed != nil else
      {
         throw ManifestError("\(where_): movement \(JsonText.repr(movement)) takes no movement_args")
      }

      let known = (allowed ?? []).sorted()
      let unknown = given.keys.filter { !known.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         let takes = known.isEmpty ? "nothing" : known.joined(separator: ", ")
         throw ManifestError("\(place): \(movement) takes \(takes), not \(unknown.joined(separator: ", "))")
      }

      let watches = try ObjectCompiler.flag(given, "watch_runner", place)
      let is_clockwise = try ObjectCompiler.flag(given, "clockwise", place)
      let keeps_facing = try ObjectCompiler.flag(given, "keep_facing", place)
      var (argument, flags) = (0, 0)

      switch movement
      {
         case "turn", "roam":
            let choices = given.get("choices", missing: .strings(Direction.allCases.map(\.rawValue)))
            let counts = [ObjectCompiler.TWO_CHOICES, ObjectCompiler.LEGS]
            let message = "choices lists 2 or 4 directions (\(Direction.LISTED))"
            let listed = try ObjectCompiler.directions(choices, counts, "\(place): \(message)")
            argument = ObjectCompiler.packed(listed)

            guard let delays = given.get("delays", missing: .string(ObjectCompiler.DELAYS[0])).text
                                    .flatMap(ObjectCompiler.DELAYS.firstIndex) else
            {
               throw ManifestError("\(place): delays must be one of \(ObjectCompiler.DELAYS.joined(separator: ", "))")
            }

            flags = (listed.count == ObjectCompiler.TWO_CHOICES ? ObjectCompiler.TWO_CHOICES_FLAG : 0) |
                    delays << ObjectCompiler.DELAYS_SHIFT

         case "circuit":
            argument = ObjectCompiler.packed(try ObjectCompiler.directions(
               given["legs"], [ObjectCompiler.LEGS], "\(place): a circuit needs legs: four directions"))

         case "mirror":
            argument = try mirror(given, place)

         case "in_place":
            guard let pace = given.get("pace", missing: "walk").text.flatMap(ObjectCompiler.PACES.firstIndex) else
            {
               throw ManifestError("\(place): pace must be one of \(ObjectCompiler.PACES.joined(separator: ", "))")
            }

            argument = pace

         default:
            break
      }

      flags |= watches ? ObjectCompiler.WATCH_RUNNER_FLAG : 0
      flags |= is_clockwise ? ObjectCompiler.CLOCKWISE_FLAG : 0
      flags |= keeps_facing ? ObjectCompiler.KEEP_FACING_FLAG : 0
      return (argument, flags)
   }

   private func mirror(_ given: JsonObject, _ place: String) throws -> Int
   {
      guard let facing = Direction(given.get("facing", missing: "up")) else
      {
         throw ManifestError("\(place): facing must be one of \(Direction.LISTED)")
      }

      guard given.has("keep_to") else
      {
         return facing.number
      }

      guard let index = given.text("keep_to").flatMap(vehicles.firstIndex),
            index <= ObjectCompiler.MAX_MIRROR_CLASS else
      {
         throw ManifestError("\(place): keep_to must name one of the world's first " +
                             "\(ObjectCompiler.MAX_MIRROR_CLASS + 1) vehicle classes " +
                             "(\(vehicles.joined(separator: ", ")))")
      }

      return facing.number | (index + 1) << ObjectCompiler.MIRROR_CLASS_SHIFT
   }

   private static func directions(_ value: Json, _ counts: [Int], _ message: String) throws -> [Direction]
   {
      let listed = value.array?.items.compactMap(Direction.init) ?? []

      guard let given = value.array, listed.count == given.count, counts.contains(listed.count) else
      {
         throw ManifestError(message)
      }

      return listed
   }

   private static func packed(_ directions: [Direction]) -> Int
   {
      return directions.enumerated().reduce(0) { $0 | $1.element.number << (LEG_SHIFT * $1.offset) }
   }
}
