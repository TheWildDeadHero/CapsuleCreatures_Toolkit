/// What stands on a cell for the walker to set off.
public enum EventKind: Int
{
   case warp, trigger, sign
}

/// An event as the engine reads it.
public struct EventRecord: Equatable
{
   /// The cell inside its chunk: x in the low four bits, y in the high ones.
   public let local: Int

   /// Its kind.
   public let kind: EventKind

   /// The level it is on; 0 matches any.
   public let elevation: Int

   /// The direction it needs, with the engine's bits for how it is set off.
   public let direction: Int

   /// The warp's index or the script's ID.
   public let target: Int

   /// The flag or variable it depends on, or `EventCompiler.NO_CONDITION`.
   public let condition: Int

   /// The variable's value it needs.
   public let value: Int
}

/// Where a warp leads.
public struct WarpTarget: Equatable
{
   /// The map's index, or `EventCompiler.DYNAMIC_WARP`.
   public let map: Int

   /// The cell landed on; a dynamic warp keeps its number in x.
   public let cell: Cell

   /// The transition's number, or the default's.
   public let transition: Int

   /// The number of the warp landed on.
   public let number: Int

   /// The warp's own cell.
   public let origin: Cell
}

/// One map's compiled events.
public struct MapEvents
{
   /// The index of the outdoor map it belongs to.
   public var area = 0

   /// The events, by chunk and position.
   public var events: [EventRecord] = []

   /// The warps by number.
   public var warps: [WarpTarget] = []

   /// The doors its warps name, with the warps' cells.
   public var doors: [(key: UInt32, cell: Cell)] = []

   /// Each chunk's first event and their count, by chunk index.
   public var ranges: [Int: (first: Int, count: Int)] = [:]
}

/// Compiles the maps' warps, triggers and signs (the engine's tools/event_compiler.py).
public enum EventCompiler
{
   /// No condition.
   public static let NO_CONDITION = 0xFFFF

   /// The map number of a warp whose destination the game decides.
   public static let DYNAMIC_WARP = 0xFFFF

   /// Highest elevation.
   static let MAX_ELEVATION = 15

   /// The values a variable may hold.
   static let VALUES = Int(Int32.min)...Int(Int32.max)

   static let DYNAMIC_TO = "dynamic"
   private static let TRANSITION_DEFAULT = 0xFF
   private static let WARP_NEEDS_FACING = 0x10
   private static let WARP_FROM_ADJACENT = 0x20
   private static let TRIGGER_IMMEDIATE = 0x40
   static let STEP = "step"
   static let IMMEDIATE = "immediate"
   static let WARP_TRIGGERS = [STEP, "press", "arrow", "door", "none"]
   static let MAX_WARPS = 255
   private static let MAX_CHUNK_EVENTS = 255
   private static let MAX_EVENTS = 0xFFFF
   static let CELLS = -16384...16383
   private static let LOCAL_Y_SHIFT = 4

   private static let MAP_KEYS: Set = ["warps", "triggers", "signs"]
   static let WARP_KEYS: Set = ["at", "elevation", "to", "warp", "trigger", "direction", "transition", "door"]
   static let TRIGGER_KEYS: Set = ["at", "elevation", "script", "var", "value", "run"]
   static let SIGN_KEYS: Set = ["at", "elevation", "script", "facing", "flag"]

   /// An event as its map gives it, its names not looked up yet.
   private struct Source
   {
      let fields: JsonObject
      let cell: Cell
      let elevation: Int
      let place: String
   }

   private struct MapSource
   {
      let area: String
      var warps: [Source] = []
      var triggers: [Source] = []
      var signs: [Source] = []
   }

