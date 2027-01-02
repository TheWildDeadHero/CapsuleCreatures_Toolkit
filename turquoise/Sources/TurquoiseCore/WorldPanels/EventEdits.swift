/// The kinds of events a map holds, in the order they are listed. The raw value is their key in the map's "events".
enum MapEventKind: String, CaseIterable
{
   case warps, triggers, signs

   /// What one is called.
   var word: String { String(rawValue.dropLast()) }

   /// The fields it may have besides its cell.
   var fields: [String]
   {
      switch self
      {
         case .warps:
            return ["elevation", "to", "warp", "trigger", "direction", "transition", "door"]

         case .triggers:
            return ["elevation", "script", "var", "value", "run"]

         case .signs:
            return ["elevation", "script", "facing", "flag"]
      }
   }
}

/// Changes of a map's warps, triggers and signs, and of the world's step hooks. Call them inside the changed document's
/// `edit`.
enum EventEdits
{
   static let ANY_FACING = "any"
   static let RUNS = [EventCompiler.STEP, EventCompiler.IMMEDIATE]
   static let UNPAINTED = "unpainted_events"
   static let SCRIPTS = "scripts"

   /// The warp trigger that never fires: other warps land there.
   static let LANDING = "none"
   static let DOOR_TRIGGER = "door"

   /// The warp triggers that take a direction.
   static let DIRECTED = ["press", "arrow", DOOR_TRIGGER]

   private static let EVENTS = "events"
   private static let AT = "at"
   private static let AREA = "area"
   private static let HOOKS = "step_hooks"
   private static let DOOR_PREFIX = "\(DoorBinding.NAME_SPACE):"

   /// An event with its place in the map's list of its kind.
   typealias Row = (kind: MapEventKind, index: Int, event: JsonObject)

   // -- reading ------------------------------------------------------------------------------------------------------

   static func events(_ map: JsonObject, _ kind: MapEventKind) -> [JsonObject]
   {
      return (map.child(EVENTS)?.array(kind.rawValue)?.items ?? []).map { $0.object ?? JsonObject() }
   }

   /// Every event of a map.
   static func rows(_ map: JsonObject) -> [Row]
   {
      return MapEventKind.allCases.flatMap { kind in events(map, kind).enumerated().map { (kind, $0, $1) } }
   }

   static func rows(_ map: JsonObject, at cell: Cell) -> [Row] { rows(map).filter { self.cell(of: $0.event) == cell } }

   /// An event's cell, or nil when it is damaged.
   static func cell(of event: JsonObject) -> Cell?
   {
      guard let at = event.array(AT), at.count == 2, at.integers.count == at.count else
      {
         return nil
      }

      return Cell(at.integers[0], at.integers[1])
   }

   /// What fires a warp.
   static func trigger(_ warp: JsonObject) -> String { warp.get("trigger", missing: .string(EventCompiler.STEP)).words }

   static func describe(_ kind: MapEventKind, _ event: JsonObject) -> String
   {
      let level = event["elevation"].is_truthy ? " (level \(event["elevation"].words))" : ""
      let shown = { (key: String) in event[key].is_null ? "None" : event[key].words }

      switch kind
      {
         case .warps:
            let trigger = trigger(event)
            let how = DIRECTED.contains(trigger) ? ", \(trigger) \(shown("direction"))"
               : trigger == LANDING ? ", a landing only" : ""
            let transition = event.has("transition") ? ", \(shown("transition"))" : ""
            let door = event.has("door") ? ", door \(shown("door"))" : ""
            let number = event.get("warp", missing: 0).words
            let place = event.text("to") == EventCompiler.DYNAMIC_TO
               ? "a destination the game decides (warp \(number))" : "\(shown("to")) #\(number)"
            return "warp to \(place)\(how)\(transition)\(door)\(level)"

         case .triggers:
            let condition = event.has("var") ? " while \(shown("var")) == \(event.get("value", missing: 0).words)" : ""
            let run = event.get("run", missing: .string(EventCompiler.STEP)).words
            let runs = run == EventCompiler.STEP ? "" : ", runs at once (\(run))"
            return "trigger: \(shown("script"))\(condition)\(runs)\(level)"

         case .signs:
            let facing = event.get("facing", missing: .string(ANY_FACING)).words
            return "sign: \(shown("script"))" + (facing == ANY_FACING ? "" : ", facing \(facing)")
               + (event.has("flag") ? ", until \(shown("flag"))" : "") + level
      }
   }

   /// Why an immediate trigger can't run its script, or nil: it runs it to its end at once, so it may not wait.
   static func immediate_problem(_ trigger: JsonObject, waiting: Set<String>) -> String?
   {
      guard trigger.text("run") == EventCompiler.IMMEDIATE, let script = trigger.text("script"),
            waiting.contains(script) else
      {
         return nil
      }

      return "\(script) may wait (a message, a delay, a walk...); an immediate trigger runs its script to its end at " +
             "once: run it on step, or move the waiting part to a script it starts"
   }