   /// A record still at its cell.
   private struct Placed
   {
      let source: Source
      let kind: EventKind
      var direction = Direction.ANY
      let target: Int
      var condition = NO_CONDITION
      var value = 0
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// A cell from an entry's "at".
   static func cell(_ entry: JsonObject, _ where_: String) throws -> Cell
   {
      guard let at = entry.array("at"), at.count == 2 else
      {
         throw ManifestError("\(where_): at must be [x, y]")
      }

      let read = { try Manifests.integer($0, CELLS.lowerBound, CELLS.upperBound, "\(where_) at") }
      return Cell(try read(at[0]), try read(at[1]))
   }

   private static func read(_ name: String, _ map: JsonObject, _ map_names: [String]) throws -> MapSource
   {
      let where_ = "map \(JsonText.repr(name))"
      let area = map.get("area", missing: .string(name))

      guard let area_name = area.text, map_names.contains(area_name) else
      {
         throw ManifestError("\(where_): area \(JsonText.repr(area)) is not a map of the world")
      }

      let events = try Manifests.check_keys(map.get("events", missing: .object(JsonObject())), MAP_KEYS,
                                            "\(where_) events")

      let list = { (key: String, kind: String, keys: Set<String>) throws -> [Source] in
         let entries = try Manifests.list(events, key, "\(where_) events: \(key) must be a list")

         return try entries.items.enumerated().map { i, value in
            let place = "\(where_) \(kind) \(i)"
            let fields = try Manifests.check_keys(value, keys, place)
            let at = try cell(fields, place)
            let elevation = try Manifests.integer(fields.get("elevation", missing: 0), 0, MAX_ELEVATION,
                                                  "\(place) elevation")
            return Source(fields: fields, cell: at, elevation: elevation, place: place)
         }
      }

      let found = MapSource(area: area_name, warps: try list("warps", "warp", WARP_KEYS),
                            triggers: try list("triggers", "trigger", TRIGGER_KEYS),
                            signs: try list("signs", "sign", SIGN_KEYS))

      guard found.warps.count <= MAX_WARPS else
      {
         throw ManifestError("\(where_): \(found.warps.count) warps; at most \(MAX_WARPS)")
      }

      return found
   }

   // -- compiling ----------------------------------------------------------------------------------------------------

   /// Compiles every map's events.
   /// - Parameter maps: the maps' stripped manifests, in the world's order.
   public static func compile(_ maps: [(name: String, map: JsonObject)], _ names: WorldNames) throws
      -> [String: MapEvents]
   {
      let map_names = maps.map(\.name)
      var sources: [String: MapSource] = [:]

      for (name, map) in maps
      {
         sources[name] = try read(name, map, map_names)
      }

      let ground = Dictionary(uniqueKeysWithValues: maps.map { ($0.name, EventGround($0.map)) })
      var compiled: [String: MapEvents] = [:]

      for name in map_names
      {
         guard let source = sources[name], let own_ground = ground[name] else
         {
            continue
         }

         // An area's root is an outdoor map: one whose own area is itself.
         if let root = sources[source.area], root.area != source.area
         {
            throw ManifestError("map \(JsonText.repr(name)): area \(JsonText.repr(source.area)) is itself in area " +
                                "\(JsonText.repr(root.area)); name the outdoor map at the root")
         }

         var result = MapEvents(area: map_names.firstIndex(of: source.area) ?? 0)
         var records: [Placed] = []

         for warp in source.warps
         {
            let (target, direction) = try compile_warp(warp, map_names, sources, ground)

            if let door = DoorBinding.reference(warp.fields["door"])
            {
               result.doors.append((try DoorBinding.key(door, warp.place), warp.cell))
            }

            // A warp that is only landed on is no event, but keeps its number.
            if let direction
            {
               records.append(Placed(source: warp, kind: .warp, direction: direction, target: result.warps.count))
            }

            result.warps.append(target)
         }

         records += try source.triggers.map { try compile_trigger($0, names) }
         records += try source.signs.map { try compile_sign($0, names) }
         try check_cells(records, own_ground)
         try sort(records, own_ground.chunks, name, &result)
         compiled[name] = result
      }

      return compiled
   }