   // -- events -------------------------------------------------------------------------------------------------------

   /// Checks fields. Null takes one away, and so does a value that is the default.
   private static func checked(_ kind: MapEventKind, _ fields: JsonObject) throws -> [(key: String, value: Json)]
   {
      let unknown = fields.keys.filter { !kind.fields.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("a \(kind.word) has no field(s) \(unknown.joined(separator: ", ")) (known: " +
                             "\(kind.fields.joined(separator: ", ")))")
      }

      func check(_ key: String, _ names: [String], _ remark: String = "") throws
      {
         guard fields[key].is_null || names.contains(where: { $0 == fields.text(key) }) else
         {
            throw DocumentError("\(key) is one of \(names.joined(separator: ", "))\(remark)")
         }
      }

      let elevation = fields["elevation"]

      guard elevation.is_null || elevation.integer.map((0...EventCompiler.MAX_ELEVATION).contains) == true else
      {
         throw DocumentError("elevation is 0 (any level) to \(EventCompiler.MAX_ELEVATION)")
      }

      try check("transition", WorldTree.TRANSITIONS, " (none given: the world's default)")
      try check("trigger", EventCompiler.WARP_TRIGGERS)
      try check("direction", Direction.allCases.map(\.rawValue))
      try check("run", RUNS)

      guard fields["door"].is_null || fields.text("door")?.hasPrefix(DOOR_PREFIX) == true else
      {
         throw DocumentError("a warp's door names a door asset (\(DOOR_PREFIX)NAME)")
      }

      return fields.entries.map { key, value in
         let is_default = key == "elevation" && value == 0 || key == "run" && value == .string(EventCompiler.STEP)
         return (key, is_default ? .null : value)
      }
   }

   /// Adds an event.
   /// - Returns: its place in the list of its kind.
   @discardableResult
   static func add(_ map: JsonObject, _ kind: MapEventKind, at cell: Cell, _ fields: JsonObject = JsonObject()) throws
      -> Int
   {
      let event = JsonObject([(AT, .integers([cell.x, cell.y]))])
      try checked(kind, fields).filter { !$0.value.is_null }.forEach { event[$0.key] = $0.value }

      guard !map.has(EVENTS) || map.child(EVENTS) != nil else
      {
         throw DocumentError("\"events\" must be an object; fix the map file by hand")
      }

      let events = map.child_or_new(EVENTS)
      let list = events.array(kind.rawValue) ?? JsonArray()
      list.append(.object(event))
      events[kind.rawValue] = .array(list)
      return list.count - 1
   }

   private static func event(_ map: JsonObject, _ kind: MapEventKind, _ index: Int) throws -> JsonObject
   {
      let events = events(map, kind)

      guard events.indices.contains(index) else
      {
         throw DocumentError("no \(kind.word) \(index)")
      }

      return events[index]
   }

   /// Changes fields of an event; null takes one away. Fields that mean nothing without another go with it.
   static func set(_ map: JsonObject, _ kind: MapEventKind, _ index: Int, _ fields: JsonObject) throws
   {
      let event = try event(map, kind, index)

      for (key, value) in try checked(kind, fields)
      {
         if value.is_null
         {
            event.remove(key)
         }
         else
         {
            event[key] = value
         }
      }

      if kind == .warps, !DIRECTED.contains(trigger(event))
      {
         event.remove("direction")

         if trigger(event) == EventCompiler.STEP
         {
            event.remove("trigger")
         }
      }

      if kind == .triggers, !event.has("var")
      {
         event.remove("value")
      }
   }

   static func move(_ map: JsonObject, _ kind: MapEventKind, _ index: Int, to cell: Cell) throws
   {
      try event(map, kind, index)[AT] = .integers([cell.x, cell.y])
   }

   /// The number of the warp another warp lands on, when it is one of a map's.
   private static func landing(_ warp: JsonObject, on map: String) -> Int?
   {
      return warp.text("to") == map ? warp.get("warp", missing: 0).integer : nil
   }

   /// Removes an event of a map. Removing a warp renumbers the ones after it; the map's own warps that land on those
   /// follow. It is refused while a warp lands on it, or one of another map on a later one.
   static func remove(_ world: World, _ map_name: String, _ kind: MapEventKind, _ index: Int) throws
   {
      let map = try world.map(map_name).data
      _ = try event(map, kind, index)

      if kind == .warps
      {
         let warps = world.map_names.flatMap { name in
            ((try? world.map(name).data).map { events($0, .warps) } ?? []).enumerated().compactMap { number, warp in
               landing(warp, on: map_name).map { (map: name, number: number, lands_on: $0) }
            }
         }
         let listed = { (warps: [(map: String, number: Int, lands_on: Int)]) in
            warps.map { "\($0.map) warp \($0.number)" }.joined(separator: ", ")
         }

         let users = warps.filter { $0.lands_on == index && ($0.map, $0.number) != (map_name, index) }

         guard users.isEmpty else
         {
            throw DocumentError("\(map_name) warp \(index) is where \(listed(users)) land(s); point them elsewhere first")
         }

         let outside = warps.filter { $0.map != map_name && $0.lands_on > index }

         guard outside.isEmpty else
         {
            throw DocumentError("\(listed(outside)) land(s) on later warps of \(map_name), whose numbers would change; " +
                                "remove the map's last warps first, or point them elsewhere")
         }
      }

      map.child(EVENTS)?.array(kind.rawValue)?.items.remove(at: index)

      if kind == .warps
      {
         for warp in events(map, .warps)
         {
            if let number = landing(warp, on: map_name), number > index
            {
               warp["warp"] = .int(number - 1)
            }
         }
      }

      if rows(map).isEmpty
      {
         map.remove(EVENTS)
      }
   }

   // -- the map ------------------------------------------------------------------------------------------------------

   /// The outdoor map whose area a map is in: itself unless it names another.
   static func area(_ map: JsonObject, _ name: String) -> String { map.text(AREA) ?? name }

   static func set_area(_ map: JsonObject, _ name: String, _ root: String?)
   {
      if let root, root != name
      {
         map[AREA] = .string(root)
      }
      else
      {
         map.remove(AREA)
      }
   }

   /// Lets a map's events and objects stand on unpainted cells.
   static func set_unpainted(_ map: JsonObject, _ is_allowed: Bool)
   {
      if is_allowed
      {
         map[UNPAINTED] = .bool(true)
      }
      else
      {
         map.remove(UNPAINTED)
      }
   }

   // -- the world ----------------------------------------------------------------------------------------------------

   static func hooks(_ world: JsonObject) -> [JsonObject] { world.objects(HOOKS) }

   static func describe(hook: JsonObject) -> String
   {
      let phase = hook.has("phase") ? ", phase \(hook["phase"].words)" : ""
      return "\(hook["name"].words): every \(hook["period"].words) steps\(phase)"
   }

   static func add_hook(_ world: JsonObject, _ name: String, period: Int) throws
   {
      guard StepHook.is_identifier(name) else
      {
         throw DocumentError("\(JsonText.repr(name)) is not an identifier")
      }

      guard !hooks(world).contains(where: { $0.text("name") == name }) else
      {
         throw DocumentError("step hook \(JsonText.repr(name)) exists already")
      }

      guard (1...StepHook.MAX_PERIOD).contains(period), period.nonzeroBitCount == 1 else
      {
         throw DocumentError("period must be a power of two, 1-\(StepHook.MAX_PERIOD)")
      }

      let list = world.array(HOOKS) ?? JsonArray()
      list.append(.object(JsonObject([("name", .string(name)), ("period", .int(period))])))
      world[HOOKS] = .array(list)
   }

   static func remove_hook(_ world: JsonObject, _ name: String) throws
   {
      guard let list = world.array(HOOKS),
            let index = list.items.firstIndex(where: { $0.object?.text("name") == name }) else
      {
         throw DocumentError("no step hook \(JsonText.repr(name))")
      }

      list.items.remove(at: index)

      if list.items.isEmpty
      {
         world.remove(HOOKS)
      }
   }

   // -- problems -----------------------------------------------------------------------------------------------------

   /// What the build would refuse, and events on cells where nobody can stand to use them.
   /// - Parameters:
   ///   - error: what the event compiler refuses, or nil.
   ///   - names: the maps looked at.
   static func problems(_ world: World, error: String?, waiting: Set<String>, maps names: [String]) -> [String]
   {
      var found = error.map { ["error: \($0)"] } ?? []

      for name in names
      {
         guard let map = try? world.map(name).data else
         {
            continue
         }

         let is_blocked = { (cell: Cell) in
            MapCells.attribute(map, cell).map { AttributeCell.get($0, .collision) != 0 }
         }

         for (kind, index, event) in rows(map) where kind != .signs
         {
            guard let cell = cell(of: event) else
            {
               continue
            }

            // A door is opened from the cell before it, and a landing is never fired: both may be blocked.
            let is_fired_on = kind != .warps || ![DOOR_TRIGGER, LANDING].contains(trigger(event))

            if is_fired_on, is_blocked(cell) == true
            {
               found.append("warning: map \(name): \(kind.word) \(index) is on a cell with collision; the walker can " +
                            "never arrive there")
            }

            if kind == .triggers, let problem = immediate_problem(event, waiting: waiting)
            {
               found.append("error: map \(name): trigger \(index): \(problem)")
            }

            if kind == .warps, trigger(event) == DOOR_TRIGGER, let direction = Direction(event["direction"])
            {
               let step = direction.step
               let front = Cell(cell.x - step.x, cell.y - step.y)

               if is_blocked(front) != false
               {
                  found.append("warning: map \(name): door warp \(index) is opened from \(front.x), \(front.y), which " +
                               "the walker cannot stand on")
               }
            }
         }
      }

      return found
   }
}