   /// A warp's target, and the direction field of its event (nil: it has none).
   private static func compile_warp(_ source: Source, _ map_names: [String], _ sources: [String: MapSource],
                                    _ ground: [String: EventGround]) throws -> (WarpTarget, Int?)
   {
      let (fields, place) = (source.fields, source.place)
      let to = fields["to"]
      let number = try Manifests.integer(fields["warp"], 0, MAX_WARPS - 1, "\(place) warp")
      var target = (map: DYNAMIC_WARP, cell: Cell(number, 0))

      if to.text != DYNAMIC_TO
      {
         guard let map = to.text, let index = map_names.firstIndex(of: map), let landings = sources[map]?.warps else
         {
            throw ManifestError("\(place): to must name a map of the world (or 'dynamic'), got \(JsonText.repr(to))")
         }

         guard number < landings.count else
         {
            throw ManifestError("\(place): map \(JsonText.repr(map)) has \(landings.count) warp(s); there is no warp " +
                                "\(number)")
         }

         let cell = landings[number].cell

         guard try ground[map]?.allows(cell) == true else
         {
            throw ManifestError("\(place): lands on \(map) \(cell.x),\(cell.y), which is not a painted cell")
         }

         target = (index, cell)
      }

      let direction = try warp_direction(fields, place)
      let transition = fields["transition"]
      let known = transition.text.flatMap(WorldTree.TRANSITIONS.firstIndex)

      guard transition.is_null || known != nil else
      {
         throw ManifestError("\(place): transition must be one of \(WorldTree.TRANSITIONS.joined(separator: ", "))")
      }

      if fields.has("door")
      {
         guard let door = DoorBinding.reference(fields["door"]) else
         {
            throw ManifestError("\(place): door names a door asset (\"door:NAME\"), got " +
                                JsonText.repr(fields["door"]))
         }

         _ = try DoorBinding.key(door, place)
      }

      return (WarpTarget(map: target.map, cell: target.cell, transition: known ?? TRANSITION_DEFAULT, number: number,
                         origin: source.cell), direction)
   }

   private static func warp_direction(_ fields: JsonObject, _ place: String) throws -> Int?
   {
      guard let trigger = fields.get("trigger", missing: .string(STEP)).text, WARP_TRIGGERS.contains(trigger) else
      {
         throw ManifestError("\(place): trigger must be one of \(WARP_TRIGGERS.joined(separator: ", "))")
      }

      let bits = ["press": 0, "arrow": WARP_NEEDS_FACING, "door": WARP_FROM_ADJACENT]

      if let bit = bits[trigger]
      {
         guard let direction = Direction(fields["direction"]) else
         {
            throw ManifestError("\(place): a \(trigger) warp needs a direction (\(Direction.LISTED))")
         }

         return direction.number | bit
      }

      guard !fields.has("direction") else
      {
         throw ManifestError("\(place): direction is for press, arrow and door warps")
      }

      return trigger == STEP ? Direction.ANY : nil
   }

   private static func compile_trigger(_ source: Source, _ names: WorldNames) throws -> Placed
   {
      let (fields, place) = (source.fields, source.place)
      let script = try names.script(fields["script"], place)
      var (condition, value) = (NO_CONDITION, 0)

      if fields.has("var")
      {
         let variable = try names.variable(fields["var"], place)
         value = try Manifests.integer(fields["value"], VALUES.lowerBound, VALUES.upperBound, "\(place) value")
         condition = variable.id

         guard variable.range.contains(value) else
         {
            throw ManifestError("\(place): \(value) is outside \(fields.text("var") ?? "")'s range " +
                                "\(variable.range.lowerBound)..\(variable.range.upperBound); it would never fire")
         }
      }
      else if fields.has("value")
      {
         throw ManifestError("\(place): value needs var")
      }

      guard let run = fields.get("run", missing: .string(STEP)).text, run == STEP || run == IMMEDIATE else
      {
         throw ManifestError("\(place): run must be one of \(STEP), \(IMMEDIATE)")
      }

      if run == IMMEDIATE, let name = fields.text("script"), names.waiting.contains(name)
      {
         throw ManifestError("\(place): an immediate trigger runs its script to its end at once; \(name) may wait")
      }

      return Placed(source: source, kind: .trigger,
                    direction: Direction.ANY | (run == IMMEDIATE ? TRIGGER_IMMEDIATE : 0), target: script,
                    condition: condition, value: value)
   }

   private static func compile_sign(_ source: Source, _ names: WorldNames) throws -> Placed
   {
      let (fields, place) = (source.fields, source.place)
      let script = try names.script(fields["script"], place)
      let facing = fields.get("facing", missing: "any")
      let direction = Direction(facing)

      guard direction != nil || facing.text == "any" else
      {
         throw ManifestError("\(place): facing must be any or one of \(Direction.LISTED)")
      }

      return Placed(source: source, kind: .sign, direction: direction?.number ?? Direction.ANY, target: script,
                    condition: fields.has("flag") ? try names.flag(fields["flag"], place) : NO_CONDITION)
   }

   private static func check_cells(_ records: [Placed], _ ground: EventGround) throws
   {
      struct Spot: Hashable
      {
         let cell: Cell
         let elevation: Int
      }

      var warps: Set<Spot> = []

      for record in records
      {
         let (cell, place) = (record.source.cell, record.source.place)

         // A sign is read from the cell beside it, so its own may be unpainted.
         guard try record.kind == .sign || ground.allows(cell) else
         {
            throw ManifestError("\(place): cell \(cell.x),\(cell.y) is not painted (the walker can never stand there)")
         }

         // Triggers and signs may share a cell: the first whose condition holds fires.
         if record.kind == .warp && !warps.insert(Spot(cell: cell, elevation: record.source.elevation)).inserted
         {
            throw ManifestError("\(place): another warp on \(cell.x),\(cell.y) at the same elevation")
         }
      }
   }

   /// Orders the records by chunk, position and kind, as the engine looks them up.
   private static func sort(_ records: [Placed], _ chunks: [Cell], _ name: String, _ result: inout MapEvents) throws
   {
      let indices = Dictionary(uniqueKeysWithValues: chunks.enumerated().map { ($1, $0) })

      let placed = try records.enumerated().map { i, record -> (key: [Int], record: EventRecord) in
         let cell = record.source.cell

         guard let chunk = indices[MapCells.chunk_of(cell)] else
         {
            throw ManifestError("\(record.source.place): cell \(cell.x),\(cell.y) is outside the map's chunks")
         }

         let (x, y) = (cell.x & MapFormat.CHUNK_MASK, cell.y & MapFormat.CHUNK_MASK)

         // The place in the list goes last, so equal records keep their order.
         return ([chunk, y * MapFormat.CHUNK + x, record.kind.rawValue, i],
                 EventRecord(local: x | y << LOCAL_Y_SHIFT, kind: record.kind, elevation: record.source.elevation,
                             direction: record.direction, target: record.target, condition: record.condition,
                             value: record.value))
      }.sorted { $0.key.lexicographicallyPrecedes($1.key) }

      guard placed.count <= MAX_EVENTS else
      {
         throw ManifestError("map \(JsonText.repr(name)): \(placed.count) events; at most \(MAX_EVENTS)")
      }

      result.events = placed.map(\.record)

      for (i, entry) in placed.enumerated()
      {
         let known = result.ranges[entry.key[0]] ?? (i, 0)
         result.ranges[entry.key[0]] = (known.first, known.count + 1)
      }

      if let (index, range) = result.ranges.filter({ $1.count > MAX_CHUNK_EVENTS }).min(by: { $0.key < $1.key })
      {
         throw ManifestError("map \(JsonText.repr(name)): chunk \(chunks[index].x),\(chunks[index].y) has " +
                             "\(range.count) events; at most \(MAX_CHUNK_EVENTS)")
      }
   }
}
